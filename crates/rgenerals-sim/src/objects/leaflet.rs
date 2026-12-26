//! `LeafletDropBehavior`: the Leaflet Drop canister disables the enemy infantry and
//! vehicles around it. See docs/AIRCRAFT.md#leaflet-drop.
use super::*;

impl World {
    /// `LeafletDropBehavior::update`: before the start frame (creation + Delay) it sleeps
    /// forever, so a canister created with a delay only acts in `onDie`.
    pub(super) fn update_leaflet_drop(&mut self, index: usize, slot: usize) -> u32 {
        let o = self.objects[index].as_mut().unwrap();
        let ModuleData::LeafletDrop { delay, .. } = o.modules[slot] else {
            unreachable!()
        };
        // The constructor's m_startFrame, taken on the first update here.
        if o.leaflet_start == 0 {
            o.leaflet_start = self.tick + delay;
        }
        if self.tick < o.leaflet_start {
            return SLEEP_FOREVER;
        }
        self.leaflet_disable_attack(index);
        SLEEP_NONE
    }
    /// `doDisableAttack`: DISABLED_EMP for DisabledDuration on every enemy INFANTRY or
    /// VEHICLE within AffectRadius (FROM_BOUNDINGSPHERE_3D from the canister's position).
    pub(super) fn leaflet_disable_attack(&mut self, index: usize) {
        let o = self.objects[index].as_ref().unwrap();
        let Some(&ModuleData::LeafletDrop {
            disabled, radius, ..
        }) = o
            .modules
            .iter()
            .find(|m| matches!(m, ModuleData::LeafletDrop { .. }))
        else {
            return;
        };
        let (id, position) = (o.actor.id, o.position);
        let (Some(system), Some(partition)) = (self.projectiles.as_ref(), self.partition.as_ref())
        else {
            return;
        };
        if radius <= 0.0 {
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
        let victims = partition.in_range(position, radius, distance);
        let until = self.tick + disabled;
        for (victim, _) in victims {
            let Some(v) = self.index(victim) else {
                continue;
            };
            let o = self.objects[v].as_ref().unwrap();
            let t = &self.templates[o.template];
            if victim == id
                || !(t.is_kind_of("INFANTRY") || t.is_kind_of("VEHICLE"))
                || self.object(id).is_none_or(|canister| {
                    self.object_relationship(o, canister) != crate::players::Relationship::Enemies
                })
            {
                continue;
            }
            self.set_emp_until(v, until);
        }
    }
}
