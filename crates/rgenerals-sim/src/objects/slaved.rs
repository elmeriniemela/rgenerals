//! SlavedUpdate: drone guard/scout/attack priorities and the battle drone repair cycle.
use super::*;
use std::f32::consts::PI;

/// SlavedUpdateModuleData gameplay fields. Duration fields are logic frames.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Data {
    pub guard_max: f32,
    pub guard_wander: f32,
    pub attack_range: f32,
    pub attack_wander: f32,
    pub scout_range: f32,
    pub scout_wander: f32,
    pub spotting_range: f32,
    pub repair_rate: f32,
    pub repair_below: i32,
    pub repair_range: f32,
    pub repair_min_altitude: f32,
    pub repair_max_altitude: f32,
    pub min_ready: u32,
    pub max_ready: u32,
    pub min_weld: u32,
    pub max_weld: u32,
    /// RepairWeldingSys is named: each weld start makes sparks and RepairSparks.
    #[serde(default)]
    pub welding: bool,
    /// StayOnSameLayerAsMaster: each update takes the master's bridge layer.
    #[serde(default)]
    pub same_layer: bool,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
enum Repair {
    #[default]
    None,
    Unpacking,
    Ready,
    Extending,
    Welding,
    Retracting,
}
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct State {
    offset: [f32; 3],
    wait: u32,
    repair: Repair,
    repairing: bool,
    pub(super) panic: bool,
    /// The arm's `setRepairModelConditionStates` flag: PACKING (the
    /// onObjectCreated default of a repairer), UNPACKING, FIRING_B or FIRING_C.
    #[serde(default)]
    arm: Arm,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
enum Arm {
    #[default]
    Packing,
    Unpacking,
    Extending,
    Retracting,
}
impl Arm {
    fn flag(self) -> &'static str {
        match self {
            Arm::Packing => "PACKING",
            Arm::Unpacking => "UNPACKING",
            Arm::Extending => "FIRING_B",
            Arm::Retracting => "FIRING_C",
        }
    }
}
impl State {
    pub(super) fn hash_state(&self, crc: &mut Crc) {
        for v in self.offset {
            crc.update(&v.to_bits().to_le_bytes());
        }
        crc.update(&self.wait.to_le_bytes());
        crc.update(&[
            self.repair as u8,
            u8::from(self.repairing),
            u8::from(self.panic),
        ]);
    }
}
// SlavedUpdate.h: LOGICFRAMES_PER_SECOND / 4 (integer division).
const UPDATE_RATE: u32 = 30 / 4;

