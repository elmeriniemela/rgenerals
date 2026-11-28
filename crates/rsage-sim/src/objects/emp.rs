//! `EMPUpdate`: the EMP pulse object disables vehicles and faction structures around
//! it once its fade starts, and downs aircraft in the air. See
//! docs/AIRCRAFT.md#emp.
use super::*;

/// `EMPUpdateModuleData`'s simulation fields.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EmpData {
    /// Lifetime, StartFadeTime and DisabledDuration in frames.
    pub life: u32,
    pub fade: u32,
    pub disabled: u32,
    pub radius: f32,
    /// DoesNotAffect holds ALLIES.
    pub spare_allies: bool,
    pub spare_own_buildings: bool,
}

impl World {
    /// DISABLED_EMP now.
    pub fn emp_disabled(&self, id: u32) -> bool {
        self.object(id).is_some_and(|o| o.emp_until > self.tick)
    }
    /// `Object::setDisabledUntil(DISABLED_EMP)`: the first disabling edge takes a
    /// power plant's production away and ends spy vision (`onDisabledEdge`).
    pub(super) fn set_emp_until(&mut self, index: usize, frame: u32) {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let edge = !o.disabled(now);
        o.emp_until = frame;
        if edge && frame > now {
            self.disabled_power_edge(index, true);
            self.spy_vision_disabled_edge(index, true);
        }
    }
    /// `EMPUpdate::update`: at StartFadeTime the pulse disables; at Lifetime it dies.
    /// The scale, tint and flash are presentation.
    pub(super) fn update_emp(&mut self, index: usize, data: &EmpData) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        // The constructor's frame, taken on the first update.
        let start = *o.emp_start.get_or_insert(now);
        let id = o.actor.id;
        if now == start + data.fade {
            self.emp_disable_attack(index, data);
        }
        if now >= start + data.life {
            self.kill_object(id);
        }
        SLEEP_NONE
    }
    /// `EMPUpdate::doDisableAttack`.
    fn emp_disable_attack(&mut self, index: usize, data: &EmpData) {
        let o = self.objects[index].as_ref().unwrap();
        let (id, player, position, producer) = (o.actor.id, o.actor.player, o.position, o.producer);
        // A pulse aimed at an airborne victim affects only airborne targets.
        let intended = self
            .object(producer)
            .and_then(|p| p.ai.as_ref())
            .and_then(Ai::current_victim);
        let only_airborne = intended
            .and_then(|v| self.object(v))
            .is_some_and(|v| v.airborne_target);
        let (Some(system), Some(partition)) = (self.projectiles.as_ref(), self.partition.as_ref())
        else {
            return;
        };
        if data.radius <= 0.0 {
            return;
        }
        let bounds = &system.bounds;
        let distance = |other: u32| {
            let o = self.object(other)?;
            Some(crate::projectile::point_distance_squared(
                position,
                o.position,
                &bounds[o.template],
            ))
        };
        let victims = partition.in_range(position, data.radius, distance);
        let until = self.tick + data.disabled;
        let mut processed = false;
        for (victim, _) in victims {
            let Some(v) = self.index(victim) else {
                continue;
            };
            let o = self.objects[v].as_ref().unwrap();
            let t = &self.templates[o.template];
            if victim == id || (only_airborne && !o.airborne_target) {
                continue;
            }
            let structure = t.is_kind_of("STRUCTURE");
            if data.spare_own_buildings && structure && o.actor.player == player {
                continue;
            }
            if !t.is_kind_of("VEHICLE") && !structure && !t.is_kind_of("SPAWNS_ARE_THE_WEAPONS") {
                continue;
            }
            if t.is_kind_of("AIRCRAFT") && o.airborne_target {
                // Downed outright (the original's @todo DEADSTICK); the black tint is
                // presentation.
                if !t.is_kind_of("EMP_HARDENED") {
                    self.kill_object(victim);
                }
                continue;
            }
            if structure {
                if !t.kind_of.iter().any(|k| k.starts_with("FS_")) {
                    continue;
                }
            } else if data.spare_allies && self.player_allies(o.actor.player, player) {
                continue;
            }
            self.set_emp_until(v, until);
            processed |= intended == Some(victim);
        }
        // A missed aircraft victim close enough is disabled anyway (lengthSqr against
        // radius * 2, as the original compares).
        if let Some(victim) = intended.filter(|_| !processed)
            && let Some(v) = self.index(victim)
        {
            let o = self.objects[v].as_ref().unwrap();
            let t = &self.templates[o.template];
            let d = [
                o.position[0] - position[0],
                o.position[1] - position[1],
                o.position[2] - position[2],
            ];
            let length_sqr = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            if t.is_kind_of("AIRCRAFT")
                && !t.is_kind_of("EMP_HARDENED")
                && (length_sqr <= data.radius * 2.0 || length_sqr <= 40.0 * 40.0)
            {
                self.set_emp_until(v, until);
            }
        }
    }
}
