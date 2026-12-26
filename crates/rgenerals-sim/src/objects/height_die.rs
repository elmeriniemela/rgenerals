//! `HeightDieUpdate`: bombs, the Fuel Air gas and similar objects die once they fall
//! below their target height. See docs/AIRCRAFT.md#payload-delivery.
use super::*;

/// The update's `m_earliestDeathFrame`, `m_lastPosition` and `m_hasDied`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct State {
    earliest: u32,
    last: [f32; 3],
    died: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            earliest: u32::MAX,
            last: [-1.0; 3],
            died: false,
        }
    }
}

impl World {
    /// `HeightDieUpdate::update`: after InitialDelay and outside any container, the
    /// object dies when it is below TargetHeight above the terrain (the bridge deck
    /// under it, with TargetHeightIncludesStructures) and, with OnlyWhenMovingDown,
    /// lower than last frame. Including structures, the tallest structure within its
    /// bounding circle raises the target to its height when that is greater.
    /// DestroyAttachedParticlesAtHeight is particle cleanup only.
    pub(super) fn update_height_die(&mut self, index: usize, slot: usize) -> u32 {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let ModuleData::HeightDie {
            target_height,
            includes_structures,
            only_moving_down,
            snap_to_ground,
            initial_delay,
            ..
        } = o.modules[slot]
        else {
            unreachable!()
        };
        if o.height_die.earliest == u32::MAX {
            o.height_die.earliest = now.saturating_add(initial_delay);
        }
        if o.height_die.earliest > now {
            return SLEEP_NONE;
        }
        let (id, position, template) = (o.actor.id, o.position, o.template);
        if o.contained_by.is_some() {
            o.height_die.last = position;
            return SLEEP_NONE;
        }
        if !o.height_die.died {
            let direction_ok = !only_moving_down || position[2] < o.height_die.last[2];
            let mut terrain = self.ground_height(position[0], position[1]);
            if includes_structures && let Some(t) = self.terrain() {
                let layer = t.highest_layer_for_destination(position);
                if layer != crate::route::LAYER_GROUND {
                    terrain = terrain.max(t.layer_height(position[0], position[1], layer));
                }
            }
            let mut target = terrain + target_height;
            if includes_structures {
                let tallest = self.tallest_structure_within(id, position, template);
                if tallest > target_height {
                    target = tallest + terrain;
                }
            }
            if position[2] < target && direction_ok {
                if snap_to_ground || position[2] < terrain {
                    let _ = self.set_position(id, [position[0], position[1], terrain]);
                }
                self.kill_object(id);
                if let Some(o) = self.objects[index].as_mut() {
                    o.height_die.died = true;
                }
            }
        }
        if let Some(o) = self.objects[index].as_mut() {
            o.height_die.last = position;
        }
        SLEEP_NONE
    }
    /// The greatest getMaxHeightAbovePosition among the STRUCTUREs within the
    /// object's bounding circle radius (FROM_BOUNDINGSPHERE_3D), zero without one.
    fn tallest_structure_within(&self, id: u32, position: [f32; 3], template: usize) -> f32 {
        let (Some(system), Some(partition)) = (self.projectiles.as_ref(), self.partition.as_ref())
        else {
            return 0.0;
        };
        let Some(range) = self.bounding_circle_radius(template) else {
            return 0.0;
        };
        let bounds = &system.bounds;
        let own = &bounds[template];
        let distance = |other: u32| {
            let o = self.object(other)?;
            if other == id || !self.templates[o.template].is_kind_of("STRUCTURE") {
                return None;
            }
            let b = &bounds[o.template];
            let dx = o.position[0] - position[0];
            let dy = o.position[1] - position[1];
            let dz = (o.position[2] + b.center) - (position[2] + own.center);
            let shrunk = (dx * dx + dy * dy + dz * dz).sqrt() - own.sphere - b.sphere;
            Some(if shrunk <= 0.0 { 0.0 } else { shrunk * shrunk })
        };
        partition
            .in_range(position, range, distance)
            .into_iter()
            .filter_map(|(other, _)| self.object(other))
            .map(|o| bounds[o.template].above)
            .fold(0.0, f32::max)
    }
}
