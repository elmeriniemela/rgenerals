//! CleanupHazardUpdate and CleanupAreaPower; ordinary AI attacks fire the cleanup
//! weapon, including its projectile, reload, armor and splash rules.
use super::*;

/// CleanupHazardUpdateModuleData.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub weapon_slot: usize,
    pub scan_frames: u32,
    pub scan_range: f32,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct State {
    target: Option<u32>,
    next_scan: u32,
    in_range: bool,
    fire_range: f32,
    move_range: f32,
    position: [f32; 3],
}
impl State {
    pub(super) fn hash_state(&self, word: &mut impl FnMut(u32)) {
        word(self.target.unwrap_or(0));
        word(self.next_scan);
        word(u32::from(self.in_range));
        word(self.fire_range.to_bits());
        word(self.move_range.to_bits());
        self.position.iter().for_each(|v| word(v.to_bits()));
    }
}

impl World {
    /// onObjectCreated caches the weapon template's unbonused attack range.
    /// The stock cleanup units have only the NONE weapon set, so setting
    /// WEAPONSET_VETERAN here leaves the same weapon selected.
    pub(super) fn cleanup_created(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let states = o
            .modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| {
                let ModuleData::CleanupHazard { data, .. } = m else {
                    return None;
                };
                let range = self.templates[o.template]
                    .definitions
                    .as_ref()?
                    .slot_range(data.weapon_slot)?;
                Some((
                    slot,
                    State {
                        fire_range: crate::geometry::effective_range(range.attack_range),
                        ..Default::default()
                    },
                ))
            })
            .collect();
        self.objects[index].as_mut().unwrap().cleanup = states;
    }

    /// setCleanupAreaParameters: keep the scan countdown and tracked target.
    pub(super) fn cleanup_area(&mut self, id: u32, position: [f32; 3], range: f32) {
        let Some(index) = self.index(id) else { return };
        let Some(s) = self.objects[index]
            .as_mut()
            .unwrap()
            .cleanup
            .values_mut()
            .next()
        else {
            return;
        };
        s.move_range = range;
        s.position = position;
        self.cleanup_move(id, position);
    }

    fn cleanup_move(&mut self, id: u32, position: [f32; 3]) {
        self.command(id, CommandSource::Ai, |ai, world, rng, effects, _, ctx| {
            ai.move_to_position(
                world,
                id,
                rng,
                effects,
                ctx,
                position,
                true,
                false,
                CommandSource::Ai,
            )
        });
    }

    /// CleanupHazardUpdate::update (the original next-shot countdown is always zero).
    pub(super) fn update_cleanup(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        if Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        let ModuleData::CleanupHazard { data, .. } = &o.modules[slot] else {
            return SLEEP_FOREVER;
        };
        let data = data.clone();
        let Some(mut s) = o.cleanup.get(&slot).copied() else {
            return SLEEP_FOREVER;
        };
        let id = o.actor.id;
        if s.move_range > 0.0
            && let Some(ai) = &o.ai
        {
            if ai.is_idle() {
                self.command(id, CommandSource::Ai, |ai, world, rng, effects, _, ctx| {
                    ai.busy(world, id, rng, effects, ctx)
                });
            } else if ai.last_source() != Some(CommandSource::Ai) {
                s.move_range = 0.0;
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .cleanup
                    .insert(slot, s);
                return SLEEP_NONE;
            }
        }
        if s.next_scan > 0 {
            s.next_scan -= 1;
            self.cleanup_fire(index, &data, &mut s);
        } else {
            s.next_scan = data.scan_frames;
            if self.cleanup_scan(index, &data, &mut s) {
                self.cleanup_fire(index, &data, &mut s);
            } else if s.move_range != 0.0 && self.cleanup_ai_ready(index) {
                let p = self.objects[index].as_ref().unwrap().position;
                if rsage_compat::numeric::hypot(p[0] - s.position[0], p[1] - s.position[1]) < 25.0 {
                    s.move_range = 0.0;
                } else {
                    self.cleanup_move(id, s.position);
                }
            }
        }
        self.objects[index]
            .as_mut()
            .unwrap()
            .cleanup
            .insert(slot, s);
        SLEEP_NONE
    }

    fn cleanup_ai_ready(&self, index: usize) -> bool {
        self.objects[index]
            .as_ref()
            .unwrap()
            .ai
            .as_ref()
            .is_some_and(|ai| ai.is_idle() || ai.state() == Some(ai::AI_BUSY))
    }

    /// fireWhenReady deliberately does not gate aiAttackObject on m_inRange.
    fn cleanup_fire(&mut self, index: usize, data: &Data, s: &mut State) {
        let mut target = s.target.filter(|&id| self.object(id).is_some());
        if let Some(t) = target
            && s.move_range == 0.0
        {
            let p = self.objects[index].as_ref().unwrap().position;
            let q = self.object(t).unwrap().position;
            if rsage_compat::numeric::hypot(p[0] - q[0], p[1] - q[1]) < s.fire_range {
                s.in_range = true;
            } else if s.in_range {
                s.next_scan = self.random.logic.int(0, 3) as u32;
                s.target = None;
                if s.next_scan == 0 {
                    self.cleanup_scan(index, data, s);
                    s.next_scan = data.scan_frames;
                    target = None;
                }
            } else {
                s.in_range = false;
            }
        }
        if let Some(target) = target
            && self.cleanup_ai_ready(index)
        {
            self.set_weapon_lock(index, data.weapon_slot, false);
            let id = self.objects[index].as_ref().unwrap().actor.id;
            self.command(id, CommandSource::Ai, |ai, world, rng, effects, _, ctx| {
                ai.attack_object(
                    world,
                    id,
                    rng,
                    effects,
                    ctx,
                    target,
                    false,
                    false,
                    CommandSource::Ai,
                )
            });
        }
    }

    /// scanClosestTarget: closest CLEANUP_HAZARD, regardless of ownership.
    fn cleanup_scan(&self, index: usize, data: &Data, s: &mut State) -> bool {
        let me = self.objects[index].as_ref().unwrap();
        let (center, range) = if s.move_range > 0.0 {
            (s.position, data.scan_range + s.move_range)
        } else {
            (me.position, data.scan_range)
        };
        // Factory-only worlds have no terrain/partition to search.
        let (Some(terrain), Some(partition)) = (&self.terrain, &self.partition) else {
            s.target = None;
            return false;
        };
        let extent = terrain.info().maximum_pathfind_extent;
        let off_map = |p: [f32; 3]| {
            p[0] < extent.lo[0] || p[1] < extent.lo[1] || p[0] > extent.hi[0] || p[1] > extent.hi[1]
        };
        s.target = partition.closest(
            0,
            center,
            range,
            |id| {
                let p = self.object(id)?.position;
                Some((p[0] - center[0]).powi(2) + (p[1] - center[1]).powi(2))
            },
            |id| {
                let Some(o) = self.object(id) else {
                    return false;
                };
                self.templates[o.template].is_kind_of("CLEANUP_HAZARD")
                    && off_map(o.position) == off_map(me.position)
            },
        );
        s.target.is_some()
    }
}
