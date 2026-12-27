//! Object-object collisions: `PartitionContactList::processContactList`,
//! `Object::onCollide`, `PhysicsBehavior::onCollide` (with `checkForOverlapCollision`)
//! and `AIUpdateInterface::processCollision`. See docs/MOVEMENT.md#collisions.
use super::*;
use crate::projectile as proj;
use std::f32::consts::PI;

const CELL: f32 = crate::pathfinding::CELL_SIZE;
/// `HUGE_DAMAGE_AMOUNT`.
const HUGE_DAMAGE: f32 = 999_999.0;

/// GameData values the collision responses read.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct CollideConfig {
    /// `StructureStiffness` (GlobalData default 0.5).
    pub structure_stiffness: f32,
    /// `DefaultStructureRubbleHeight` (GlobalData default 1).
    pub structure_rubble_height: f32,
}
impl Default for CollideConfig {
    fn default() -> Self {
        Self {
            structure_stiffness: 0.5,
            structure_rubble_height: 1.0,
        }
    }
}
/// `CrushSquishTestType`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum CrushTest {
    SquishOnly,
    CrushOnly,
    CrushOrSquish,
}
#[derive(Clone, Copy, PartialEq)]
enum CrushTarget {
    Front,
    Back,
    Total,
}
fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}
fn length(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}
/// `perpsLogicallyEqual`.
fn perps_equal(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.15
}
impl World {
    pub fn set_collide_config(&mut self, config: CollideConfig) -> Result<(), String> {
        if self.tick != 0
            || ![config.structure_stiffness, config.structure_rubble_height]
                .iter()
                .all(|v| v.is_finite() && (0.0..=10_000.0).contains(v))
        {
            return Err("collide config is set once, with finite values".into());
        }
        self.collide_config = config;
        Ok(())
    }
    /// `PartitionContactList::processContactList`.
    pub(super) fn process_contacts(&mut self, contacts: &[[u32; 2]], emit: &mut impl FnMut(Event)) {
        for &[first, second] in contacts {
            let (Some(a), Some(b)) = (self.index(first), self.index(second)) else {
                continue;
            };
            // PartitionData::collidesWith.
            let no_collide = |world: &World, index: usize| {
                let o = world.objects[index].as_ref().unwrap();
                world.templates[o.template].is_kind_of("NO_COLLIDE")
            };
            if no_collide(self, a) || no_collide(self, b) {
                continue;
            }
            let (Some(this), Some(that)) = (self.collider(first), self.collider(second)) else {
                continue;
            };
            match proj::collides(&this, &that) {
                Some(true) => {}
                Some(false) => continue,
                None => {
                    self.boundary(
                        first,
                        "collide: collision test for this geometry pair not ported",
                    );
                    continue;
                }
            }
            if self.no_collisions(first) || self.no_collisions(second) {
                continue;
            }
            self.object_on_collide(first, second, emit);
            if !self.pending_destroy.contains(&first) && !self.pending_destroy.contains(&second) {
                self.object_on_collide(second, first, emit);
            }
            // Mobile survivors recheck their collisions next frame.
            for id in [first, second] {
                let immobile = self
                    .object(id)
                    .is_some_and(|o| self.templates[o.template].is_kind_of("IMMOBILE"));
                if !self.pending_destroy.contains(&id)
                    && !immobile
                    && let Some(p) = &mut self.partition
                    && p.entry(id).is_some()
                {
                    p.make_dirty(id, false).expect("registered object");
                }
            }
        }
    }
    /// OBJECT_STATUS_NO_COLLISIONS: a spent projectile, a rubble structure, or a
    /// parachute (and its rider) that is unopened or empty.
    fn no_collisions(&self, id: u32) -> bool {
        let system = self.projectiles.as_ref().unwrap();
        if system.flights.get(&id).is_some_and(|f| f.no_collisions)
            || system.missiles.get(&id).is_some_and(|m| m.no_collisions)
        {
            return true;
        }
        let Some(o) = self.object(id) else {
            return true;
        };
        if self.templates[o.template].is_kind_of("STRUCTURE")
            && self.damage_state(o) == body::BodyDamage::Rubble
        {
            return true;
        }
        let chute = self
            .parachutes
            .iter()
            .find(|(c, p)| **c == id || p.rider == id);
        match chute {
            Some((_, p)) => !p.opened,
            // A landed parachute is ephemeral.
            None => self.is_parachute(id),
        }
    }
    /// `Object::onCollide`: the collide modules in behavior order, until one sets
    /// OBJECT_STATUS_NO_COLLISIONS.
    fn object_on_collide(&mut self, id: u32, other: u32, emit: &mut impl FnMut(Event)) {
        let Some(o) = self.object(id) else { return };
        let mut crates = Vec::new();
        let modules: Vec<_> = o
            .modules
            .iter()
            .filter_map(|m| match m {
                ModuleData::Physics { .. } => Some(0),
                ModuleData::Delegated {
                    role: Delegate::SquishCollide,
                    ..
                } => Some(1),
                ModuleData::Topple { .. } => Some(2),
                ModuleData::Transport { .. } => Some(3),
                ModuleData::FireWeaponCollide { .. } => Some(4),
                ModuleData::Minefield { .. } => Some(5),
                ModuleData::Railroad { .. } => Some(6),
                ModuleData::Crate { data, .. } => {
                    Some(7 + crates.len()).inspect(|_| crates.push(data.clone()))
                }
                _ => None,
            })
            .collect();
        let projectile = {
            let system = self.projectiles.as_ref().unwrap();
            system.flights.contains_key(&id) || system.missiles.contains_key(&id)
        };
        if projectile {
            // The projectile's PhysicsBehavior -> projectileHandleCollision.
            self.projectile_on_collide(id, other, emit);
            return;
        }
        for module in modules {
            if self.no_collisions(id) || self.object(id).is_none() {
                break;
            }
            match module {
                0 => self.physics_on_collide(id, other, emit),
                1 => self.squish_collide(id, other, emit),
                2 => self.topple_collide(id, other),
                3 => self.contain_on_collide(id, other),
                4 => self.fire_weapon_collide(id, other),
                5 => self.mine_collide(id, other),
                6 => self.railroad_on_collide(id, other),
                n => self.crate_on_collide(id, other, &crates[n - 7]),
            }
        }
    }
    fn projectile_on_collide(&mut self, id: u32, other: u32, emit: &mut impl FnMut(Event)) {
        if let Some(m) = self.missile(id) {
            if !m.no_collisions {
                self.missile_collide(id, Some(other), emit);
            }
            return;
        }
        let shell = &self.projectiles.as_ref().unwrap().flights[&id];
        if !shell.no_collisions {
            self.projectile_collide(id, Some(other), emit);
        }
    }
    /// `FireWeaponCollide::onCollide` and `shouldFireWeapon`: fire the weapon at what
    /// touches us while every required and no forbidden status holds, once ever for
    /// FireOnce.
    fn fire_weapon_collide(&mut self, id: u32, other: u32) {
        let Some(index) = self.index(id) else { return };
        let status = self.status_names(id);
        let o = self.objects[index].as_mut().unwrap();
        let Some(weapon) = o.modules.iter_mut().find_map(|m| match m {
            ModuleData::FireWeaponCollide {
                weapon,
                required,
                forbidden,
                fire_once,
                ever_fired,
                ..
            } => {
                let ok = required.iter().all(|r| status.contains(&r.as_str()))
                    && !forbidden.iter().any(|f| status.contains(&f.as_str()))
                    && !(*ever_fired && *fire_once);
                ok.then(|| {
                    *ever_fired = true;
                    weapon.clone()
                })
            }
            _ => None,
        }) else {
            return;
        };
        self.fire_temp_weapon_at(&weapon, id, other);
    }
    /// The unit direction of an object's heading.
    pub(super) fn heading(&self, id: u32) -> [f32; 2] {
        let angle = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle);
        [
            rgenerals_compat::numeric::cos(angle),
            rgenerals_compat::numeric::sin(angle),
        ]
    }
    fn heading_angle(&self, id: u32) -> f32 {
        self.partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.angle)
    }
    pub(super) fn kind(&self, id: u32, kind: &str) -> bool {
        self.object(id)
            .is_some_and(|o| self.templates[o.template].is_kind_of(kind))
    }
    fn motion_of(&self, id: u32) -> Option<&Motion> {
        self.object(id)?.ai.as_ref()?.motion()
    }
    fn motion_of_mut(&mut self, id: u32) -> Option<&mut Motion> {
        let index = self.index(id)?;
        self.objects[index].as_mut()?.ai.as_mut()?.motion_mut()
    }
    /// `Object::canCrushOrSquish`.
    pub(super) fn can_crush_or_squish(&self, id: u32, other: u32, test: CrushTest) -> bool {
        let (Some(o), Some(t)) = (self.object(id), self.object(other)) else {
            return false;
        };
        let crusher = self.templates[o.template].crusher_level;
        if self.allied(o, t) || crusher == 0 {
            return false;
        }
        if test != CrushTest::CrushOnly
            && t.modules.iter().any(|m| {
                matches!(
                    m,
                    ModuleData::Delegated {
                        role: Delegate::SquishCollide,
                        ..
                    }
                )
            })
        {
            return true;
        }
        test != CrushTest::SquishOnly && crusher > self.templates[t.template].crushable_level
    }
    /// `PhysicsBehavior::onCollide` with another object.
    fn physics_on_collide(&mut self, id: u32, other: u32, emit: &mut impl FnMut(Event)) {
        let (Some(o), Some(t)) = (self.object(id), self.object(other)) else {
            return;
        };
        if t.contained_by == Some(id) || o.contained_by == Some(other) {
            return;
        }
        let parachuting = self.parachuting(id);
        if parachuting && self.parachuting(other) {
            return;
        }
        let ignored = |world: &World, a: u32, b: u32| {
            world
                .motion_of(a)
                .is_some_and(|m| m.mover.ignored_obstacle == b)
        };
        if ignored(self, id, other) {
            // Infantry touching the unmanned vehicle it ignores becomes its pilot.
            if self.templates[o.template].is_kind_of("INFANTRY") && t.unmanned {
                self.crew_unmanned(id, other);
            }
            return;
        }
        if ignored(self, other, id) {
            return;
        }
        // isIgnoringCollisionsWith, both ways: OCL IgnorePrimaryObstacle creations
        // (missile launchers are handled by the projectile).
        if o.ignore_collisions_with == Some(other)
            || (self.physics.contains_key(&other) && t.ignore_collisions_with == Some(id))
        {
            return;
        }
        let other_immobile = self.templates[t.template].is_kind_of("IMMOBILE");
        if !self.physics.contains_key(&other) && !other_immobile {
            return;
        }
        if self.check_for_overlap_collision(id, other, emit) {
            return;
        }
        let o = self.object(id).unwrap();
        if o.ai.is_some()
            && !((Self::effectively_dead(o) || parachuting) && other_immobile)
            && !self.process_collision(id, other)
        {
            return;
        }
        let (Some(o), Some(t)) = (self.object(id), self.object(other)) else {
            return;
        };
        let center = |o: &Object| {
            let mut p = o.position;
            p[2] += self.attack_geometry.get(o.template).map_or(0.0, |g| g.1);
            p
        };
        let (us, them) = (center(o), center(t));
        let mut delta = [them[0] - us[0], them[1] - us[1], them[2] - us[2]];
        let above = self.height_above_terrain(o) > 0.0;
        let radius = |o: &Object| {
            let g = self.retained.geometries[o.template];
            let half = self.attack_geometry.get(o.template).map_or(0.0, |g| g.1);
            match (above, g.shape) {
                (_, crate::partition::Shape::Sphere) => g.major,
                (false, _) => ability::bounding_circle(g),
                (true, crate::partition::Shape::Cylinder) => half.max(g.major),
                (true, crate::partition::Shape::Box) => {
                    (g.major * g.major + g.minor * g.minor + half * half).sqrt()
                }
            }
        };
        let (us_radius, them_radius) = (radius(o), radius(t));
        let dist_sqr = if above {
            delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]
        } else {
            delta[2] = 0.0;
            delta[0] * delta[0] + delta[1] * delta[1]
        };
        let reach = us_radius + them_radius;
        if dist_sqr > reach * reach {
            return;
        }
        if let Some(i) = self.index(id) {
            self.objects[i].as_mut().unwrap().last_collidee = Some(other);
        }
        let (o, t) = (self.object(id).unwrap(), self.object(other).unwrap());
        let mut dist = dist_sqr.sqrt();
        let overlap = reach - dist;
        if dist < 1.0 {
            dist = 1.0;
        }
        let Some((_, physics)) = self.physics.get(&id) else {
            return;
        };
        if physics.definition().no_collide_force {
            return;
        }
        let factor = if other_immobile && !self.pending_destroy.contains(&id) {
            if parachuting {
                // Bounce the outermost container (the parachute) off the structure.
                let mut top = id;
                while let Some(c) = self.object(top).and_then(|o| o.contained_by) {
                    top = c;
                }
                let mut p = self.object(top).unwrap().position;
                let out = us_radius * 0.1;
                p[0] -= out * delta[0] / dist;
                p[1] -= out * delta[1] / dist;
                let _ = self.set_position(top, p);
                if let Some((_, physics)) = self.physics.get_mut(&top) {
                    physics.scrub_velocity_2d(0.0);
                }
                return;
            }
            let stiffness = self.collide_config.structure_stiffness.clamp(0.01, 0.99);
            let mag = physics.velocity_magnitude().max(1.0 / (30.0 * 5.0));
            let factor = -mag * physics.mass() * stiffness;
            // Original quirk: the absolute height, not the height above the ground.
            if delta[2] < 0.0 && o.position[2] >= self.collide_config.structure_rubble_height {
                let vehicle = self.templates[o.template].is_kind_of("VEHICLE");
                let position = o.position;
                if self.templates[t.template].is_kind_of("STRUCTURE") {
                    if vehicle {
                        self.fire_temp_weapon("VehicleCrashesIntoBuildingWeapon", id, position);
                    }
                    self.queue_destroy(id);
                    return;
                }
                if vehicle {
                    self.fire_temp_weapon("VehicleCrashesIntoNonBuildingWeapon", id, position);
                }
            }
            self.physics.get_mut(&id).unwrap().1.stop();
            factor
        } else {
            -overlap.min(5.0)
        };
        let force = [
            factor * delta[0] / dist,
            factor * delta[1] / dist,
            factor * delta[2] / dist,
        ];
        self.physics_force(id, force);
    }
    /// `PhysicsBehavior::checkForOverlapCollision`: true skips the push apart.
    fn check_for_overlap_collision(
        &mut self,
        id: u32,
        other: u32,
        emit: &mut impl FnMut(Event),
    ) -> bool {
        let Some((_, physics)) = self.physics.get(&id) else {
            return false;
        };
        if physics.snapshot().velocity.iter().all(|c| c.abs() < 0.01) {
            return false;
        }
        let crushing = self.can_crush_or_squish(id, other, CrushTest::CrushOnly);
        let crushed = self.can_crush_or_squish(other, id, CrushTest::CrushOnly);
        if crushing && crushed {
            return false;
        }
        if crushed {
            return true;
        }
        if !crushing {
            return false;
        }
        if let Some((_, physics)) = self.physics.get_mut(&id) {
            physics.add_overlap(other);
        }
        // The first overlap's zero-amount DAMAGE_CRUSH only triggers DamageFX. The
        // crushee's front/back crushed flags come from CrushDie, which kills it first.
        let (o, t) = (self.object(id).unwrap(), self.object(other).unwrap());
        let (me, them) = (o.position, t.position);
        let dir = self.heading(id);
        let their_dir = self.heading(other);
        let offset = self.retained.geometries[t.template].major / 2.0;
        let point = |sign: f32| {
            [
                them[0] + sign * their_dir[0] * offset,
                them[1] + sign * their_dir[1] * offset,
            ]
        };
        // The vector from the crusher to a crush point and its distance from the
        // crusher's direction ray.
        let perp = |p: [f32; 2]| {
            let v = [p[0] - me[0], p[1] - me[1]];
            let ray = dot(v, dir);
            (v, length([ray * dir[0] - v[0], ray * dir[1] - v[1]]))
        };
        let (front, front_perp) = perp(point(1.0));
        let (back, back_perp) = perp(point(-1.0));
        let (center, center_perp) = perp(point(0.0));
        let (front_len, back_len, center_len) = (length(front), length(back), length(center));
        let target = if front_perp <= center_perp && front_perp <= back_perp {
            if perps_equal(front_perp, center_perp) {
                if front_len < center_len {
                    CrushTarget::Front
                } else {
                    CrushTarget::Total
                }
            } else if perps_equal(front_perp, back_perp) {
                if front_len < back_len {
                    CrushTarget::Front
                } else {
                    CrushTarget::Back
                }
            } else {
                CrushTarget::Front
            }
        } else if back_perp <= center_perp && back_perp <= front_perp {
            if perps_equal(back_perp, center_perp) {
                if back_len < center_len {
                    CrushTarget::Back
                } else {
                    CrushTarget::Total
                }
            } else if perps_equal(back_perp, front_perp) {
                if back_len < front_len {
                    CrushTarget::Back
                } else {
                    CrushTarget::Front
                }
            } else {
                CrushTarget::Back
            }
        } else if perps_equal(center_perp, front_perp) {
            if center_len < front_len {
                CrushTarget::Total
            } else {
                CrushTarget::Front
            }
        } else if perps_equal(center_perp, back_perp) {
            if center_len < back_len {
                CrushTarget::Total
            } else {
                CrushTarget::Back
            }
        } else {
            CrushTarget::Total
        };
        let v = match target {
            CrushTarget::Front => front,
            CrushTarget::Back => back,
            CrushTarget::Total => center,
        };
        // Crush once the crusher has passed the crush point, close enough.
        if dot(dir, v) < 0.0
            && v[0] * v[0] + v[1] * v[1] < 2.25 * offset * offset
            && let Some(j) = self.index(other)
            && let Some(hit) = self.hit(j, HUGE_DAMAGE, crate::damage_types::DamageType::Crush)
        {
            self.finish_hit(id, j, hit, "CRUSHED", emit);
        }
        true
    }
    /// `AIUpdateInterface::isDoingGroundMovement`.
    fn ground_movement(&self, id: u32) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let Some(m) = self.motion_of(id) else {
            return false;
        };
        if m.mover.airborne || !self.locomotors.contains_key(&id) || o.held {
            return false;
        }
        let above = self.height_above_terrain(o) > 0.0;
        !(above
            && self
                .physics
                .get(&id)
                .is_some_and(|(_, p)| p.snapshot().allow_to_fall))
    }
    /// `AIUpdateInterface::hasHigherPathPriority`.
    fn has_higher_path_priority(&self, id: u32, other: u32) -> bool {
        let (dozer, other_dozer) = (self.kind(id, "DOZER"), self.kind(other, "DOZER"));
        if dozer != other_dozer {
            return dozer;
        }
        if self.kind(id, "VEHICLE") && self.kind(other, "INFANTRY") {
            return true;
        }
        if self.kind(id, "INFANTRY") && self.kind(other, "VEHICLE") {
            return false;
        }
        let (ours, theirs) = (self.heading(id), self.heading(other));
        if dot(ours, theirs) <= 0.0 {
            return id < other;
        }
        let combined = [ours[0] + theirs[0], ours[1] + theirs[1]];
        let (p, q) = (
            self.object(id).unwrap().position,
            self.object(other).unwrap().position,
        );
        let d = dot(combined, [q[0] - p[0], q[1] - p[1]]);
        if d > 0.0 {
            return false; // other is ahead of us along our directional vector.
        }
        if d < 0.0 {
            return true;
        }
        id < other
    }
    /// `AIUpdateInterface::calculateMaxBlockedSpeed`.
    fn calculate_max_blocked_speed(&self, id: u32, other: u32) -> f32 {
        let current = self.motion_of(id).unwrap().cur_max_blocked_speed();
        let (ours, theirs) = (self.heading(id), self.heading(other));
        let (p, q) = (
            self.object(id).unwrap().position,
            self.object(other).unwrap().position,
        );
        let mut to_other = [q[0] - p[0], q[1] - p[1]];
        let len = length(to_other);
        if len > 0.0 {
            to_other = [to_other[0] / len, to_other[1] / len];
        }
        let speed_factor = dot(to_other, theirs);
        if speed_factor < 0.0 {
            return 0.0; // They are running into us.
        }
        let Some((_, physics)) = self.physics.get(&other) else {
            return current;
        };
        let v = physics.snapshot().velocity;
        let away = length([v[0], v[1]]) * speed_factor;
        let d = dot(to_other, ours);
        if d <= 0.0 {
            return current;
        }
        let mut max_speed = away / d;
        // Don't let formations crowd each other.
        let formation = self.object(other).unwrap().formation_id;
        if formation != 0 && self.object(id).unwrap().formation_id == formation {
            max_speed *= 0.55;
        }
        max_speed.min(current)
    }
    /// `AIUpdateInterface::blockedBy`: whether `other` blocks this mover.
    fn blocked_by(&self, id: u32, other: u32) -> bool {
        let (Some(o), Some(t)) = (self.object(id), self.object(other)) else {
            return false;
        };
        let (pos, other_pos) = (o.position, t.position);
        let goal = o.ai.as_ref().unwrap().goal_position();
        let cell = self
            .pathfinder
            .as_ref()
            .map_or([-1, -1], |f| f.unit_cells(id).goal);
        if cell[0] > 0
            && cell[1] > 0
            && (goal[0] - pos[0]).abs() < CELL
            && (goal[1] - pos[1]).abs() < CELL
        {
            return false; // If we're approaching our goal, ignore obstacles.
        }
        if self.can_crush_or_squish(id, other, CrushTest::CrushOrSquish) {
            return false; // just run over them.
        }
        let Some(other_ai) = t.ai.as_ref() else {
            return false;
        };
        if !self.ground_movement(other) {
            return false; // Can't be blocked if the other is airborne.
        }
        if self
            .locomotors
            .get(&id)
            .is_some_and(|l| l.moving_backwards())
        {
            return false;
        }
        // INFANTRY_MOVES_THROUGH_INFANTRY is defined: infantry never impede infantry.
        if self.kind(id, "INFANTRY") && self.kind(other, "INFANTRY") {
            return false;
        }
        let other_moving = self
            .motion_of(other)
            .is_some_and(|m| m.goal_type() != motion::GoalType::None);
        let (mut dx, mut dy) = (pos[0] - other_pos[0], pos[1] - other_pos[1]);
        let cur = dx * dx + dy * dy;
        let (ours, theirs) = (self.heading(id), self.heading(other));
        let d = dot(ours, theirs);
        if cur < CELL * CELL * 0.0001 {
            return self.has_higher_path_priority(id, other);
        }
        if self.motion_of(id).unwrap().blocked_frames() > 30 && d <= 0.0 {
            return false;
        }
        let collision_angle = relative_angle(-dx, -dy, self.heading_angle(id));
        let other_angle = relative_angle(dx, dy, self.heading_angle(other));
        let mut limit = PI / 4.0;
        if collision_angle.abs() > PI / 2.0 {
            return false; // we're moving away.
        }
        if !other_moving {
            limit *= 0.75;
        }
        if collision_angle.abs() > limit {
            if d <= 0.0 {
                return false;
            }
            if !(other_moving && other_angle.abs() > limit) {
                return false; // Off angle, and they're not moving into us.
            }
            dx += ours[0] - theirs[0];
            dy += ours[1] - theirs[1];
            if cur <= dx * dx + dy * dy || self.has_higher_path_priority(id, other) {
                return false; // moving away, so no need for corrective action.
            }
        }
        !other_ai.is_dead()
    }
    /// `AIUpdateInterface::needToRotate`: off the path's direction by over 6 degrees.
    fn need_to_rotate(&mut self, id: u32) -> bool {
        let m = self.motion_of(id).unwrap();
        if m.waiting_for_path() {
            return true; // new path will probably require rotation.
        }
        let (path, mover) = (m.path().cloned(), m.mover);
        if self
            .locomotors
            .get(&id)
            .is_some_and(|l| l.definition().wander_width > 0.0)
        {
            return false; // wanderers don't need to rotate.
        }
        let Some(mut path) = path else {
            return false;
        };
        let Some(mut finder) = self.pathfinder.take() else {
            return false;
        };
        let pos = self.object(id).unwrap().position;
        let info = finder.compute_point_on_path(&mut path, &mover, &UnitsView(self), pos);
        self.pathfinder = Some(finder);
        let delta = relative_angle(
            info.pos_on_path[0] - pos[0],
            info.pos_on_path[1] - pos[1],
            self.heading_angle(id),
        );
        delta.abs() > PI / 30.0
    }
    /// `AIUpdateInterface::processCollision`: marks this mover blocked (or stuck), asks
    /// a blocker to move away, and returns whether the physics push applies.
    fn process_collision(&mut self, id: u32, other: u32) -> bool {
        let Some(m) = self.motion_of(id) else {
            return false;
        };
        if m.ignoring_collisions(self.tick) || m.mover.can_path_through_units {
            return false;
        }
        let Some(other_ai) = self.object(other).and_then(|o| o.ai.as_ref()) else {
            return false;
        };
        let other_moving = other_ai.is_moving();
        let other_waiting = other_ai.motion().is_some_and(Motion::waiting_for_path);
        let other_moving_away = other_ai.is_moving_away_from(id);
        let (other_idle, other_busy) = (other_ai.is_idle(), other_ai.is_busy());
        let ai = self.object(id).unwrap().ai.as_ref().unwrap();
        let (moving, dead, idle, busy) = (ai.is_moving(), ai.is_dead(), ai.is_idle(), ai.is_busy());
        let panicking = ai.state() == Some(ai::AI_PANIC);
        if !self.ground_movement(id) || !self.ground_movement(other) {
            return false;
        }
        let using_ability =
            |world: &World, id: u32| world.object(id).is_some_and(World::using_ability_status);
        if moving {
            if !self.blocked_by(id, other) {
                return false;
            }
            // Panicking infantry just bounce off other humans.
            let infantry = self
                .object(id)
                .is_some_and(|o| self.templates[o.template].is_kind_of("INFANTRY"));
            if panicking && infantry {
                return true;
            }
            let speed = self.calculate_max_blocked_speed(id, other);
            if other_moving && other_waiting {
                self.motion_of_mut(id).unwrap().set_blocked(f32::MAX);
                return false; // let them get their path;
            }
            self.motion_of_mut(id).unwrap().set_blocked(speed);
            if !other_moving_away && self.kind(other, "INFANTRY") && !self.kind(id, "INFANTRY") {
                // Patch 1.01: busy units are not told to move out of the way.
                if !using_ability(self, other) && !other_busy {
                    self.move_away_from_unit(other, id, 0);
                }
                return false;
            }
            if self.motion_of(id).unwrap().blocked_frames() == 0 {
                self.motion_of_mut(id).unwrap().set_blocked_frames(1);
            }
            if self.need_to_rotate(id) {
                self.motion_of_mut(id).unwrap().set_blocked_frames(1);
            } else if !other_moving {
                self.motion_of_mut(id).unwrap().set_blocked_and_stuck();
            } else if self.motion_of(other).is_some()
                && self.blocked_by(other, id)
                && !self.need_to_rotate(other)
                && !self.has_higher_path_priority(id, other)
            {
                self.move_away_from_unit(id, other, 0);
            }
            return false;
        }
        if dead
            && self.kind(id, "INFANTRY")
            && self.can_crush_or_squish(other, id, CrushTest::SquishOnly)
        {
            return true;
        }
        let (p, q) = (
            self.object(id).unwrap().position,
            self.object(other).unwrap().position,
        );
        let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
        if other_moving || dx * dx + dy * dy >= CELL * CELL * 0.25 {
            return false;
        }
        // Two idle units on top of each other: each steps to a free spot nearby.
        if busy || using_ability(self, id) {
            return false;
        }
        if idle {
            self.move_to_free_spot(id);
        }
        if other_idle {
            self.move_to_free_spot(other);
        }
        false
    }
    /// `setIgnoreCollisionTime(frames)` on an object's AI.
    pub(super) fn set_ignore_collision_time(&mut self, id: u32, frames: u32) {
        let now = self.tick;
        if let Some(m) = self.motion_of_mut(id) {
            m.set_ignore_collision_time(now, frames);
        }
    }
    /// adjustToPossibleDestination at the unit's position, then aiMoveToPosition.
    fn move_to_free_spot(&mut self, id: u32) {
        let (Some(index), Some(mut finder)) = (self.index(id), self.pathfinder.take()) else {
            return;
        };
        let position = self.objects[index].as_ref().unwrap().position;
        let mut safe = position;
        if let Some(m) = self.mover(index) {
            finder.adjust_to_possible_destination(&m, &UnitsView(self), position, &mut safe);
        }
        self.pathfinder = Some(finder);
        self.command(id, CommandSource::Ai, |a, v, r, e, _, ctx| {
            a.move_to_position(v, id, r, e, ctx, safe, true, false, CommandSource::Ai)
        });
    }
}
