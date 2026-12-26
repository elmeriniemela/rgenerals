//! ChinookCombatDropState and AIRappelState object callbacks.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use super::*;
use std::f32::consts::PI;

impl World {
    pub fn can_rappel(&self, id: u32) -> bool {
        self.object(id)
            .is_some_and(|o| self.templates[o.template].is_kind_of("CAN_RAPPEL"))
    }
    pub(super) fn apply_rappel_effects(&mut self, id: u32, effects: &ai::Effects) {
        if let Some(rappelling) = effects.rappelling
            && let Some(index) = self.index(id)
        {
            self.objects[index].as_mut().unwrap().conditions.rappelling = rappelling;
        }
        if let Some(panicking) = effects.panicking
            && let Some(index) = self.index(id)
        {
            self.objects[index].as_mut().unwrap().conditions.panicking = panicking;
        }
        if let Some((_, physics)) = self.physics.get_mut(&id) {
            if effects.reset_physics {
                physics.reset_dynamic_physics();
            }
            if let Some(rate) = effects.rappel_velocity {
                physics.scrub_velocity_2d(0.0);
                physics.scrub_velocity_z(rate);
            }
        }
        for &ai::chinook::DropRider {
            rider,
            transform,
            speed,
            target,
            position,
        } in &effects.drop_riders
        {
            if !self
                .object(rider)
                .is_some_and(|o| o.contained_by == Some(id))
            {
                continue;
            }
            self.exit_via_door(id, rider);
            self.set_position(rider, transform.translation())
                .expect("rope end position");
            self.set_orientation(rider, transform.z_rotation())
                .expect("rope end orientation");
            if let Some((_, physics)) = self.physics.get_mut(&rider) {
                physics.set_rotation(transform);
            }
            self.command(rider, CommandSource::Ai, |a, w, r, e, _, c| {
                a.rappel(w, rider, r, e, c, target, position, speed)
            });
        }
        for &rider in &effects.stop_rappellers {
            self.command(rider, CommandSource::Ai, |a, w, r, e, _, c| {
                a.idle(w, rider, r, e, c, false, false, CommandSource::Ai)
            });
        }
        if let Some(building) = effects.finish_rappel {
            self.finish_rappel(id, building);
        }
    }
    fn finish_rappel(&mut self, id: u32, building: u32) {
        let Some(rider) = self.object(id) else {
            return;
        };
        let template = rider.template;
        let mut killed = 0;
        for enemy in self.riders(building) {
            let Some(o) = self.object(enemy) else {
                continue;
            };
            // findEnemyInContainer: killer->getRelationship(rider).
            let enemies = self.object(id).is_some_and(|killer| {
                self.object_relationship(killer, o) == crate::players::Relationship::Enemies
            });
            if !enemies {
                continue;
            }
            self.remove_from_contain(building, enemy, false);
            if let Some(index) = self.index(enemy) {
                self.score_the_kill(id, index);
                self.kill_object(enemy);
                killed += 1;
            }
            if killed == 2 {
                break;
            }
        }
        // FXList::doFXObj(CombatDropKillFX, building).
        if killed > 0
            && let Some(fx) = self.templates[template]
                .unit_fx
                .get("CombatDropKillFX")
                .cloned()
        {
            self.death_fx(building, &fx, true);
        }
        if killed == 2 {
            self.kill_object(id);
        } else if self.valid_container_for(building, id, true) {
            self.add_to_contain(building, id);
        } else {
            let Some(b) = self.object(building) else {
                return;
            };
            let (mut start, angle, bt) = (b.position, b.angle, b.template);
            let offset = self
                .bounding_circle_radius(template)
                .unwrap_or(0.0)
                .min(self.bounding_circle_radius(bt).unwrap_or(0.0));
            let scatter = self.random.logic.real(PI, 2.0 * PI);
            start[0] += offset * rgenerals_compat::numeric::cos(scatter);
            start[1] += offset * rgenerals_compat::numeric::sin(scatter);
            start[2] = self.ground_height(start[0], start[1]);
            self.set_position(id, start)
                .expect("rappel overflow position");
            self.set_orientation(id, angle)
                .expect("building orientation");
            let end = self.pathfinder.as_ref().and_then(|finder| {
                self.find_position_around_with_start(
                    start,
                    &crate::supply::FindOptions {
                        min_radius: 0.0,
                        max_radius: 200.0,
                        ignore: 0,
                        source_to_path: 0,
                        max_z_delta: 1.0e10,
                        ally_units_of: 0,
                        clear_cells_only: false,
                    },
                    finder,
                    1.5 * PI,
                )
            });
            if let Some(end) = end {
                self.command(id, CommandSource::Ai, |a, w, r, e, _, c| {
                    a.follow_exit_path(w, id, r, e, c, vec![end], building, true, false)
                });
            }
        }
    }
}
