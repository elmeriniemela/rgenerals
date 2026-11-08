//! ChinookAIUpdate's transport flight and command deferral, from
//! ChinookAIUpdate.cpp. Combat drops and airfield healing remain unported.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::*;

pub const TAKING_OFF: u32 = 1001;
pub const LANDING: u32 = 1002;
/// Command only; privateEvacuate leaves the running state intact.
pub(super) const EVACUATE: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Flight {
    #[default]
    Flying,
    TakingOff,
    Landing,
    Landed,
}
#[derive(Debug, Clone, Default)]
pub(super) struct Chinook {
    pub flight: Flight,
    dest: [f32; 3],
    pub pending: Option<Order>,
}
#[derive(Debug, Clone)]
pub(super) struct Order {
    pub state: u32,
    pub source: CommandSource,
    pub goals: Goals,
}
/// The command parameters, held without changing the executing state's goals.
#[derive(Debug, Clone)]
pub(super) struct Goals {
    object: Option<u32>,
    position: [f32; 3],
    position_attack: bool,
    path: Vec<[f32; 3]>,
    ignore: u32,
    waypoint: Option<usize>,
    group: bool,
    guard: guard::Guard,
}
impl Goals {
    pub fn take(s: &mut AiState) -> Self {
        Self {
            object: s.goal_object.take(),
            position: std::mem::replace(&mut s.goal_position, [0.0; 3]),
            position_attack: std::mem::take(&mut s.position_attack),
            path: std::mem::take(&mut s.goal_path),
            ignore: std::mem::take(&mut s.goal_ignore),
            waypoint: s.goal_waypoint.take(),
            group: s.group_used,
            guard: s.guard.clone(),
        }
    }
    pub fn restore(self, s: &mut AiState) {
        s.goal_object = self.object;
        s.goal_position = self.position;
        s.position_attack = self.position_attack;
        s.goal_path = self.path;
        s.goal_ignore = self.ignore;
        s.goal_waypoint = self.waypoint;
        s.group_used = self.group;
        s.guard = self.guard;
    }
}
impl Chinook {
    pub fn hash_state(&self, crc: &mut rsage_compat::checksum::Crc) {
        crc.update(b"chinook-v1");
        crc.update(&[self.flight as u8, self.pending.is_some() as u8]);
        for v in self.dest {
            crc.update(&v.to_bits().to_le_bytes());
        }
        if let Some(p) = &self.pending {
            crc.update(&p.state.to_le_bytes());
            crc.update(&[
                p.source as u8,
                p.goals.position_attack as u8,
                p.goals.group as u8,
            ]);
            for v in [p.goals.object.unwrap_or(0), p.goals.ignore] {
                crc.update(&v.to_le_bytes());
            }
            crc.update(&(p.goals.waypoint.unwrap_or(usize::MAX) as u64).to_le_bytes());
            for v in p
                .goals
                .position
                .into_iter()
                .chain(p.goals.path.iter().flatten().copied())
            {
                crc.update(&v.to_bits().to_le_bytes());
            }
            p.goals.guard.hash_state(crc);
        }
    }
}
pub(super) fn is_flight_state(state: u32) -> bool {
    matches!(state, TAKING_OFF | LANDING)
}
pub(super) fn definitions() -> Vec<Definition> {
    [TAKING_OFF, LANDING]
        .into_iter()
        .map(|id| Definition {
            id,
            success: AI_IDLE,
            failure: AI_IDLE,
            transitions: vec![],
        })
        .collect()
}
impl Ai {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn chinook_command<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        order: Order,
    ) {
        let flight = self.s.chinook.as_ref().unwrap().flight;
        if matches!(flight, Flight::TakingOff | Flight::Landing) {
            self.s.chinook.as_mut().unwrap().pending = Some(order);
            return;
        }
        let transition = match order.state {
            AI_IDLE | AI_FOLLOW_EXITPRODUCTION_PATH => None,
            AI_EXIT | EVACUATE if flight != Flight::Landed => Some(LANDING),
            AI_EXIT | EVACUATE => None,
            _ if flight != Flight::Flying => Some(TAKING_OFF),
            _ => None,
        };
        self.s.chinook.as_mut().unwrap().pending = None;
        if let Some(state) = transition {
            self.s.chinook.as_mut().unwrap().pending = Some(order);
            self.command_raw(
                world,
                id,
                rng,
                effects,
                ctx,
                CommandSource::Ai,
                state,
                |_| {},
            );
        } else {
            self.command_raw(
                world,
                id,
                rng,
                effects,
                ctx,
                order.source,
                order.state,
                |s| order.goals.restore(s),
            );
        }
    }
    pub(super) fn update_chinook<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
    ) {
        if self.s.chinook.is_none()
            || self.dead
            || world.effectively_dead(id)
            || !matches!(self.state(), None | Some(AI_IDLE))
        {
            return;
        }
        if let Some(order) = self.s.chinook.as_mut().unwrap().pending.take() {
            self.chinook_command(world, id, rng, effects, ctx, order);
        } else {
            let landed = self.chinook_landed();
            let wanters = world.transport_wanters(id);
            let state = if wanters && !landed {
                Some(LANDING)
            } else if !wanters && landed {
                Some(TAKING_OFF)
            } else {
                None
            };
            if let Some(state) = state {
                self.command_raw(
                    world,
                    id,
                    rng,
                    effects,
                    ctx,
                    CommandSource::Ai,
                    state,
                    |_| {},
                );
            }
        }
    }
    /// privateEvacuate, delayed until landed by ChinookAIUpdate::aiDoCommand.
    #[allow(clippy::too_many_arguments)]
    pub fn evacuate<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world.effectively_dead(id), false, source) {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, EVACUATE, |_| {});
        true
    }
}
impl<W: World> Bound<'_, '_, W> {
    pub(super) fn chinook_flight_enter(&mut self, state: u32) -> i32 {
        let landing = state == LANDING;
        self.ai.chinook.as_mut().unwrap().flight = if landing {
            Flight::Landing
        } else {
            Flight::TakingOff
        };
        if landing && let Some(truck) = self.ai.truck.as_mut() {
            truck.boxes = 0;
        }
        let Some(c) = self.ctx.as_deref_mut() else {
            return sm::FAILURE;
        };
        let Some(m) = self.motion.as_deref_mut() else {
            return sm::FAILURE;
        };
        self.effects.park_at = Some(c.position);
        self.effects.jet_air_loco = Some(true);
        self.effects.ultra_accurate = Some(true);
        if let Some(set) = self.world.locomotor_set(self.id, false) {
            m.set_locomotor(
                set.surfaces,
                set.downhill_only,
                set.close_enough,
                set.max_speed,
                set.works_when_dead,
            );
        }
        m.set_precise_air_movement(true);
        let mut dest = c.position;
        dest[2] = c.finder.ground_height(dest[0], dest[1]);
        if landing {
            let options = FindOptions {
                max_radius: m.mover.bounding_radius * 100.0,
                min_radius: 0.0,
                ignore: 0,
                source_to_path: 0,
                max_z_delta: 1e10,
            };
            if let Some(found) = self.world.find_position_around(dest, &options, self.rng, c) {
                dest = found;
                c.finder
                    .adjust_landing_destination(&m.mover, c.position, &mut dest);
            }
            dest[2] = c.finder.ground_height(dest[0], dest[1]);
        } else {
            dest[2] += self.world.preferred_height(self.id);
        }
        self.ai.chinook.as_mut().unwrap().dest = dest;
        sm::CONTINUE
    }
    pub(super) fn chinook_flight_update(&mut self) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        let dest = self.ai.chinook.as_ref().unwrap().dest;
        m.set_goal_position_explicit(dest);
        if dest
            .into_iter()
            .zip(c.position)
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            <= 9.0
        {
            sm::SUCCESS
        } else {
            sm::CONTINUE
        }
    }
    pub(super) fn chinook_flight_exit(&mut self, state: u32) {
        let landing = state == LANDING;
        self.ai.chinook.as_mut().unwrap().flight = if landing {
            Flight::Landed
        } else {
            Flight::Flying
        };
        self.effects.ultra_accurate = Some(false);
        if !self.world.effectively_dead(self.id) {
            self.effects.loco_max_lift = Some(99999.0);
        }
        if let Some(m) = self.motion.as_deref_mut() {
            m.set_precise_air_movement(false);
            if landing && let Some(set) = self.world.locomotor_set(self.id, true) {
                m.set_locomotor(
                    set.surfaces,
                    set.downhill_only,
                    set.close_enough,
                    set.max_speed,
                    set.works_when_dead,
                );
            }
        }
        if landing {
            self.effects.jet_air_loco = Some(false);
        }
    }
}
