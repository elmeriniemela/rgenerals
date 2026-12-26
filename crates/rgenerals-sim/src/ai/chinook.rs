//! ChinookAIUpdate's transport flight, command deferral and airfield healing, from
//! ChinookAIUpdate.cpp.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::*;

pub const TAKING_OFF: u32 = 1001;
pub const LANDING: u32 = 1002;
/// An AIMoveToState that lands on success (privateGetRepaired).
pub const MOVE_TO_AND_LAND: u32 = 1003;
/// aiMoveToAndEvacuate: an AIMoveToState, landing, ChinookEvacuateState, takeoff.
pub const MOVE_TO_AND_EVAC: u32 = 1004;
pub const LAND_AND_EVAC: u32 = 1005;
pub const EVAC_AND_TAKEOFF: u32 = 1006;
/// aiMoveToAndEvacuateAndExit: ChinookRecordCreationState first, then the same
/// sequence and ChinookHeadOffMapState.
pub const MOVE_TO_AND_EVAC_AND_EXIT: u32 = 1007;
pub const LAND_AND_EVAC_AND_EXIT: u32 = 1008;
pub const EVAC_AND_EXIT: u32 = 1009;
pub const TAKEOFF_AND_EXIT: u32 = 1010;
pub const HEAD_OFF_MAP: u32 = 1011;
pub const MOVE_TO_COMBAT_DROP: u32 = 1012;
pub const DO_COMBAT_DROP: u32 = 1013;
pub const MOVE_TO_AND_EVAC_AND_EXIT_INIT: u32 = 1014;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub num_ropes: u32,
    pub delay_min: u32,
    pub delay_max: u32,
    pub min_drop_height: f32,
    pub wait_for_ropes: bool,
    pub rope_drop_speed: f32,
    pub rope_final_height: f32,
    pub rappel_speed: f32,
    /// RopeWidth, RopeColor, RopeWobbleLen, RopeWobbleAmplitude and RopeWobbleRate
    /// (radians per frame), which only the GenericRope drawables read.
    #[serde(default)]
    pub rope_width: f32,
    #[serde(default)]
    pub rope_color: [f32; 3],
    #[serde(default)]
    pub rope_wobble: [f32; 3],
    /// Pristine RopeStart positions and RopeEnd transforms, in bone order.
    pub bones: Vec<([f32; 3], crate::matrix::Matrix)>,
}
#[derive(Debug, Clone, Copy)]
pub struct DropRider {
    pub rider: u32,
    pub transform: crate::matrix::Matrix,
    pub speed: f32,
    pub target: Option<u32>,
    pub position: [f32; 3],
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Rope {
    /// The RopeStart bone in the world, where the rope drawable hangs from.
    #[serde(default)]
    top: [f32; 3],
    start: crate::matrix::Matrix,
    speed: f32,
    length: f32,
    max_length: f32,
    next_drop: u32,
    rappellers: Vec<u32>,
}
/// One combat drop rope as its GenericRope drawable draws it: hanging from `top`,
/// `length` long, `max_length` once fully dropped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RopeView {
    pub top: [f32; 3],
    pub length: f32,
    pub max_length: f32,
}
/// Command only; privateEvacuate leaves the running state intact.
pub(super) const EVACUATE: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Flight {
    #[default]
    Flying,
    TakingOff,
    Landing,
    Landed,
    Dropping,
}
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Chinook {
    pub flight: Flight,
    pub data: Data,
    old_height: f32,
    move_to: motion::MoveState,
    ropes: Vec<Rope>,
    dest: [f32; 3],
    pub pending: Option<Order>,
    /// `m_airfieldForHealing`.
    pub airfield: Option<u32>,
    /// `m_originalPos` (recordOriginalPosition).
    #[serde(default)]
    original: [f32; 3],
}
impl Chinook {
    pub(super) fn rope_views(&self) -> Vec<RopeView> {
        self.ropes
            .iter()
            .map(|r| RopeView {
                top: r.top,
                length: r.length,
                max_length: r.max_length,
            })
            .collect()
    }
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Order {
    pub state: u32,
    pub source: CommandSource,
    pub goals: Goals,
}
/// The command parameters, held without changing the executing state's goals.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Goals {
    object: Option<u32>,
    /// privateMoveToObject's goal object (rather than an attack or enter target).
    #[serde(default)]
    move_to_object: bool,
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
            move_to_object: std::mem::take(&mut s.move_to_object),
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
        s.move_to_object = self.move_to_object;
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
    pub(super) fn new(data: Data) -> Self {
        Self {
            data,
            ..Self::default()
        }
    }
    pub fn hash_state(&self, crc: &mut rgenerals_compat::checksum::Crc) {
        crc.update(b"chinook-v2");
        crc.update(&self.old_height.to_bits().to_le_bytes());
        self.move_to.hash_state(crc);
        for rope in &self.ropes {
            for v in
                rope.start
                    .0
                    .into_iter()
                    .flatten()
                    .chain([rope.speed, rope.length, rope.max_length])
            {
                crc.update(&v.to_bits().to_le_bytes());
            }
            crc.update(&rope.next_drop.to_le_bytes());
            for id in &rope.rappellers {
                crc.update(&id.to_le_bytes());
            }
        }
        crc.update(&[self.flight as u8, self.pending.is_some() as u8]);
        crc.update(&self.airfield.unwrap_or(0).to_le_bytes());
        for v in self.dest {
            crc.update(&v.to_bits().to_le_bytes());
        }
        if let Some(p) = &self.pending {
            crc.update(&p.state.to_le_bytes());
            crc.update(&[
                p.source as u8,
                p.goals.position_attack as u8,
                p.goals.group as u8,
                p.goals.move_to_object as u8,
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
    matches!(
        state,
        TAKING_OFF | LANDING | LAND_AND_EVAC | LAND_AND_EVAC_AND_EXIT | TAKEOFF_AND_EXIT
    )
}
fn is_landing(state: u32) -> bool {
    matches!(state, LANDING | LAND_AND_EVAC | LAND_AND_EVAC_AND_EXIT)
}
/// The AIMoveToState instances of the Chinook machine.
pub(super) fn is_move_state(state: u32) -> bool {
    matches!(
        state,
        MOVE_TO_AND_LAND | MOVE_TO_AND_EVAC | MOVE_TO_AND_EVAC_AND_EXIT
    )
}
/// ChinookEvacuateState, ChinookRecordCreationState and ChinookHeadOffMapState.
pub(super) fn is_instant_state(state: u32) -> bool {
    matches!(
        state,
        EVAC_AND_TAKEOFF | EVAC_AND_EXIT | MOVE_TO_AND_EVAC_AND_EXIT_INIT | HEAD_OFF_MAP
    )
}
pub(super) fn is_drop_state(state: u32) -> bool {
    matches!(state, MOVE_TO_COMBAT_DROP | DO_COMBAT_DROP)
}
pub(super) fn definitions() -> Vec<Definition> {
    [
        TAKING_OFF,
        LANDING,
        MOVE_TO_AND_LAND,
        MOVE_TO_COMBAT_DROP,
        DO_COMBAT_DROP,
        MOVE_TO_AND_EVAC,
        LAND_AND_EVAC,
        EVAC_AND_TAKEOFF,
        MOVE_TO_AND_EVAC_AND_EXIT_INIT,
        MOVE_TO_AND_EVAC_AND_EXIT,
        LAND_AND_EVAC_AND_EXIT,
        EVAC_AND_EXIT,
        TAKEOFF_AND_EXIT,
        HEAD_OFF_MAP,
    ]
    .into_iter()
    .map(|id| Definition {
        id,
        success: match id {
            MOVE_TO_COMBAT_DROP => DO_COMBAT_DROP,
            MOVE_TO_AND_LAND => LANDING,
            MOVE_TO_AND_EVAC => LAND_AND_EVAC,
            LAND_AND_EVAC => EVAC_AND_TAKEOFF,
            EVAC_AND_TAKEOFF => TAKING_OFF,
            MOVE_TO_AND_EVAC_AND_EXIT_INIT => MOVE_TO_AND_EVAC_AND_EXIT,
            MOVE_TO_AND_EVAC_AND_EXIT => LAND_AND_EVAC_AND_EXIT,
            LAND_AND_EVAC_AND_EXIT => EVAC_AND_EXIT,
            EVAC_AND_EXIT => TAKEOFF_AND_EXIT,
            TAKEOFF_AND_EXIT => HEAD_OFF_MAP,
            // ChinookHeadOffMapState::onEnter's aiMoveToPosition replaces it with
            // AI_MOVE_TO at once (its own update never runs).
            HEAD_OFF_MAP => AI_MOVE_TO,
            _ => AI_IDLE,
        },
        failure: AI_IDLE,
        transitions: vec![],
    })
    .collect()
}
impl Ai {
    /// ChinookAIUpdate::aiDoCommand stores orders before the base private command's
    /// isMobile check, including while DISABLED_HELD keeps it steady for rappelling.
    pub fn defers_chinook_command(&self) -> bool {
        self.s.chinook.as_ref().is_some_and(|c| {
            matches!(
                c.flight,
                Flight::TakingOff | Flight::Landing | Flight::Dropping
            )
        })
    }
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
        // aiDoCommand: every command resets the airfield for healing.
        self.set_airfield(None, effects);
        let flight = self.s.chinook.as_ref().unwrap().flight;
        if self.defers_chinook_command() {
            self.s.chinook.as_mut().unwrap().pending = Some(order);
            return;
        }
        if order.source == CommandSource::Player
            && order.state == MOVE_TO_COMBAT_DROP
            && order
                .goals
                .object
                .is_some_and(|target| !world.can_combat_drop(id, target))
        {
            return;
        }
        if matches!(
            order.state,
            AI_MOVE_AND_EVACUATE | AI_MOVE_AND_EVACUATE_AND_EXIT
        ) {
            // Take off first when landed away from the destination; otherwise the
            // Chinook's own sequence replaces the standard states.
            let position = order.goals.position;
            let far = world.facts(id).is_some_and(|f| {
                f.position
                    .iter()
                    .zip(position)
                    .map(|(a, b)| (a - b) * (a - b))
                    .sum::<f32>()
                    > 9.0
            });
            let c = self.s.chinook.as_mut().unwrap();
            c.pending = None;
            let state = if far && flight == Flight::Landed {
                c.pending = Some(order);
                TAKING_OFF
            } else if order.state == AI_MOVE_AND_EVACUATE {
                MOVE_TO_AND_EVAC
            } else {
                MOVE_TO_AND_EVAC_AND_EXIT_INIT
            };
            self.command_raw(
                world,
                id,
                rng,
                effects,
                ctx,
                CommandSource::Ai,
                state,
                |s| {
                    if state != TAKING_OFF {
                        s.goal_object = None;
                        s.goal_position = position;
                    }
                },
            );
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
        } else if order.state == MOVE_TO_AND_LAND {
            self.chinook_get_repaired(world, id, rng, effects, ctx, order);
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
    /// `ChinookAIUpdate::setAirfieldForHealing`: leaves the old airfield's healees.
    fn set_airfield(&mut self, airfield: Option<u32>, effects: &mut Effects) {
        let c = self.s.chinook.as_mut().unwrap();
        if let Some(old) = c.airfield
            && Some(old) != airfield
        {
            effects.healees.push((old, false));
        }
        c.airfield = airfield;
    }
    /// `ChinookAIUpdate::privateGetRepaired` once flying (aiDoCommand takes off first):
    /// the airfield heals it after it moves to a free spot around the airfield and
    /// lands (MOVE_TO_AND_LAND). MSG_GET_REPAIRED checked `canGetRepairedAt` when the
    /// order was given, not again here.
    fn chinook_get_repaired<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        order: Order,
    ) {
        let Some(depot) = order.goals.object else {
            return;
        };
        self.set_airfield(Some(depot), effects);
        let Some(facts) = world.facts(depot) else {
            return;
        };
        let mut position = facts.position;
        if let Some(c) = ctx.as_deref() {
            let options = FindOptions {
                max_radius: facts.bounding_radius * 100.0,
                min_radius: 0.0,
                ignore: 0,
                source_to_path: 0,
                max_z_delta: 1e10,
                ally_units_of: 0,
                clear_cells_only: false,
            };
            if let Some(found) = world.find_position_around(position, &options, rng, c) {
                position = found;
            }
        }
        self.command_raw(
            world,
            id,
            rng,
            effects,
            ctx,
            order.source,
            MOVE_TO_AND_LAND,
            |s| {
                order.goals.restore(s);
                s.goal_object = None;
                s.goal_position = position;
            },
        );
    }
    /// MSG_GET_REPAIRED at an airfield: aiDoCommand(AICMD_GET_REPAIRED).
    #[allow(clippy::too_many_arguments)]
    pub fn chinook_get_repaired_command<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        depot: u32,
        source: CommandSource,
    ) -> bool {
        if !self.allowed(world, id, false, source) {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            MOVE_TO_AND_LAND,
            |s| {
                s.goal_object = Some(depot);
            },
        );
        true
    }
    pub(super) fn update_chinook<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        mut ctx: Option<&mut motion::Ctx>,
    ) {
        let Some(c) = self.s.chinook.as_ref() else {
            return;
        };
        // ChinookAIUpdate::update: healed at the airfield, it takes off again.
        if let Some(airfield) = c.airfield {
            if world.has_parking(airfield) {
                let landed = c.flight == Flight::Landed;
                let healed = world.facts(id).is_some_and(|f| f.health == f.max_health);
                if landed && c.pending.is_none() && healed {
                    effects.healees.push((airfield, false));
                    self.command_raw(
                        world,
                        id,
                        rng,
                        effects,
                        ctx.as_deref_mut(),
                        CommandSource::Ai,
                        TAKING_OFF,
                        |_| {},
                    );
                } else {
                    effects.healees.push((airfield, landed));
                }
            } else {
                self.s.chinook.as_mut().unwrap().airfield = None;
            }
        }
        if self.dead || world.effectively_dead(id) || !matches!(self.state(), None | Some(AI_IDLE))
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
            } else if !wanters && landed && self.s.chinook.as_ref().unwrap().airfield.is_none() {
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
    #[allow(clippy::too_many_arguments)]
    pub fn combat_drop<W: World>(
        &mut self,
        world: &W,
        id: u32,
        rng: &mut Random,
        effects: &mut Effects,
        ctx: Option<&mut motion::Ctx>,
        target: Option<u32>,
        position: [f32; 3],
        source: CommandSource,
    ) -> bool {
        if !self.is_chinook() || !self.allowed(world, id, false, source) {
            return false;
        }
        self.command(
            world,
            id,
            rng,
            effects,
            ctx,
            source,
            MOVE_TO_COMBAT_DROP,
            |s| {
                s.goal_object = target;
                s.goal_position = position;
            },
        );
        true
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
        // RailedTransportAIUpdate::privateEvacuate: the dock unloads everyone.
        if self.railed {
            if !self.railed_allowed(world, id) {
                return false;
            }
            effects.railed_evacuate = true;
            return true;
        }
        if !self.allowed(world, id, false, source) {
            return false;
        }
        self.command(world, id, rng, effects, ctx, source, EVACUATE, |_| {});
        true
    }
}
impl<W: World> Bound<'_, '_, W> {
    /// ChinookEvacuateState (removeAllContained(FALSE), then the team becomes
    /// active), ChinookRecordCreationState and ChinookHeadOffMapState::onEnter
    /// (RIDER8, never cleared: its onExit does not override State::onExit; the move
    /// back to the original position may leave the map).
    pub(super) fn chinook_instant_enter(&mut self, state: u32) -> i32 {
        let position = self.ctx.as_deref().map(|c| c.position);
        let c = self.ai.chinook.as_mut().unwrap();
        match state {
            EVAC_AND_TAKEOFF | EVAC_AND_EXIT => {
                self.effects.remove_all_contained = true;
                self.effects.team_active = true;
            }
            MOVE_TO_AND_EVAC_AND_EXIT_INIT => {
                if let Some(p) = position {
                    c.original = p;
                }
            }
            _ => {
                let original = c.original;
                self.ai.goal_object = None;
                self.ai.goal_position = original;
                self.ai.move_to_object = false;
                if let Some(m) = self.motion.as_deref_mut() {
                    m.rider8 = true;
                    m.set_allow_invalid_position(true);
                }
            }
        }
        sm::SUCCESS
    }
    pub(super) fn chinook_flight_enter(&mut self, state: u32) -> i32 {
        let landing = is_landing(state);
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
        let layer = c.finder.highest_healthy_layer_for_destination(dest);
        dest[2] = c.finder.layer_height(dest[0], dest[1], layer);
        let layer = if landing {
            let options = FindOptions {
                max_radius: m.mover.bounding_radius * 100.0,
                min_radius: 0.0,
                ignore: 0,
                source_to_path: 0,
                max_z_delta: 1e10,
                ally_units_of: 0,
                clear_cells_only: false,
            };
            if let Some(found) = self.world.find_position_around(dest, &options, self.rng, c) {
                dest = found;
                c.finder
                    .adjust_landing_destination(&m.mover, c.position, &mut dest);
            }
            // findPositionAround answers on the ground proper: land on the highest
            // healthy layer under the Chinook's own height (a bridge deck).
            let layer =
                c.finder
                    .highest_healthy_layer_for_destination([dest[0], dest[1], c.position[2]]);
            dest[2] = c.finder.layer_height(dest[0], dest[1], layer);
            layer
        } else {
            dest[2] += self.world.preferred_height(self.id);
            crate::route::LAYER_GROUND
        };
        set_layer(m, c, layer);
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
        let landing = is_landing(state);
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
        } else if let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) {
            // Takeoff always returns to the ground layer rather than a bridge's.
            set_layer(m, c, crate::route::LAYER_GROUND);
        }
    }
}

/// Object::setLayer: the pathfinder moves the object's cells to the new layer.
pub(super) fn set_layer(m: &mut Motion, c: &mut motion::Ctx, layer: u8) {
    if m.mover.layer != layer {
        c.finder.remove_pos(&m.mover);
        m.mover.layer = layer;
        c.finder.update_pos(&m.mover, c.position);
    }
}

impl<W: World> Bound<'_, '_, W> {
    pub(super) fn chinook_drop_enter(&mut self, state: u32) -> i32 {
        let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
            return sm::FAILURE;
        };
        // ChinookAIUpdate::getBuildingToNotPathAround: the drop target in both states.
        m.mover.not_path_around = self.ai.goal_object.unwrap_or(0);
        let st = self.ai.chinook.as_mut().unwrap();
        if state == MOVE_TO_COMBAT_DROP {
            self.effects.ultra_accurate = Some(true);
            st.old_height = self.world.preferred_height(self.id);
            let height = self
                .ai
                .goal_object
                .and_then(|id| self.world.structure_height(id));
            let new_height = height.map_or(st.old_height, |h| {
                st.old_height.max(h + st.data.min_drop_height)
            });
            let mut dest = if height.is_some() {
                self.ai
                    .goal_object
                    .and_then(|id| self.world.facts(id))
                    .map_or(self.ai.goal_position, |f| f.position)
            } else {
                self.ai.goal_position
            };
            if self.ai.goal_object.is_none() {
                let options = FindOptions {
                    max_radius: m.mover.bounding_radius * 100.0,
                    min_radius: 0.0,
                    ignore: 0,
                    source_to_path: 0,
                    max_z_delta: 1e10,
                    ally_units_of: 0,
                    clear_cells_only: false,
                };
                if let Some(found) = self.world.find_position_around(dest, &options, self.rng, c) {
                    dest = found;
                }
            }
            self.effects.preferred_height = Some(new_height);
            st.dest = dest;
            st.dest[2] = c.finder.ground_height(dest[0], dest[1]) + new_height;
            m.set_precise_air_movement(true);
            return m.enter_move_with(&mut st.move_to, c, st.dest, false);
        }
        self.effects.held = Some(true);
        st.flight = Flight::Dropping;
        if let Some(truck) = &mut self.ai.truck {
            truck.boxes = 0;
        }
        st.ropes.clear();
        let transform = self.world.transform(self.id);
        for (start, end) in st.data.bones.iter().take(st.data.num_ropes as usize) {
            let at = crate::matrix::Matrix::mul(
                &transform,
                &crate::matrix::Matrix::from_yaw(*start, 0.0),
            )
            .translation();
            st.ropes.push(Rope {
                top: at,
                start: crate::matrix::Matrix::mul(&transform, end),
                speed: 0.0,
                length: 1.0,
                max_length: at[2]
                    - {
                        let layer = c.finder.highest_healthy_layer_for_destination(at);
                        c.finder.layer_height(at[0], at[1], layer)
                    }
                    - st.data.rope_final_height,
                next_drop: self
                    .world
                    .now()
                    .wrapping_add(
                        self.rng
                            .int(st.data.delay_min as i32, st.data.delay_max as i32)
                            as u32,
                    )
                    .wrapping_sub(st.data.delay_min),
                rappellers: vec![],
            });
        }
        if st.ropes.is_empty() {
            sm::FAILURE
        } else {
            sm::CONTINUE
        }
    }
    pub(super) fn chinook_drop_update(&mut self, state: u32) -> i32 {
        if self.world.effectively_dead(self.id) {
            return sm::FAILURE;
        }
        let st = self.ai.chinook.as_mut().unwrap();
        if state == MOVE_TO_COMBAT_DROP {
            let (Some(m), Some(c)) = (self.motion.as_deref_mut(), self.ctx.as_deref_mut()) else {
                return sm::FAILURE;
            };
            let status = m.update_move_to(&mut st.move_to, c);
            return if status != sm::CONTINUE && (c.position[2] - st.dest[2]).abs() > 3.0 {
                sm::CONTINUE
            } else {
                status
            };
        }
        let mut riders = self.world.rappellers(self.id).into_iter();
        let now = self.world.now();
        for rope in &mut st.ropes {
            rope.rappellers
                .retain(|&id| !self.world.effectively_dead(id) && self.world.above_terrain(id));
            if rope.length < rope.max_length {
                rope.speed =
                    (rope.speed + self.world.gravity(self.id).abs()).min(st.data.rope_drop_speed);
                rope.length += rope.speed;
                if st.data.wait_for_ropes {
                    rope.next_drop = rope.next_drop.wrapping_add(1);
                    continue;
                }
            }
            if now >= rope.next_drop
                && let Some(id) = riders.next()
            {
                self.effects.drop_riders.push(DropRider {
                    rider: id,
                    transform: rope.start,
                    speed: st.data.rappel_speed,
                    target: self.ai.goal_object,
                    position: self.ai.goal_position,
                });
                rope.rappellers.push(id);
                rope.next_drop = now.wrapping_add(
                    self.rng
                        .int(st.data.delay_min as i32, st.data.delay_max as i32)
                        as u32,
                );
            }
        }
        if st.ropes.iter().all(|r| r.rappellers.is_empty())
            && self.world.rappellers(self.id).is_empty()
        {
            sm::SUCCESS
        } else {
            sm::CONTINUE
        }
    }
    pub(super) fn chinook_drop_exit(&mut self, state: u32) {
        if let Some(m) = self.motion.as_deref_mut() {
            m.mover.not_path_around = 0;
        }
        let st = self.ai.chinook.as_mut().unwrap();
        if state == MOVE_TO_COMBAT_DROP {
            self.effects.preferred_height = Some(st.old_height);
            self.effects.ultra_accurate = Some(false);
            if let Some(m) = self.motion.as_deref_mut() {
                st.move_to.on_exit(m);
                m.set_precise_air_movement(false);
            }
        } else {
            self.effects.held = Some(false);
            st.flight = Flight::Flying;
            if self.world.effectively_dead(self.id) {
                self.effects
                    .stop_rappellers
                    .extend(st.ropes.iter().flat_map(|r| r.rappellers.iter()).copied());
            }
            st.ropes.clear();
        }
    }
}
