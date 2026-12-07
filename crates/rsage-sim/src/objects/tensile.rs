//! TensileFormationUpdate: the avalanche's snow chunks, which sit as pathfinding walls
//! until one is damaged, then slide down the terrain together, held to their nearest
//! neighbours, from TensileFormationUpdate.cpp.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//!
//! See docs/OBJECTS.md.
use super::*;

/// TensileFormationUpdate's per-object state.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub enabled: bool,
    pub links_inited: bool,
    pub inertia: [f32; 3],
    pub life: u32,
    pub lowest_slide_elevation: f32,
    /// `m_links`: up to four members and their offsets from this one.
    pub links: [(u32, [f32; 3]); 4],
    /// POST_COLLAPSE, MOVING and FREEFALL as last set.
    pub flags: [bool; 3],
}

impl Default for State {
    fn default() -> Self {
        Self {
            enabled: false,
            links_inited: false,
            inertia: [0.0; 3],
            life: 0,
            lowest_slide_elevation: 255.0,
            links: [(0, [0.0; 3]); 4],
            flags: [false; 3],
        }
    }
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

impl World {
    fn tensile_member(o: &Object) -> bool {
        o.modules
            .iter()
            .any(|m| matches!(m, ModuleData::TensileFormation { .. }))
    }
    /// Formation members within `range` of the object (FROM_BOUNDINGSPHERE_3D), the
    /// object excluded, in the partition's iteration order.
    fn tensile_members_near(&self, index: usize, range: f32) -> Vec<u32> {
        let (Some(system), Some(partition)) = (self.projectiles.as_ref(), self.partition.as_ref())
        else {
            return vec![];
        };
        let o = self.objects[index].as_ref().unwrap();
        let (id, position) = (o.actor.id, o.position);
        let bounds = &system.bounds;
        let own = &bounds[o.template];
        let mut found = partition.in_range(position, range, |other| {
            let t = self.object(other)?;
            if other == id || !Self::tensile_member(t) {
                return None;
            }
            let b = &bounds[t.template];
            let dx = t.position[0] - position[0];
            let dy = t.position[1] - position[1];
            let dz = (t.position[2] + b.center) - (position[2] + own.center);
            let shrunk = (dx * dx + dy * dy + dz * dz).sqrt() - own.sphere - b.sphere;
            Some(if shrunk <= 0.0 { 0.0 } else { shrunk * shrunk })
        });
        found.reverse();
        found.into_iter().map(|(other, _)| other).collect()
    }
    /// `createAWallFromMyFootprint` / `removeWallFromMyFootprint`.
    fn tensile_wall(&mut self, index: usize, insert: bool) {
        if let Some(fp) = self.footprint(index)
            && let Some(finder) = self.pathfinder.as_mut()
        {
            finder.wall_from_footprint(&fp, insert, self.tick);
        }
    }
    /// `ActiveBody::setDamageState` without the transition FX: health one below the
    /// state's threshold (internalChangeHealth).
    pub(super) fn set_damage_state(&mut self, index: usize, state: body::BodyDamage) {
        let ratio = match state {
            body::BodyDamage::Pristine => 1.0,
            body::BodyDamage::Damaged => self.body_rules.damaged,
            body::BodyDamage::ReallyDamaged => self.body_rules.really_damaged,
            body::BodyDamage::Rubble => 0.0,
        };
        let o = self.objects[index].as_mut().unwrap();
        if o.has_body {
            o.actor.health = (o.max_health * ratio - 1.0).max(0.0);
        }
    }
    /// initLinks: every closer member found while walking the members within 1000
    /// pushes the link list, keeping the last four; then a random orientation.
    fn tensile_init_links(&mut self, index: usize) {
        let position = self.objects[index].as_ref().unwrap().position;
        let o = self.objects[index].as_ref().unwrap();
        let mut state = o.tensile.clone();
        state.links_inited = true;
        // The INI's Enabled.
        state.enabled = o
            .modules
            .iter()
            .any(|m| matches!(m, ModuleData::TensileFormation { enabled: true, .. }));
        let mut closest = 99999.9f32;
        for other in self.tensile_members_near(index, 1000.0) {
            let theirs = self.object(other).unwrap().position;
            let delta: [f32; 3] = std::array::from_fn(|i| theirs[i] - position[i]);
            let distance = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            if closest > distance {
                closest = distance;
                state.links.rotate_right(1);
                state.links[0] = (other, delta);
            }
        }
        let id = self.objects[index].as_ref().unwrap().actor.id;
        self.objects[index].as_mut().unwrap().tensile = state;
        let angle = self
            .random
            .logic
            .real(-std::f32::consts::PI, std::f32::consts::PI);
        self.set_orientation(id, angle).ok();
    }
    /// The constructor's createAWallFromMyFootprint, at the first update.
    /// TensileFormationUpdate::update.
    pub(super) fn update_tensile(&mut self, index: usize) -> u32 {
        let o = self.objects[index].as_ref().unwrap();
        let id = o.actor.id;
        if !o.tensile.links_inited {
            self.tensile_wall(index, true);
            self.tensile_init_links(index);
        }
        let o = self.objects[index].as_ref().unwrap();
        if !o.tensile.enabled {
            // Idle until a member is hurt; the hurt one sets the whole slide going.
            if self.damage_state(o) < body::BodyDamage::Damaged {
                return 30;
            }
            self.objects[index].as_mut().unwrap().tensile.enabled = true;
            self.tensile_wall(index, false);
            self.sound(
                id,
                SoundSource::module("TensileFormationUpdate", "CrackSound"),
                None,
                None,
            );
        }
        let life = {
            let t = &mut self.objects[index].as_mut().unwrap().tensile;
            t.life += 1;
            t.life
        };
        if life > 300 {
            self.objects[index].as_mut().unwrap().tensile.flags = [false; 3];
            self.set_damage_state(index, body::BodyDamage::Rubble);
            self.tensile_wall(index, true);
            return SLEEP_FOREVER;
        }
        if life % 30 == 29 {
            self.propagate_dislodgement(index);
        }
        // Slide down the slope under it.
        let pos = self.objects[index].as_ref().unwrap().position;
        let normal = self
            .terrain
            .as_ref()
            .and_then(|t| t.sample(pos[0], pos[1]).ok())
            .map_or([0.0, 0.0, 1.0], |s| s.normal);
        let steepness = 1.0 - normal[2];
        let scale = 0.3 + steepness;
        let t = &mut self.objects[index].as_mut().unwrap().tensile;
        t.inertia = add(t.inertia, [normal[0] * scale, normal[1] * scale, 0.0]);
        t.inertia = t.inertia.map(|v| v * 0.95);
        let inertia = t.inertia;
        let mut new = [pos[0] + inertia[0], pos[1] + inertia[1], 0.0];
        new[2] = self.ground_height(new[0], new[1]);
        // The closest object (itself, usually) topples if it is a shrub.
        let radius = self
            .partition
            .as_ref()
            .and_then(|p| p.entry(id))
            .map_or(0.0, |e| e.geometry.major);
        let tree = self.partition.as_ref().and_then(|p| {
            p.closest(
                0,
                new,
                radius,
                |other| {
                    let t = self.object(other)?.position;
                    let (dx, dy) = (t[0] - new[0], t[1] - new[1]);
                    Some(dx * dx + dy * dy)
                },
                |_| true,
            )
        });
        if let Some(tree) = tree
            && let Some(ti) = self.index(tree)
            && self.templates[self.objects[ti].as_ref().unwrap().template].is_kind_of("SHRUBBERY")
        {
            let speed =
                (inertia[0] * inertia[0] + inertia[1] * inertia[1] + inertia[2] * inertia[2])
                    .sqrt();
            self.topple(
                ti,
                [inertia[0], inertia[1]],
                speed,
                super::topple::NO_BOUNCE,
            );
        }
        // Pull toward each linked member's offset.
        let t = self.objects[index].as_ref().unwrap().tensile.clone();
        for (other, tensor) in t.links {
            let Some(theirs) = self.object(other).map(|o| o.position) else {
                continue;
            };
            let desired: [f32; 3] = std::array::from_fn(|i| theirs[i] - tensor[i]);
            new[0] = new[0] * 0.93 + desired[0] * 0.07;
            new[1] = new[1] * 0.93 + desired[1] * 0.07;
            new[2] = t
                .lowest_slide_elevation
                .min(self.ground_height(new[0], new[1]));
        }
        let t = &mut self.objects[index].as_mut().unwrap().tensile;
        t.flags = [
            true,
            life < 200,
            (pos[2] - new[2]).abs() > 0.2 && life < 100,
        ];
        t.lowest_slide_elevation = new[2];
        self.set_position(id, new)
            .expect("bounded avalanche position");
        SLEEP_NONE
    }
    /// propagateDislodgement: every member within 100, then every linked one, is set
    /// DAMAGED.
    fn propagate_dislodgement(&mut self, index: usize) {
        let near = self.tensile_members_near(index, 100.0);
        let links = self.objects[index].as_ref().unwrap().tensile.links;
        for other in near.into_iter().chain(links.iter().map(|l| l.0)) {
            if let Some(oi) = self.index(other) {
                self.set_damage_state(oi, body::BodyDamage::Damaged);
            }
        }
    }
    /// The model conditions the slide sets.
    pub(super) fn tensile_flags(o: &Object) -> Vec<&'static str> {
        ["POST_COLLAPSE", "MOVING", "FREEFALL"]
            .into_iter()
            .zip(o.tensile.flags)
            .filter_map(|(f, on)| on.then_some(f))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two chunks on a slope rising along +x (height samples 8 per cell).
    fn world() -> World {
        let module = |data, interfaces| ModuleSpec {
            data,
            interfaces,
            phase: Phase::Normal,
            construct: vec![],
            created: vec![],
            helper: false,
        };
        let templates = vec![ThingTemplate {
            name: "Chunk".into(),
            modules: vec![
                module(
                    ModuleData::ActiveBody {
                        tag: "body".into(),
                        max_health: 100.0,
                        initial_health: 100.0,
                        hive: vec![],
                        swallow: vec![],
                        subdual: None,
                        life: Default::default(),
                    },
                    MODULEINTERFACE_BODY,
                ),
                module(
                    ModuleData::TensileFormation {
                        tag: "slide".into(),
                        enabled: false,
                    },
                    MODULEINTERFACE_UPDATE,
                ),
            ],
            ..Default::default()
        }];
        let setup = |id, x: f32| Setup {
            id: Some(id),
            player: 1,
            unit: "Chunk".into(),
            position: [x, 80.0, 0.0],
            angle: 0.0,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let s = Scenario {
            schema_version: 2,
            rules: crate::RULES.into(),
            content_fingerprint: "synthetic".into(),
            seed: 1,
            tick_limit: 10,
            objects: vec![setup(1, 100.0), setup(2, 120.0)],
            ..Default::default()
        };
        let mut w = World::new(&s, templates.into(), "synthetic").unwrap();
        let samples = (0..256).map(|i| (i % 16 * 8) as u8).collect();
        let terrain = Arc::new(
            crate::terrain::Terrain::new(16, 16, 0, samples, vec![0; 32], vec![[15, 15]], 0)
                .unwrap(),
        );
        w.terrain = Some(terrain.clone());
        let water = crate::pathfinding::Water::new(vec![]).unwrap();
        let grid = crate::pathfinding::GroundGrid::new(terrain, water).unwrap();
        w.pathfinder = Some(crate::route::Pathfinder::new(&grid).unwrap());
        let geometry = crate::partition::Geometry {
            shape: crate::partition::Shape::Sphere,
            small: true,
            major: 5.0,
            minor: 5.0,
        };
        w.enable_partition(40.0, &[geometry]).unwrap();
        w.projectiles = Some(super::super::projectile::System {
            specs: vec![Default::default()],
            bounds: vec![crate::projectile::bounds(geometry.shape, 5.0, 5.0, 0.0)],
            flights: Default::default(),
            missiles: Default::default(),
            detonations: vec![],
        });
        for id in [1, 2] {
            let p = w.object(id).unwrap().position;
            let z = w.ground_height(p[0], p[1]);
            w.set_position(id, [p[0], p[1], z]).unwrap();
        }
        w
    }

    /// Source-derived TensileFormationUpdate: an undamaged formation links each chunk
    /// to its neighbour and sleeps 30 frames in place. A damaged chunk slides down
    /// the slope with friction 0.95, pulled toward its link's offset, and each
    /// 30th frame of its slide sets every member within 100 DAMAGED, which starts
    /// it too. After 300 frames of sliding it turns to rubble and stops.
    #[test]
    fn damaged_chunk_slides_downhill_and_dislodges_its_formation() {
        let mut w = world();
        let (a, b) = (w.index(1).unwrap(), w.index(2).unwrap());
        assert_eq!(w.update_tensile(a), 30);
        assert_eq!(w.update_tensile(b), 30);
        let t = &w.object(1).unwrap().tensile;
        assert_eq!(t.links[0], (2, [20.0, 0.0, 10.0]));
        assert!(!t.enabled);
        let start = w.object(1).unwrap().position;

        w.objects[a].as_mut().unwrap().actor.health = 49.0;
        assert_eq!(w.update_tensile(a), SLEEP_NONE);
        let p = w.object(1).unwrap().position;
        assert!(p[0] < start[0], "slides toward lower ground: {p:?}");
        assert_eq!(p[1], start[1]);
        assert_eq!(w.object(1).unwrap().tensile.flags, [true, true, false]);
        for _ in 1..28 {
            w.update_tensile(a);
        }
        assert_eq!(w.object(2).unwrap().actor.health, 100.0);
        w.update_tensile(a);
        assert_eq!(w.object(2).unwrap().actor.health, 49.0);
        assert_eq!(w.update_tensile(b), SLEEP_NONE);
        assert!(w.object(2).unwrap().tensile.enabled);

        for _ in 29..300 {
            w.update_tensile(a);
        }
        assert_eq!(w.update_tensile(a), SLEEP_FOREVER);
        assert_eq!(w.object(1).unwrap().actor.health, 0.0);
        assert_eq!(w.object(1).unwrap().tensile.flags, [false; 3]);
    }
}