impl World {
    /// A repairing slave's arm model condition (none without RepairRatePerSecond).
    pub(super) fn slave_arm_flag(o: &Object) -> Option<&'static str> {
        o.modules
            .iter()
            .any(|m| matches!(m, ModuleData::Slaved { data, .. } if data.repair_rate > 0.0))
            .then(|| o.slave.arm.flag())
    }
    /// startSlavedEffects, shared by ObjectCreationList and SpawnBehavior.
    pub(super) fn enslave(&mut self, id: u32, master: u32) {
        let Some(index) = self.index(id) else { return };
        self.enslave_mob_member(index, master);
        let o = self.objects[index].as_ref().unwrap();
        let data = o.modules.iter().find_map(|m| match m {
            ModuleData::Slaved { data, .. } => Some(*data),
            _ => None,
        });
        let Some(data) = data else { return };
        let stealth = self.object(master).is_some_and(|o| o.stealthed);
        let angle = self.random.logic.int(0, (2.0 * PI) as i32) as f32;
        let o = self.objects[index].as_mut().unwrap();
        o.slaver = Some(master);
        o.unselectable = true;
        o.slave.offset = [
            data.guard_max * rgenerals_compat::numeric::cos(angle),
            data.guard_max * rgenerals_compat::numeric::sin(angle),
            0.0,
        ];
        if stealth {
            self.enable_stealth(index);
        }
    }
    fn slave_move(&mut self, id: u32, goal: [f32; 3]) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.move_to_position(
                view,
                id,
                rng,
                effects,
                ctx,
                goal,
                true,
                false,
                CommandSource::Ai,
            )
        });
    }
    fn slave_set_panic(&mut self, index: usize, panic: bool) {
        if self.objects[index].as_ref().unwrap().slave.panic != panic {
            self.objects[index].as_mut().unwrap().slave.panic = panic;
            self.install_locomotor(index, LOCOMOTORSET_NORMAL)
                .expect("prepared drone locomotor set");
        }
    }
    fn slave_end_repair(&mut self, index: usize) {
        let o = self.objects[index].as_mut().unwrap();
        if o.slave.repair != Repair::None {
            o.slave.repair = Repair::None;
            o.slave.wait = UPDATE_RATE;
            o.slave.repairing = false;
            o.slave.arm = Arm::Packing;
        }
        let id = o.actor.id;
        self.slave_set_panic(index, false);
        if let Some(loco) = self.locomotors.get_mut(&id) {
            loco.set_ultra_accurate(false);
            loco.set_precise_z(false);
        }
    }
    fn slave_ready(&mut self, index: usize, master: [f32; 3], data: Data) {
        let o = self.objects[index].as_mut().unwrap();
        match o.slave.repair {
            Repair::None => {
                o.slave.repair = Repair::Unpacking;
                o.slave.wait = 15;
                o.slave.arm = Arm::Unpacking;
            }
            Repair::Welding => {
                o.slave.repair = Repair::Retracting;
                o.slave.wait = 5;
                o.slave.arm = Arm::Retracting;
                if data.repair_range != 0.0 {
                    let id = o.actor.id;
                    let angle = self.random.logic.int(0, (2.0 * PI) as i32) as f32;
                    let mut goal = [
                        master[0] + data.repair_range * rgenerals_compat::numeric::cos(angle),
                        master[1] + data.repair_range * rgenerals_compat::numeric::sin(angle),
                        0.0,
                    ];
                    goal[2] = self.ground_height(goal[0], goal[1])
                        + self
                            .random
                            .logic
                            .real(data.repair_min_altitude, data.repair_max_altitude);
                    self.objects[index].as_mut().unwrap().slave.offset = goal;
                    self.slave_set_panic(index, true);
                    if let Some(loco) = self.locomotors.get_mut(&id) {
                        loco.set_ultra_accurate(true);
                        loco.set_precise_z(true);
                    }
                    self.slave_move(id, goal);
                }
            }
            _ => {
                o.slave.repair = Repair::Ready;
                o.slave.wait = self
                    .random
                    .logic
                    .int(data.min_ready as i32, data.max_ready as i32)
                    as u32;
            }
        }
    }
    fn slave_repair(&mut self, index: usize, master: u32, data: Data) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, position, state, wait) = (o.actor.id, o.position, o.slave.repair, o.slave.wait);
        let m = self.object(master).unwrap();
        let master_position = m.position;
        let circle = self.bounding_circle_radius(m.template).unwrap_or(0.0);
        let half_height = self
            .attack_geometry
            .get(m.template)
            .map_or(0.0, |g| g.0 * 0.5);
        let radius = match self.retained.geometries[m.template].shape {
            crate::partition::Shape::Sphere => circle,
            crate::partition::Shape::Cylinder => circle.max(half_height),
            crate::partition::Shape::Box => (circle * circle + half_height * half_height).sqrt(),
        };
        let distance = self.slave_distance(position, master_position, index, true);
        if distance < 12.0 * 12.0 {
            match state {
                Repair::None => self.slave_ready(index, master_position, data),
                Repair::Ready | Repair::Extending if wait == 0 => {
                    let s = &mut self.objects[index].as_mut().unwrap().slave;
                    if state == Repair::Ready {
                        s.repair = Repair::Extending;
                        s.wait = 5;
                        s.arm = Arm::Extending;
                    } else {
                        s.repair = Repair::Welding;
                        s.wait = self
                            .random
                            .logic
                            .int(data.min_weld as i32, data.max_weld as i32)
                            as u32;
                        s.repairing = true;
                        // Sparks at RepairWeldingFXBone for the weld; the client
                        // makes them (the sound plays at the drone's position).
                        if data.welding {
                            let frames = s.wait;
                            self.notices
                                .push(Notice::RepairWelding { object: id, frames });
                            self.sound(id, SoundSource::Misc("RepairSparks"), Some(position), None);
                        }
                    }
                }
                Repair::Unpacking | Repair::Welding | Repair::Retracting if wait == 0 => {
                    self.slave_ready(index, master_position, data)
                }
                _ => {}
            }
        } else {
            self.objects[index].as_mut().unwrap().slave.repairing = false;
            if let Some(loco) = self.locomotors.get_mut(&id) {
                loco.set_precise_z(distance < (radius * 2.0).powi(2));
            }
            let mut goal = master_position;
            goal[2] += self
                .random
                .logic
                .real(data.repair_min_altitude, data.repair_max_altitude);
            self.slave_move(id, goal);
            if wait == 0 {
                self.slave_ready(index, master_position, data);
            }
        }
        if distance < 12.0 * 12.0 && self.objects[index].as_ref().unwrap().slave.repairing {
            let mi = self.index(master).unwrap();
            self.heal(mi, data.repair_rate, id);
        }
    }
    /// PartitionManager FROM_BOUNDINGSPHERE_2D to a point (not to its geometry).
    fn slave_distance(&self, from: [f32; 3], to: [f32; 3], index: usize, boundary: bool) -> f32 {
        let radius = if boundary {
            let template = self.objects[index].as_ref().unwrap().template;
            self.bounding_circle_radius(template).unwrap_or(0.0)
        } else {
            0.0
        };
        crate::geometry::boundary_distance(from, to, radius, 0.0).0
    }
    /// `SlavedUpdate::stopSlavedEffects` (`onSlaverDie`): no master or guard offset,
    /// selectable again and no longer DISABLED_HELD.
    pub(super) fn stop_slaved_effects(&mut self, index: usize) {
        let o = self.objects[index].as_mut().unwrap();
        o.slaver = None;
        o.slave.offset = [0.0; 3];
        o.unselectable = false;
        o.held = false;
    }
    pub(super) fn update_slaved(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_mut().unwrap();
        o.slave.wait = o.slave.wait.saturating_sub(1);
        if o.slave.repair == Repair::None {
            if o.slave.wait > 0 {
                return SLEEP_NONE;
            }
            o.slave.wait = UPDATE_RATE;
        }
        let ModuleData::Slaved { data, .. } = o.modules[slot] else {
            unreachable!()
        };
        let Some(master) = o.slaver else {
            return SLEEP_NONE;
        };
        if Self::effectively_dead(o) {
            return SLEEP_FOREVER;
        }
        let (id, position) = (o.actor.id, o.position);
        if o.ai.as_ref().and_then(Ai::motion).is_none() || !self.locomotors.contains_key(&id) {
            return SLEEP_NONE;
        }
        let Some(m) = self
            .object(master)
            .filter(|m| !Self::effectively_dead(m) && !m.unmanned)
        else {
            self.stop_slaved_effects(index);
            self.objects[index].as_mut().unwrap().unmanned = true;
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
            });
            if let Some((h, _)) = self.physics.get(&id) {
                self.scheduler.set_wake_delay(*h, self.tick, SLEEP_NONE);
            }
            return SLEEP_NONE;
        };
        let (master_position, player, health) = (
            m.position,
            m.actor.player,
            if data.repair_rate > 0.0 {
                (m.actor.health / m.max_health * 100.0) as i32
            } else {
                100
            },
        );
        let target =
            m.ai.as_ref()
                .and_then(Ai::current_victim)
                .and_then(|t| self.object(t))
                .map(|o| o.position);
        let destination =
            m.ai.as_ref()
                .and_then(Ai::motion)
                .and_then(|m| m.path())
                .map(|p| p.last().pos);
        let master_index = self.index(master).unwrap();
        if player != self.objects[index].as_ref().unwrap().actor.player {
            self.defect(id, player, 0);
        }
        if data.same_layer {
            let layer = Self::object_layer(self.objects[master_index].as_ref().unwrap());
            self.set_object_layer(index, layer);
        }
        self.objects[master_index].as_mut().unwrap().drone_spotting = false;
        if health <= data.repair_below {
            self.slave_repair(index, master, data);
            return SLEEP_NONE;
        }
        if data.attack_range != 0.0
            && let Some(target) = target
        {
            self.slave_end_repair(index);
            let distance = self.slave_distance(position, target, index, true);
            let goal = self.slave_goal(
                index,
                master_position,
                target,
                data.attack_range,
                data.attack_wander,
                distance,
            );
            self.slave_move(id, goal);
            if distance < data.spotting_range * data.spotting_range {
                self.objects[master_index].as_mut().unwrap().drone_spotting = true;
            }
            return SLEEP_NONE;
        }
        if data.scout_range != 0.0
            && let Some(destination) = destination
            && self.slave_distance(master_position, destination, master_index, true)
                > (data.guard_max * 0.5).powi(2)
        {
            self.slave_end_repair(index);
            let distance = self.slave_distance(position, destination, index, true);
            let goal = self.slave_goal(
                index,
                master_position,
                destination,
                data.scout_range,
                data.scout_wander,
                distance,
            );
            self.slave_move(id, goal);
            return SLEEP_NONE;
        }
        if health < 100 {
            self.slave_repair(index, master, data);
            return SLEEP_NONE;
        }
        let o = self.objects[index].as_ref().unwrap();
        let mut pinned = [
            master_position[0] + o.slave.offset[0],
            master_position[1] + o.slave.offset[1],
            master_position[2],
        ];
        let idle =
            o.ai.as_ref()
                .is_some_and(|a| a.state() == Some(ai::AI_IDLE));
        let squared = |a: [f32; 3], b: [f32; 3]| {
            a.into_iter()
                .zip(b)
                .map(|(a, b)| (a - b) * (a - b))
                .sum::<f32>()
        };
        if data.guard_max != 0.0
            && ((idle && squared(position, pinned) > 225.0)
                || squared(position, master_position) > (2.0 * data.guard_max).powi(2))
        {
            self.slave_end_repair(index);
            // Source intentionally uses GuardMaxRange rather than GuardWanderRange,
            // and adds the new offset to the already pinned position.
            if data.guard_wander != 0.0 {
                let angle = self.random.logic.int(0, (2.0 * PI) as i32) as f32;
                let offset = [
                    data.guard_max * rgenerals_compat::numeric::cos(angle),
                    data.guard_max * rgenerals_compat::numeric::sin(angle),
                    0.0,
                ];
                self.objects[index].as_mut().unwrap().slave.offset = offset;
                pinned[0] += offset[0];
                pinned[1] += offset[1];
            }
            self.slave_move(id, pinned);
        }
        SLEEP_NONE
    }
    fn slave_goal(
        &mut self,
        index: usize,
        master: [f32; 3],
        target: [f32; 3],
        range: f32,
        wander: f32,
        distance: f32,
    ) -> [f32; 3] {
        let mut goal = target;
        if distance > range * range {
            let vector = [
                target[0] - master[0],
                target[1] - master[1],
                target[2] - master[2],
            ];
            let length = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
            if length > 0.0 {
                for i in 0..3 {
                    goal[i] = master[i] + vector[i] / length * range;
                }
            }
        }
        if wander != 0.0 {
            let angle = self.random.logic.int(0, (2.0 * PI) as i32) as f32;
            let offset = [
                wander * rgenerals_compat::numeric::cos(angle),
                wander * rgenerals_compat::numeric::sin(angle),
                0.0,
            ];
            self.objects[index].as_mut().unwrap().slave.offset = offset;
            goal[0] += offset[0];
            goal[1] += offset[1];
        }
        goal
    }
}
