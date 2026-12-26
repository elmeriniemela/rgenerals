//! Civilian repulsors (AIData EnableRepulsors). A CAN_BE_REPULSED object gets an
//! `ObjectRepulsorHelper`; damage marks it REPULSOR for two seconds, and idle or
//! wandering repulsible objects run from the closest repulsor in vision range
//! (`AI::findClosestRepulsor`, AI_MOVE_AWAY_FROM_REPULSORS, then AI_WANDER_IN_PLACE).
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::*;

impl World {
    fn repulsor_helper(&self, index: usize) -> Option<(usize, f32)> {
        let o = self.objects[index].as_ref()?;
        o.modules.iter().enumerate().find_map(|(slot, m)| match m {
            ModuleData::RepulsorHelper { vision, .. } => Some((slot, *vision)),
            _ => None,
        })
    }
    /// `Object::setStatus(OBJECT_STATUS_REPULSOR, on)`: setting it (again) wakes the
    /// ObjectRepulsorHelper two seconds later to clear it.
    pub(super) fn set_repulsor(&mut self, index: usize, on: bool) {
        self.objects[index].as_mut().unwrap().repulsor = on;
        if on
            && let Some((slot, _)) = self.repulsor_helper(index)
            && let Some(h) = self.module_handle(index, slot)
        {
            self.scheduler.set_wake_delay(h, self.tick, 2 * 30); // 2 * LOGICFRAMES_PER_SECOND
        }
    }
    /// ActiveBody::attemptDamage: damaged repulsible objects scare other ones.
    pub(super) fn repulsor_on_damage(&mut self, index: usize) {
        if self.repulsor_helper(index).is_some() {
            self.set_repulsor(index, true);
        }
    }
    /// `ObjectRepulsorHelper::update`.
    pub(super) fn update_repulsor_helper(&mut self, index: usize) -> u32 {
        self.objects[index].as_mut().unwrap().repulsor = false;
        SLEEP_FOREVER
    }
    /// `AI::findClosestRepulsor(obj, obj->getVisionRange())` for a repulsible object
    /// (the helper exists only when repulsors are enabled): the closest object by
    /// bounding circles that is flagged REPULSOR, or a living enemy that can attack
    /// (a structure only if it can attack, never INERT), not stealthed undetected.
    pub(super) fn closest_repulsor(&self, id: u32, position: [f32; 3]) -> Option<u32> {
        let index = self.index(id)?;
        let (_, vision) = self.repulsor_helper(index)?;
        let me = self.objects[index].as_ref().unwrap();
        let range = vision * me.sight_scalar;
        let my_radius = self.bounding_circle_radius(me.template).unwrap_or(0.0);
        let distance = |other: u32| {
            let o = self.object(other)?;
            let radius = self.bounding_circle_radius(o.template).unwrap_or(0.0);
            Some(geometry::boundary_distance(position, o.position, my_radius, radius).0)
        };
        let allow = |other: u32| {
            let Some(o) = self.object(other) else {
                return false;
            };
            // PartitionFilterRejectByObjectStatus: stealthed and neither detected nor
            // disguised.
            if self.stealthed_undetected(other) && o.disguised.is_none() {
                return false;
            }
            // PartitionFilterRepulsor.
            if o.repulsor {
                return true;
            }
            if Self::effectively_dead(o) || !self.hostile(me, o) {
                return false;
            }
            let t = &self.templates[o.template];
            if t.is_kind_of("STRUCTURE") {
                return self.is_able_to_attack(o);
            }
            !t.is_kind_of("INERT") && self.is_able_to_attack(o)
        };
        self.partition
            .as_ref()?
            .closest(id, position, range, distance, allow)
    }
    /// `getVisionRange() + AIData RepulsedDistance`: the safe path's repulsor radius.
    pub(super) fn repulsed_radius(&self, id: u32) -> f32 {
        let Some(index) = self.index(id) else {
            return 0.0;
        };
        let vision = self.repulsor_helper(index).map_or(0.0, |(_, v)| v);
        vision * self.objects[index].as_ref().unwrap().sight_scalar
            + self.ai_config.repulsed_distance
    }
    /// `WanderAboutPointRadius` of the SET_WANDER locomotor, or of the current one
    /// when the template has no such set (chooseLocomotorSet keeps it).
    pub(super) fn wander_about_point_radius(&self, id: u32) -> Option<f32> {
        let index = self.index(id)?;
        match self.set_spec(index, mob::LOCOMOTORSET_WANDER) {
            Some(spec) => Some(spec.locomotor.wander_about_point_radius),
            None => self
                .locomotors
                .get(&id)
                .map(|l| l.definition().wander_about_point_radius),
        }
    }
    /// doNamedSetRepulsor / doTeamSetRepulsor.
    pub(super) fn script_set_repulsor(&mut self, ids: Vec<u32>, on: bool) {
        for id in ids {
            if let Some(index) = self.index(id) {
                self.set_repulsor(index, on);
            }
        }
    }
}
