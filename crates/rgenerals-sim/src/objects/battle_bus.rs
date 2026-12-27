//! `BattleBusSlowDeathBehavior`: the Battle Bus's first death (UndeadBody's second
//! life) throws it into the air and lands it as a held hulk that its passengers keep
//! alive; empty for EmptyHulkDestructionDelay it dies for good. See
//! docs/ATTACK.md#battle-bus.
use super::*;

/// GROUND_CHECK_DELAY: frames before the landing check, so it does not land on the
/// way up.
const GROUND_CHECK_DELAY: u32 = 10;
/// EMPTY_HULK_CHECK_DELAY.
const EMPTY_HULK_CHECK_DELAY: u32 = 15;

/// `BattleBusSlowDeathBehaviorModuleData` beyond SlowDeathBehavior's fields.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BusDeath {
    pub fx_start: Option<String>,
    pub ocl_start: Option<String>,
    pub fx_hit_ground: Option<String>,
    pub ocl_hit_ground: Option<String>,
    pub throw_force: f32,
    /// PercentDamageToPassengers as a fraction.
    pub passenger_damage: f32,
    /// EmptyHulkDestructionDelay in frames (0: never).
    pub empty_delay: u32,
}

/// m_isInFirstDeath, m_groundCheckFrame and m_penaltyDeathFrame (m_isRealDeath is the
/// object's ordinary slow death).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Bus {
    pub first_death: bool,
    pub ground_check: u32,
    pub penalty: u32,
}

impl World {
    /// `UndeadBody::startSecondLife`'s slow-death roll among the applicable modules;
    /// a BattleBusSlowDeathBehavior picked here begins the first death.
    pub(super) fn start_second_life(&mut self, index: usize, death: &str, damage: f32) {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let status = self.death_status(id);
        let level = ["REGULAR", "VETERAN", "ELITE", "HEROIC"][usize::from(o.level)];
        // The intercepted damage is clipped to the health left: no overkill.
        let candidates: Vec<_> = o
            .modules
            .iter()
            .enumerate()
            .filter_map(|(slot, m)| match m {
                ModuleData::SlowDeath { data, .. }
                    if data.mux.applicable(death, level, &status) =>
                {
                    Some((
                        slot,
                        data.bus.clone(),
                        data.weight(damage, damage, o.max_health),
                    ))
                }
                _ => None,
            })
            .collect();
        let total: i32 = candidates.iter().map(|(_, _, w)| w).sum();
        if total <= 0 {
            return;
        }
        let mut roll = self.random.logic.int(1, total);
        for (slot, bus, weight) in candidates {
            roll -= weight;
            if roll > 0 {
                continue;
            }
            match bus {
                Some(bus) => self.begin_bus_death(index, slot, &bus),
                None => self.boundary(id, "undead body: a plain slow death on the second life"),
            }
            return;
        }
    }
    /// `BattleBusSlowDeathBehavior::beginSlowDeath` outside a real death.
    fn begin_bus_death(&mut self, index: usize, slot: usize, bus: &BusDeath) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        self.objects[index].as_mut().unwrap().bus = Some(Bus {
            first_death: true,
            ground_check: self.tick + GROUND_CHECK_DELAY,
            penalty: 0,
        });
        if let Some(fx) = &bus.fx_start {
            self.death_fx(id, fx, false);
        }
        if let Some(ocl) = &bus.ocl_start {
            self.create_ocl(ocl, id);
        }
        self.idle_object(id);
        let stick = self
            .locomotors
            .get(&id)
            .is_some_and(|l| l.definition().stick_to_ground);
        if self.physics.contains_key(&id) {
            let physics = &mut self.physics.get_mut(&id).unwrap().1;
            physics.clear_acceleration();
            physics.scrub_velocity_2d(0.0);
            // applyShock: the throw less ShockResistance.
            let scale = 1.0 - physics.definition().shock[0].clamp(0.0, 1.0);
            self.physics_force(id, [0.0, 0.0, bus.throw_force * scale]);
            // applyRandomRotation: integer draws of -1, 0 or 1 (GameLogicRandomValue).
            if !stick {
                let r = [(); 3].map(|_| self.random.logic.int(-1, 1) as f32);
                self.physics
                    .get_mut(&id)
                    .unwrap()
                    .1
                    .apply_random_rotation(r);
            }
        }
        self.damage_contained(index, bus.passenger_damage, false);
        self.wake_module(index, slot);
    }
    /// `BattleBusSlowDeathBehavior::update` outside a real death.
    pub(super) fn update_bus(&mut self, index: usize, bus: &BusDeath) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        let Some(mut state) = o.bus else {
            return SLEEP_FOREVER;
        };
        if state.first_death {
            if state.ground_check >= now || self.height_above_terrain(o) > 0.0 {
                return SLEEP_NONE;
            }
            // Landed: the second-life hulk, stopped and held.
            state.first_death = false;
            self.objects[index].as_mut().unwrap().bus = Some(state);
            if let Some(fx) = &bus.fx_hit_ground {
                self.death_fx(id, fx, false);
            }
            if let Some(ocl) = &bus.ocl_hit_ground {
                self.create_ocl(ocl, id);
            }
            let o = self.objects[index].as_mut().unwrap();
            o.conditions.second_life = true;
            self.idle_object(id);
            if let Some((_, physics)) = self.physics.get_mut(&id) {
                physics.clear_acceleration();
                physics.scrub_velocity_2d(0.0);
            }
            self.objects[index].as_mut().unwrap().held = true;
            return if bus.empty_delay == 0 {
                SLEEP_FOREVER
            } else {
                SLEEP_NONE
            };
        }
        if Self::transport_data_of(o).is_none() {
            return SLEEP_FOREVER;
        }
        let riders = self.riders(id).len();
        if state.penalty != 0 {
            if riders > 0 {
                state.penalty = 0;
            } else if now > state.penalty {
                // PENALTY damage and EXTRA_4 keep effects and this module out of it.
                self.kill_object_as(id, crate::damage_types::DamageType::Penalty, "EXTRA_4");
                return SLEEP_FOREVER;
            }
        } else if riders == 0 {
            state.penalty = now + bus.empty_delay;
        }
        if let Some(o) = self.objects[index].as_mut() {
            o.bus = Some(state);
        }
        EMPTY_HULK_CHECK_DELAY
    }
    /// Wake module `slot` of the object now.
    pub(super) fn wake_module(&mut self, index: usize, slot: usize) {
        let o = self.objects[index].as_ref().unwrap();
        if let Some(h) = o
            .handles
            .iter()
            .copied()
            .find(|&h| self.module_refs[h].slot == slot)
        {
            self.scheduler.set_wake_delay(h, self.tick, SLEEP_NONE);
        }
    }
}
