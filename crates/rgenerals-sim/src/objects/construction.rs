use super::*;
use crate::construction::{self as build, Stage};
use crate::partition::{Geometry, Shape};
use crate::players::Relationship;
use crate::shroud::Status;
use rgenerals_compat::numeric::{real_to_int_ceil, real_to_int_floor};
impl World {
    /// Whether what `newObject` creates from `template` has an ActiveBody: one of
    /// its existing BuildVariations when it has any (a mod's bodiless
    /// Tank_ChinaSpeakerTower builds ChinaSpeakerTower), else the template itself.
    fn built_with_body(&self, template: usize) -> bool {
        let body = |t: usize| {
            self.templates[t]
                .modules
                .iter()
                .any(|m| matches!(m.data, ModuleData::ActiveBody { .. }))
        };
        let found: Vec<usize> = self.templates[template]
            .build_variations
            .iter()
            .filter_map(|v| self.templates.iter().position(|t| &t.name == v))
            .collect();
        if found.is_empty() {
            body(template)
        } else {
            found.into_iter().all(body)
        }
    }
    pub fn construction_report(&self) -> Option<&build::Report> {
        self.construction.as_ref().map(|c| &c.report)
    }
    pub fn enable_construction(
        &mut self,
        setup: &build::Setup,
        specs: Vec<build::Spec>,
        rules: build::Rules,
        restricted: Vec<bool>,
        width: usize,
        border: i32,
    ) -> Result<(), String> {
        if self.tick != 0
            || !self.movement_enabled
            || self.construction.is_some()
            || specs.len() != self.templates.len()
            || setup.players.is_empty()
            || width == 0
            || restricted.is_empty()
            || !restricted.len().is_multiple_of(width)
        {
            return Err("construction requires fresh movement world, player setup".into());
        }
        let mut players = BTreeMap::new();
        for p in &setup.players {
            if p.player == 0
                || players
                    .insert(
                        p.player,
                        build::Player {
                            money: p.money,
                            production: 0,
                            consumption: 0,
                            built: 0,
                            spent: 0,
                            earned: 0,
                            radar_disabled: false,
                            sabotaged_until: 0,
                            cash_bounty: 0.0,
                        },
                    )
                    .is_some()
            {
                return Err("invalid construction player setup".into());
            }
        }
        for o in self.objects() {
            if let Some(p) = players.get_mut(&o.actor.player) {
                let e = specs[o.template].energy;
                if e > 0 {
                    p.production += e;
                } else {
                    p.consumption -= e;
                }
            }
        }
        let power: Vec<(u32, bool)> = players
            .iter()
            .map(|(&player, p)| (player, p.production >= p.consumption))
            .collect();
        let mut crc = Crc::default();
        crc.update(&self.config_crc.to_le_bytes());
        crc.update(b"construction-v1");
        crc.update(
            &serde_json::to_vec(&(setup, &specs, &rules, &restricted, width, border))
                .map_err(|e| e.to_string())?,
        );
        self.config_crc = crc.value();
        self.construction = Some(build::System {
            specs: specs.into(),
            rules,
            report: build::Report {
                players,
                sites: Default::default(),
                tasks: Default::default(),
                pending: Default::default(),
            },
            restricted: restricted.into(),
            map_width: width,
            map_border: border,
        });
        for (player, sufficient) in power {
            self.power_brown_out(player, !sufficient);
        }
        Ok(())
    }
    fn build_move(&mut self, id: u32, position: [f32; 3]) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.move_to_position(
                view,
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
    pub(super) fn build_idle(&mut self, id: u32) {
        self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
            ai.idle(view, id, rng, effects, ctx, false, false, CommandSource::Ai)
        });
    }
    pub(super) fn build_collision(
        &self,
        p: [f32; 3],
        g: Geometry,
        h: f32,
        a: f32,
        other: &Object,
    ) -> bool {
        // Partition scans never see contained objects, which leave the partition.
        let Some(e) = self.partition.as_ref().unwrap().entry(other.actor.id) else {
            return false;
        };
        let height = self.construction.as_ref().unwrap().specs[other.template].height;
        build::collides(p, g, h, a, other.position, e.geometry, height, e.angle)
    }
    /// BuildAssistant::isRemovableForConstruction.
    fn removable_for_construction(&self, o: &Object) -> bool {
        let t = &self.templates[o.template];
        t.is_kind_of("CLEARED_BY_BUILD") || t.is_kind_of("SHRUBBERY") || Self::effectively_dead(o)
    }
    /// BuildAssistant::moveObjectsForConstruction: units with an AI that the player
    /// does not see as enemies (its own, allied and neutral ones, even sleeping
    /// ones) move to a random point around the footprint: the template's box, or a 10-high box of its major
    /// radius. The builder is idled by construct instead; enemies and units without
    /// an AI already made the location illegal for a human.
    fn move_objects_for_construction(
        &mut self,
        builder: u32,
        player: u32,
        p: [f32; 3],
        angle: f32,
        g: Geometry,
        height: f32,
    ) {
        let (g, height) = if g.shape == Shape::Box {
            (g, height)
        } else {
            let major = g.major;
            let g = Geometry {
                shape: Shape::Box,
                small: false,
                major,
                minor: major,
            };
            (g, 10.0)
        };
        let in_way: Vec<u32> = self
            .objects()
            .filter(|other| {
                let t = &self.templates[other.template];
                other.actor.id != builder
                    && other.ai.is_some()
                    && self.player_object_relationship(player, other)
                        != crate::players::Relationship::Enemies
                    && !t.is_kind_of("MINE")
                    && !t.is_kind_of("INERT")
                    && !t.is_kind_of("ALWAYS_SELECTABLE")
                    && !self.removable_for_construction(other)
                    && self.build_collision(p, g, height, angle, other)
            })
            .map(|other| other.actor.id)
            .collect();
        let minor = g.minor;
        let radius = (g.major * g.major + minor * minor).sqrt() * 1.4;
        for id in in_way {
            let varied = self.random.logic.real(0.5, 1.5) * radius;
            let direction = self
                .random
                .logic
                .real(-std::f32::consts::PI, std::f32::consts::PI);
            let destination = [
                p[0] + varied * rgenerals_compat::numeric::cos(direction),
                p[1] + varied * rgenerals_compat::numeric::sin(direction),
                p[2],
            ];
            // Even a sleeping AI unit responds (aiMoveToPositionEvenIfSleeping).
            let mobile = self.object(id).is_some_and(|o| self.is_mobile(o));
            self.command(id, CommandSource::Ai, |ai, view, rng, effects, _, ctx| {
                ai.move_to_position_even_if_sleeping(
                    view,
                    id,
                    rng,
                    effects,
                    ctx,
                    destination,
                    mobile,
                )
            });
        }
    }
    /// isLocationLegalToBuild's SHROUD_REVEALED test, used by the player's placement and
    /// a human dozer's construct (not the AI's): the cell at `p` must be clear to the
    /// player right now, not fogged or shrouded. Without shroud everything is clear.
    pub(super) fn shroud_revealed(&self, player: u32, p: [f32; 3]) -> Result<(), &'static str> {
        match self.shroud_status(player, [p[0], p[1]]) {
            Some(Status::Fogged | Status::Shrouded) => Err("construction: shroud"),
            _ => Ok(()),
        }
    }
    /// isLocationLegalToBuild(CLEAR_PATH | TERRAIN_RESTRICTIONS | NO_OBJECT_OVERLAP)
    /// for `player`; the path test needs a builder.
    pub(super) fn legal_build(
        &self,
        player: u32,
        builder: Option<u32>,
        template: usize,
        p: [f32; 3],
        a: f32,
    ) -> Result<(), &'static str> {
        self.legal_build_ignoring(player, builder, template, p, a, false, &mut None)
    }
    /// `legal_build` with IGNORE_STEALTHED: the placement preview (InGameUI) passes
    /// over a non-allied object that is stealthed, undetected and not disguised.
    /// `bib` receives the object the original gives a highlighted bib
    /// (`addFactionBib(them, TRUE)`) and its extra width.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn legal_build_ignoring(
        &self,
        player: u32,
        builder: Option<u32>,
        template: usize,
        p: [f32; 3],
        a: f32,
        ignore_stealthed: bool,
        bib: &mut Option<(u32, f32)>,
    ) -> Result<(), &'static str> {
        let c = self.construction.as_ref().unwrap();
        let spec = &c.specs[template];
        let terrain = self.terrain.as_ref().unwrap();
        let info = terrain.info();
        let extent = info.maximum_pathfind_extent;
        if p[0] < extent.lo[0] || p[1] < extent.lo[1] || p[0] > extent.hi[0] || p[1] > extent.hi[1]
        {
            return Err("construction: restricted terrain");
        }
        // isLocationClearOfObjects: moveObjectsForConstruction moves the rest away. The
        // relationship is the builder's; without one every object is neutral.
        for other in self.objects() {
            if self.build_collision(p, spec.geometry, spec.height, a, other) {
                let t = &self.templates[other.template];
                let rel = match builder.and_then(|b| self.object(b)) {
                    Some(b) => self.object_relationship(b, other),
                    None if builder.is_some() => self.player_object_relationship(player, other),
                    None => Relationship::Neutral,
                };
                // An unseen stealthed object: the preview (IGNORE_STEALTHED) passes
                // over it; placing (FAIL_STEALTHED_WITHOUT_FEEDBACK) still fails on it,
                // but as LBC_GENERIC_FAILURE without its bib.
                let mut feedback = true;
                if rel != Relationship::Allies
                    && self.stealthed_undetected(other.actor.id)
                    && other.disguised.is_none()
                {
                    if ignore_stealthed {
                        continue;
                    }
                    feedback = false;
                }
                // Patch 1.01: a busy ally (using an ability or AI_BUSY) is not moved.
                if rel == Relationship::Allies
                    && (World::using_ability_status(other)
                        || other.ai.as_ref().is_some_and(|ai| ai.is_busy()))
                {
                    return Err("construction: objects in the way");
                }
                // Rubble, scrap, dead units, trees and props are removable for construction.
                if self.removable_for_construction(other)
                    || t.is_kind_of("MINE")
                    || t.is_kind_of("INERT")
                {
                    continue;
                }
                // A disabled object cannot move out of the way.
                if t.is_kind_of("IMMOBILE")
                    || other.disabled(self.tick)
                    || rel == Relationship::Enemies
                {
                    if !feedback {
                        return Err("construction: generic failure");
                    }
                    *bib = Some((other.actor.id, 0.0));
                    return Err("construction: objects in the way");
                }
            }
        }
        // BuildAssistant's additional structure bib / factory-exit overlap checks.
        let mut bounds = spec.geometry;
        bounds.major += spec.bib_width;
        if bounds.shape != Shape::Box {
            bounds.shape = Shape::Box;
            bounds.minor = bounds.major;
        } else {
            bounds.minor += spec.bib_width;
        }
        let mut exit = spec.geometry;
        exit.major = spec.exit_width / 2.0;
        if exit.shape != Shape::Box {
            exit.minor = spec.geometry.major;
        }
        let offset = spec.geometry.major + spec.exit_width / 2.0;
        let ep = [
            p[0] + rgenerals_compat::numeric::cos(a) * offset,
            p[1] + rgenerals_compat::numeric::sin(a) * offset,
            p[2],
        ];
        let range = 2.0 * (spec.geometry.major + spec.geometry.minor);
        for other in self.objects().filter(|o| {
            self.templates[o.template].is_kind_of("STRUCTURE")
                && !self.templates[o.template].is_kind_of("CLEARED_BY_BUILD")
        }) {
            // The partition scan never meets a contained structure (a carried one).
            let Some(e) = self.partition.as_ref().unwrap().entry(other.actor.id) else {
                continue;
            };
            let os = &c.specs[other.template];
            let dx = p[0] - other.position[0];
            let dy = p[1] - other.position[1];
            let radius = if e.geometry.shape == Shape::Box {
                (e.geometry.major * e.geometry.major + e.geometry.minor * e.geometry.minor).sqrt()
            } else {
                e.geometry.major
            };
            if (dx * dx + dy * dy).sqrt() - radius > range {
                continue;
            }
            let mut his = e.geometry;
            his.major += os.bib_width;
            if his.shape != Shape::Box {
                his.shape = Shape::Box;
                his.minor = his.major;
            } else {
                his.minor += spec.bib_width;
            }
            let collide =
                |p, g, q, h| build::collides(p, g, spec.height, a, q, h, os.height, e.angle);
            if collide(p, bounds, other.position, his) {
                *bib = Some((other.actor.id, 0.0));
                return Err("construction: structure bib overlap");
            }
            if self.templates[other.template].is_kind_of("IMMOBILE") {
                let offset = e.geometry.major + os.exit_width / 2.0;
                let hep = [
                    other.position[0] + rgenerals_compat::numeric::cos(e.angle) * offset,
                    other.position[1] + rgenerals_compat::numeric::sin(e.angle) * offset,
                    other.position[2],
                ];
                let mut hexit = e.geometry;
                hexit.major = os.exit_width / 2.0;
                if hexit.shape != Shape::Box {
                    hexit.minor = e.geometry.major;
                }
                if (spec.exit_width > 0.0 && collide(ep, exit, other.position, his))
                    || (os.exit_width > 0.0 && collide(p, bounds, hep, hexit))
                    || (spec.exit_width > 0.0
                        && os.exit_width > 0.0
                        && collide(ep, exit, hep, hexit))
                {
                    *bib = Some((other.actor.id, 0.0));
                    return Err("construction: factory exit overlap");
                }
            }
        }
        // Supply centers keep SupplyBuildBorder clear of the closest supply source.
        if self.templates[template].is_kind_of("CANNOT_BUILD_NEAR_SUPPLIES")
            && c.rules.supply_border > 0.0
        {
            let radius = |g: Geometry| match g.shape {
                Shape::Box => (g.major * g.major + g.minor * g.minor).sqrt(),
                _ => g.major,
            };
            let range = radius(spec.geometry) + c.rules.supply_border * 2.0;
            // getClosestObject(FROM_BOUNDINGSPHERE_2D): the position side has no radius.
            let mut closest: Option<(f32, &Object)> = None;
            for other in self
                .objects()
                .filter(|o| self.templates[o.template].is_kind_of("SUPPLY_SOURCE"))
            {
                let Some(e) = self.partition.as_ref().unwrap().entry(other.actor.id) else {
                    continue;
                };
                let (dx, dy) = (other.position[0] - p[0], other.position[1] - p[1]);
                let actual = dx * dx + dy * dy;
                let total = radius(e.geometry);
                let shrunken = if total > 0.0 {
                    let distance = actual.sqrt() - total;
                    if distance <= 0.0 {
                        0.0
                    } else {
                        distance * distance
                    }
                } else {
                    actual
                };
                if shrunken < range * range && closest.is_none_or(|(d, _)| shrunken < d) {
                    closest = Some((shrunken, other));
                }
            }
            if let Some((_, near)) = closest {
                let e = self
                    .partition
                    .as_ref()
                    .unwrap()
                    .entry(near.actor.id)
                    .unwrap();
                let mut expanded = e.geometry;
                expanded.major += c.rules.supply_border;
                expanded.minor += c.rules.supply_border;
                let height = c.specs[near.template].height;
                if build::collides(
                    p,
                    spec.geometry,
                    spec.height,
                    a,
                    near.position,
                    expanded,
                    height,
                    e.angle,
                ) {
                    *bib = Some((near.actor.id, c.rules.supply_border));
                    return Err("construction: too close to supplies");
                }
            }
        }
        // CLEAR_PATH only binds a builder that moves: a Sneak Attack's command
        // center (IMMOBILE) places anywhere else legal. isQuickPathAvailable asks
        // clientSafeQuickDoesPathExistForUI, which compares terrain zones only:
        // structures (stealthed ones too) never refuse the site.
        let finder = self.pathfinder.as_ref().unwrap();
        if let Some(builder) = builder
            && !self.templates[self.object(builder).unwrap().template].is_kind_of("IMMOBILE")
        {
            let o = self.object(builder).unwrap();
            let mover = self
                .mover(self.index(builder).unwrap())
                .ok_or("construction: no ground mover")?;
            if !finder.quick_does_path_exist_for_ui(mover.surfaces, o.position, p) {
                return Err("construction: no clear path");
            }
        }
        // On a bridge: somewhat restricted.
        if terrain.layer_for_destination(p) != crate::route::LAYER_GROUND {
            return Err("construction: restricted terrain");
        }
        let mut high = info.extent.lo[2];
        let mut low = info.extent.hi[2];
        for resolution in [30.0, 10.0] {
            for sample in build::footprint(p, a, spec.geometry, resolution) {
                let point = terrain
                    .sample(sample[0], sample[1])
                    .map_err(|_| "construction: restricted terrain")?;
                let x = real_to_int_floor(sample[0] / 10.0);
                let y = real_to_int_floor(sample[1] / 10.0);
                let rx = (x + c.map_border).clamp(0, c.map_width as i32 - 1) as usize;
                let ry = (y + c.map_border).clamp(0, (c.restricted.len() / c.map_width) as i32 - 1)
                    as usize;
                let restrict_index = ry * c.map_width + rx;
                if finder.cell_kind(x, y).is_none_or(|(k, _)| {
                    matches!(
                        k,
                        crate::pathfinding::CELL_WATER
                            | crate::pathfinding::CELL_CLIFF
                            | crate::pathfinding::CELL_IMPASSABLE
                    )
                }) || c.restricted.get(restrict_index).copied().unwrap_or(true)
                {
                    return Err("construction: restricted terrain");
                }
                high = high.max(point.height);
                low = low.min(point.height);
                let edge = c.rules.edge_distance;
                if edge > 0.0
                    && (sample[0] < info.extent.lo[0] + edge
                        || sample[1] < info.extent.lo[1] + edge
                        || sample[0] > info.extent.hi[0] - edge
                        || sample[1] > info.extent.hi[1] - edge)
                {
                    return Err("construction: too close to map edge");
                }
            }
            if high - low > c.rules.height_variation {
                return Err("construction: not flat enough");
            }
        }
        Ok(())
    }
    /// Returns the new construction site.
    pub(super) fn construct(
        &mut self,
        id: u32,
        unit: &str,
        p: [f32; 3],
        angle: f32,
    ) -> Option<u32> {
        self.construct_with(id, unit, p, angle, false)
    }
    /// `DozerAIUpdate::construct`; `rebuild` (a hole's Worker) skips the affordability,
    /// `canMakeUnit` and location checks and pays nothing.
    pub(super) fn construct_with(
        &mut self,
        id: u32,
        unit: &str,
        p: [f32; 3],
        angle: f32,
        rebuild: bool,
    ) -> Option<u32> {
        let Some(c) = &self.construction else {
            self.boundary(id, "construction: player/placement setup unavailable");
            return None;
        };
        let o = self.object(id)?;
        let builder = o.template;
        let player = o.actor.player;
        if o.actor.health <= 0.0
            || o.dozer_idle_since.is_none()
            || !c.report.players.contains_key(&player)
        {
            return None;
        }
        let Some(template) = self.templates.iter().position(|t| t.name == unit) else {
            self.boundary(id, "construction: template unavailable");
            return None;
        };
        let spec = &c.specs[template];
        // DozerAIUpdate::construct: a computer player's dozer skips canMakeUnit and the
        // location test ("the ai will validate, or cheat"); buildObjectNow still asks
        // isPossibleToMakeUnit (the command set).
        let computer = self.ai_index(player).is_some();
        let checked = !rebuild && !computer;
        // buildObjectNow's isPossibleToMakeUnit and construct's canMakeUnit return NULL
        // quietly: a rebuild hole's plain GLA Worker cannot build a general's
        // structures, so the AI's base building tries again later.
        if !rebuild && !c.specs[builder].allowed.iter().any(|n| n == unit) {
            return None;
        }
        if checked && !self.can_build_status(player, template) {
            return None;
        }
        if !self.templates[template].is_kind_of("STRUCTURE")
            || spec.geometry.shape == Shape::Sphere
            || !spec.seconds.is_finite()
            || spec.seconds <= 0.0
            || !self.built_with_body(template)
            || spec.cost < 0
            || spec.geometry.major <= 0.0
            || (spec.geometry.shape == Shape::Box && spec.geometry.minor <= 0.0)
        {
            self.boundary(id, "construction: unsupported construction template");
            return None;
        }
        if checked && !self.prerequisites_met(player, template) {
            // canMakeUnit rejects a temporarily unavailable prerequisite normally.
            return None;
        }
        if checked
            && spec.maximum > 0
            && self
                .objects()
                .filter(|o| o.actor.player == player && !Self::effectively_dead(o))
                .filter(|o| self.same_type(template, o.template))
                .count()
                >= spec.maximum as usize
        {
            self.boundary(id, "construction: maximum simultaneous count");
            return None;
        }
        // BuildAssistant idles the dozer before construct's money/location checks.
        self.build_idle(id);
        let c = self.construction.as_ref().unwrap();
        let money = c.report.players[&player].money;
        // Money::withdraw takes at most what the player has.
        let cost = if rebuild {
            0
        } else {
            self.build_cost(player, template)
                .min(if computer { money } else { u32::MAX })
        };
        if cost > money {
            self.boundary(id, "construction: insufficient money");
            return None;
        }
        if p.iter().any(|v| !v.is_finite() || v.abs() > 100000.0)
            || !angle.is_finite()
            || angle.abs() > 100.0
        {
            self.boundary(id, "construction: invalid transform");
            return None;
        }
        // construct's isLocationLegalToBuild returns NULL quietly: the dozer idles where
        // it stands, as when the preview turned red between the click and the logic.
        if checked
            && self
                .shroud_revealed(player, p)
                .and_then(|_| self.legal_build(player, Some(id), template, p, angle))
                .is_err()
        {
            return None;
        }
        let spec = self.construction.as_ref().unwrap().specs[template].clone();
        // BuildAssistant::clearRemovableForConstruction: dead things in the footprint go.
        let removable: Vec<u32> = self
            .objects()
            .filter(|other| {
                self.removable_for_construction(other)
                    && !self.templates[other.template].is_kind_of("ALWAYS_SELECTABLE")
                    && self.build_collision(p, spec.geometry, spec.height, angle, other)
            })
            .map(|other| other.actor.id)
            .collect();
        for dead in removable {
            self.queue_destroy(dead);
        }
        self.notices.push(Notice::ClearScenery {
            position: p,
            geometry: spec.geometry,
            height: spec.height,
            angle,
        });
        self.move_objects_for_construction(id, player, p, angle, spec.geometry, spec.height);
        // Constructor order/RNG/wake frames come from the same ThingFactory path.
        let setup = Setup {
            id: None,
            player,
            unit: unit.into(),
            position: p,
            angle,
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
            team: None,
        };
        let site = self
            .new_object(&setup)
            .expect("validated construction template");
        self.construction
            .as_mut()
            .unwrap()
            .report
            .players
            .get_mut(&player)
            .unwrap()
            .money -= cost;
        let terrain = Arc::make_mut(self.terrain.as_mut().unwrap());
        terrain
            .flatten(p, angle, spec.geometry)
            .expect("validated terrain flattening");
        let position = [p[0], p[1], terrain.sample(p[0], p[1]).unwrap().height];
        self.pathfinder
            .as_mut()
            .unwrap()
            .set_terrain(self.terrain.as_ref().unwrap().clone());
        let index = self.index(site).unwrap();
        self.objects[index].as_mut().unwrap().position = position;
        self.partition
            .as_mut()
            .unwrap()
            .register(site, position, angle, spec.geometry, true)
            .unwrap();
        let index = self.index(site).unwrap();
        if self.supply_enabled {
            self.attach_dock(index)
                .expect("validated supply center registration");
        }
        let fp = self.footprint(index).unwrap();
        self.pathfinder
            .as_mut()
            .unwrap()
            .classify_object_footprint(&fp, true, self.tick);
        self.objects[index].as_mut().unwrap().actor.health = 1.0;
        // Created UNDER_CONSTRUCTION: the module constructors start no recharge.
        for t in &mut self.objects[index].as_mut().unwrap().special_powers {
            t.available_on = 0;
        }
        let record = build::Site {
            producer: id,
            builder: id,
            percent: 0.0,
            under_construction: true,
            awaiting: true,
            active: false,
            partial: false,
            complete_frame: None,
        };
        self.construction
            .as_mut()
            .unwrap()
            .report
            .sites
            .insert(site, record);
        self.new_build_task(id, site);
        Some(site)
    }
    /// `ThingTemplate::getBuildable`: GameLogic's script override, else the template's.
    pub(super) fn buildable_status(&self, template: usize) -> u8 {
        let name = &self.templates[template].name;
        self.buildable_overrides
            .iter()
            .find(|(n, _)| n == name)
            .map(|o| o.1)
            .or_else(|| {
                self.construction
                    .as_ref()
                    .map(|c| c.specs[template].buildable)
            })
            .unwrap_or(0)
    }
    /// Player::canBuild's allowedToBuild and buildable status: never BSTATUS_NO, and
    /// BSTATUS_ONLY_BY_AI only for a computer player.
    pub(super) fn can_build_status(&self, player: u32, template: usize) -> bool {
        if !self.allowed_to_build(player, template) {
            return false;
        }
        let computer = self
            .players
            .as_ref()
            .and_then(|p| p.player(player))
            .is_some_and(|p| p.kind == crate::players::Kind::Computer);
        match self.buildable_status(template) {
            2 => false,
            3 => computer,
            _ => true,
        }
    }
    /// Player::canBuild: allowed, buildable, prerequisites met (unless ignored) and
    /// below any MaxSimultaneousOfType.
    pub(super) fn player_can_build(&self, player: u32, template: usize) -> bool {
        if !self.can_build_status(player, template) {
            return false;
        }
        if self.buildable_status(template) == 1 {
            return true;
        }
        self.prerequisites_met(player, template) && self.can_build_more_of_type(player, template)
    }
    /// ProductionPrerequisite::isSatisfied for every object prerequisite: a living,
    /// finished object of the player's for each group; BSTATUS_IGNORE_PREREQUISITES
    /// skips them.
    pub(super) fn prerequisites_met(&self, player: u32, template: usize) -> bool {
        if self.buildable_status(template) == 1 {
            return true;
        }
        let c = self.construction.as_ref().unwrap();
        let spec = &c.specs[template];
        if !spec.sciences.iter().all(|s| self.has_science(player, s)) {
            return false;
        }
        // calcNumPrereqUnitsOwned's countObjectsByThingTemplate: equivalent templates
        // count.
        spec.prerequisites.iter().all(|group| {
            let group = self.templates_named(group);
            self.objects().any(|o| {
                o.actor.player == player
                    && o.actor.health > 0.0
                    && group.iter().any(|&t| self.equivalent(o.template, t))
                    && c.report
                        .sites
                        .get(&o.actor.id)
                        .is_none_or(|s| !s.under_construction)
            })
        })
    }
    fn new_build_task(&mut self, id: u32, site: u32) {
        self.cancel_task_kind(id, false);
        let dock = self.find_build_dock(id, site);
        let position = self.object(site).unwrap().position;
        self.construction
            .as_mut()
            .unwrap()
            .report
            .sites
            .get_mut(&site)
            .unwrap()
            .builder = id;
        let dx = dock[0] - position[0];
        let dy = dock[1] - position[1];
        let length = (dx * dx + dy * dy).sqrt();
        let mut end = dock;
        if length != 0.0 {
            end[0] += dx / length * 50.0;
            end[1] += dy / length * 50.0;
        }
        self.exit_supply_truck_state(id);
        self.insert_task(
            id,
            build::Task {
                target: site,
                order_frame: self.tick,
                stage: Stage::Idle,
                dock,
                end,
                subtask: 0,
                enter_frame: 0,
                repair: false,
            },
        );
    }
    /// `newTask`'s "handle getting two tasks": a pending task of the same kind is
    /// cancelled (`cancelTask`, which idles the dozer).
    pub(super) fn cancel_task_kind(&mut self, id: u32, repair: bool) {
        let report = &self.construction.as_ref().unwrap().report;
        let same = |t: &build::Task| t.repair == repair && t.target != 0;
        if report.pending.get(&id).is_some_and(same) {
            self.construction
                .as_mut()
                .unwrap()
                .report
                .pending
                .remove(&id);
            if let Some(i) = self.index(id) {
                self.objects[i].as_mut().unwrap().conditions.constructing = false;
            }
            self.build_idle(id);
        } else if report.tasks.get(&id).is_some_and(same) {
            self.cancel_build_task(id);
        }
    }
    /// `newTask` records the order and resets the primary machine: the newest order is
    /// the most recent command, and the task being worked on waits as the other one.
    fn insert_task(&mut self, id: u32, task: build::Task) {
        let report = &mut self.construction.as_mut().unwrap().report;
        if let Some(mut old) = report.tasks.insert(id, task)
            && old.target != 0
        {
            old.stage = Stage::Idle;
            old.subtask = 0;
            report.pending.insert(id, old);
        }
    }
    /// `isTaskPending(DOZER_TASK_BUILD)`.
    pub(super) fn build_task_pending(&self, id: u32) -> bool {
        self.construction.as_ref().is_some_and(|c| {
            [c.report.tasks.get(&id), c.report.pending.get(&id)]
                .into_iter()
                .flatten()
                .any(|t| !t.repair && t.target != 0)
        })
    }
    fn find_build_dock(&mut self, id: u32, site: u32) -> [f32; 3] {
        let me = self.object(id).unwrap().position;
        let goal = self.object(site).unwrap();
        let mut center = goal.position;
        let major = self.construction.as_ref().unwrap().specs[goal.template]
            .geometry
            .major;
        let delta = [me[0] - center[0], me[1] - center[1], me[2] - center[2]];
        // Original Vector3::Normalize uses WWMath::Inv_Sqrt.
        let len = delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2];
        if len != 0.0 {
            let inv = crate::terrain::inv_sqrt(len);
            for i in 0..3 {
                center[i] += delta[i] * inv * (major / 2.0);
            }
        }
        let extent = self
            .terrain
            .as_ref()
            .unwrap()
            .info()
            .maximum_pathfind_extent;
        if center[0] < extent.lo[0]
            || center[1] < extent.lo[1]
            || center[0] > extent.hi[0]
            || center[1] > extent.hi[1]
        {
            return center;
        }
        let start = self.random.logic.real(0.0, 2.0 * std::f32::consts::PI);
        let mut dist = 0.0;
        while dist <= 100.0 {
            let spacing = if dist == 0.0 {
                2.0 * std::f32::consts::PI
            } else {
                (5.0 / (dist + 1.0)) * (2.0 * std::f32::consts::PI / 6.0)
            };
            let samples = real_to_int_ceil((2.0 * std::f32::consts::PI / spacing) / 2.0);
            for i in 0..samples {
                for side in [1.0, -1.0] {
                    if i == 0 && side < 0.0 {
                        continue;
                    }
                    let a = if side > 0.0 {
                        start + spacing * i as f32
                    } else {
                        start - spacing * i as f32
                    };
                    let x = dist * rgenerals_compat::numeric::cos(a) + center[0];
                    let y = dist * rgenerals_compat::numeric::sin(a) + center[1];
                    let Ok(s) = self.terrain.as_ref().unwrap().sample(x, y) else {
                        continue;
                    };
                    if (s.height - center[2]).abs() > 10.0 || s.cliff {
                        continue;
                    }
                    let finder = self.pathfinder.as_ref().unwrap();
                    let cell =
                        finder.cell_kind((x / 10.0).floor() as i32, (y / 10.0).floor() as i32);
                    if cell.is_none_or(|(k, _)| {
                        matches!(
                            k,
                            crate::pathfinding::CELL_IMPASSABLE | crate::pathfinding::CELL_WATER
                        )
                    }) {
                        continue;
                    }
                    let pos = [x, y, s.height];
                    let g = Geometry {
                        shape: Shape::Sphere,
                        small: true,
                        major: 5.0,
                        minor: 5.0,
                    };
                    if self
                        .objects()
                        .any(|o| o.actor.id != id && self.build_collision(pos, g, 5.0, a, o))
                    {
                        continue;
                    }
                    let mover = self.mover(self.index(id).unwrap()).unwrap();
                    if !finder.quick_does_path_exist(mover.surfaces, me, pos) {
                        continue;
                    }
                    return pos;
                }
            }
            dist += 5.0;
        }
        center
    }
    pub(super) fn cancel_build_task(&mut self, id: u32) {
        self.complete_build_task(id);
        self.build_idle(id);
    }
    /// `internalTaskComplete` of the task being worked on; the primary machine then takes
    /// up the other pending task once the AI is idle.
    fn complete_build_task(&mut self, id: u32) {
        if let Some(c) = &mut self.construction {
            c.report.tasks.remove(&id);
            if let Some(next) = c.report.pending.remove(&id) {
                c.report.tasks.insert(id, next);
            }
        }
        if let Some(i) = self.index(id) {
            self.objects[i].as_mut().unwrap().conditions.constructing = false;
        }
    }
    /// Object::onDisabledEdge: a dozer becoming disabled (EMP, subdual, a sniped
    /// driver, a hack) says goodbye to its current task so someone else can do it.
    /// Checked from its AI update, which a disabled object skips but retries every frame.
    pub(super) fn dozer_disabled_edge(&mut self, index: usize) {
        let now = self.tick;
        let o = self.objects[index].as_mut().unwrap();
        let id = o.actor.id;
        let disabled = o.disabled(now);
        let was = std::mem::replace(&mut o.dozer_disabled, disabled);
        let current = self
            .construction
            .as_ref()
            .and_then(|c| c.report.tasks.get(&id))
            .is_some_and(|t| t.stage != Stage::Idle);
        if disabled && !was && current {
            self.cancel_build_task(id);
        }
    }
    /// DozerAIUpdate::update and its action state: the mine-clearing weapon set
    /// while there is no task, none while a task's action goes on, back again once
    /// it completes.
    pub(super) fn update_construction(&mut self, index: usize) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let task = |w: &Self| {
            w.construction
                .as_ref()
                .and_then(|c| c.report.tasks.get(&id).map(|t| t.stage))
        };
        self.dozer_disabled_edge(index);
        if task(self).is_none() {
            self.set_mine_clearing_detail(index, true);
            return;
        }
        self.update_construction_task(index);
        let Some(index) = self.index(id) else { return };
        match task(self) {
            None => self.set_mine_clearing_detail(index, true),
            Some(Stage::Action) => self.set_mine_clearing_detail(index, false),
            Some(_) => {}
        }
    }
    fn update_construction_task(&mut self, index: usize) {
        let id = self.objects[index].as_ref().unwrap().actor.id;
        let Some(task) = self
            .construction
            .as_ref()
            .and_then(|c| c.report.tasks.get(&id))
            .cloned()
        else {
            return;
        };
        let Some(goal) = self.object(task.target) else {
            if task.stage == Stage::Pick {
                self.cancel_build_task(id);
            } else {
                self.construction
                    .as_mut()
                    .unwrap()
                    .report
                    .tasks
                    .get_mut(&id)
                    .unwrap()
                    .stage = Stage::Pick;
            }
            return;
        };
        if self.objects[index].as_ref().unwrap().actor.health <= 0.0 {
            return;
        }
        // DozerAIUpdate::update: the current repair is cancelled once canRepairObject
        // fails (the target is whole, dead, hostile or under construction).
        if task.repair
            && task.stage != Stage::Idle
            && !self.can_repair_object(
                self.objects[index].as_ref().unwrap(),
                goal,
                CommandSource::Ai,
            )
        {
            self.cancel_build_task(id);
            return;
        }
        let mut task = task;
        match task.stage {
            Stage::Idle => {
                // isBuildMostImportant / isRepairMostImportant: only an idle AI.
                let idle = self.objects[index]
                    .as_ref()
                    .unwrap()
                    .ai
                    .as_ref()
                    .is_some_and(|ai| ai.is_idle());
                if task.order_frame > 0 && idle {
                    task.stage = Stage::Pick;
                }
            }
            Stage::Pick => {
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .ai
                    .as_mut()
                    .unwrap()
                    .ignore_obstacle(task.target);
                self.build_move(id, task.dock);
                task.stage = Stage::Move;
            }
            Stage::Move => {
                let o = self.objects[index].as_ref().unwrap();
                // getGeometryInfo: a contained dozer has no partition entry.
                let g = self.retained.geometries[o.template];
                let height = self.construction.as_ref().unwrap().specs[o.template].height;
                let radius = match g.shape {
                    Shape::Box => {
                        (g.major * g.major + g.minor * g.minor + (height * 0.5).powi(2)).sqrt()
                    }
                    Shape::Cylinder => (height * 0.5).max(g.major),
                    Shape::Sphere => g.major,
                };
                // Somebody else is already repairing it: this task is over.
                if task.repair {
                    let other = self.sole_benefactor(task.target).filter(|&h| h != id);
                    if other.is_some() {
                        self.complete_build_task(id);
                        return;
                    }
                } else if self.construction.as_ref().unwrap().report.sites[&task.target].builder
                    != id
                {
                    self.objects[index]
                        .as_mut()
                        .unwrap()
                        .conditions
                        .constructing = false;
                    task.target = 0;
                    task.order_frame = 0;
                    task.stage = Stage::Pick;
                    self.construction
                        .as_mut()
                        .unwrap()
                        .report
                        .tasks
                        .insert(id, task);
                    return;
                }
                let dx = o.position[0] - task.dock[0];
                let dy = o.position[1] - task.dock[1];
                let distance = ((dx * dx + dy * dy).sqrt() - radius).max(0.0);
                if distance * distance <= (radius + 15.0).max(70.0).powi(2) {
                    if !task.repair {
                        let site = self
                            .construction
                            .as_mut()
                            .unwrap()
                            .report
                            .sites
                            .get_mut(&task.target)
                            .unwrap();
                        site.awaiting = false;
                        site.partial = true;
                        site.active = true;
                    }
                    task.stage = Stage::Action;
                    task.subtask = 0;
                    task.enter_frame = self.tick;
                } else if o.ai.as_ref().unwrap().state() == Some(ai::AI_IDLE) {
                    task.stage = Stage::Pick;
                }
            }
            Stage::Action if task.repair => {
                // DozerActionDoActionState, DOZER_TASK_REPAIR.
                let (health, max) = {
                    let g = self.object(task.target).unwrap();
                    (g.actor.health, g.max_health)
                };
                if health == max {
                    // "DOZER:RepairComplete" for every player's dozer.
                    self.notices.push(Notice::RepairComplete { dozer: id });
                    self.complete_build_task(id);
                    return;
                }
                self.objects[index]
                    .as_mut()
                    .unwrap()
                    .conditions
                    .constructing = true;
                let per_second = self.objects[index]
                    .as_ref()
                    .unwrap()
                    .modules
                    .iter()
                    .find_map(|m| match m {
                        ModuleData::AiUpdate { dozer: Some(d), .. } => {
                            Some(d.repair_health_percent_per_second)
                        }
                        _ => None,
                    })
                    .unwrap_or(0.0);
                let amount = max * per_second / 30.0;
                if !self.heal_from_sole_benefactor(task.target, id, amount, 2) {
                    // Another healer got there first: our task is over.
                    self.complete_build_task(id);
                    return;
                }
            }
            // DozerActionDoActionState::update fails a build for another player's
            // site (an ally's resumed one, or a site that changed sides) back to the
            // primary idle state. The task stays pending, so the dozer returns to the
            // dock and fails again, and stays the site's builder.
            // A sniped (unmanned) dozer fails its action the same way.
            Stage::Action
                if goal.actor.player != self.objects[index].as_ref().unwrap().actor.player
                    || self.objects[index].as_ref().unwrap().unmanned =>
            {
                task.stage = Stage::Idle;
            }
            Stage::Action => {
                if task.subtask == 0 {
                    self.build_move(id, task.dock);
                    task.subtask = 1;
                }
                if task.subtask == 1
                    && self.objects[index]
                        .as_ref()
                        .unwrap()
                        .ai
                        .as_ref()
                        .unwrap()
                        .state()
                        == Some(ai::AI_IDLE)
                {
                    task.subtask = 2;
                    // startBuildingSound: the site's UnderConstruction loop, stopped
                    // only when the construction completes.
                    self.sound_loop(task.target, SoundSource::PerUnit("UnderConstruction"), true);
                }
                if task.subtask == 2 {
                    let target_index = self.index(task.target).unwrap();
                    let template = self.objects[target_index].as_ref().unwrap().template;
                    let player = self.objects[index].as_ref().unwrap().actor.player;
                    let c = self.construction.as_mut().unwrap();
                    let spec = &c.specs[template];
                    let frames = build::frames(spec.seconds, &c.report.players[&player], &c.rules);
                    assert!(frames > 0, "positive original construction duration");
                    let site = c.report.sites.get_mut(&task.target).unwrap();
                    site.percent += 100.0 / frames as f32;
                    site.producer = id;
                    site.builder = id;
                    let body = self.objects[target_index]
                        .as_ref()
                        .unwrap()
                        .modules
                        .iter()
                        .find_map(|m| {
                            if let ModuleData::ActiveBody { max_health, .. } = m {
                                Some(*max_health)
                            } else {
                                None
                            }
                        })
                        .unwrap();
                    let health = &mut self.objects[target_index].as_mut().unwrap().actor.health;
                    *health = (*health + body / frames as f32).min(body);
                    self.objects[index]
                        .as_mut()
                        .unwrap()
                        .conditions
                        .constructing = true;
                    if site.percent >= 100.0 {
                        site.percent = -1.0;
                        site.under_construction = false;
                        site.awaiting = false;
                        site.partial = false;
                        site.active = false;
                        site.complete_frame = Some(self.tick);
                        let p = c.report.players.get_mut(&player).unwrap();
                        p.built += 1;
                        if spec.energy > 0 {
                            p.production += spec.energy;
                        } else {
                            p.consumption -= spec.energy;
                        }
                        let brown_out = p.production < p.consumption;
                        if spec.energy != 0 {
                            self.power_brown_out(player, brown_out);
                        }
                        self.supply_build_complete(task.target);
                        // finishBuildingSound.
                        self.sound_loop(
                            task.target,
                            SoundSource::PerUnit("UnderConstruction"),
                            false,
                        );
                        // A rebuild hole's reconstruction is a rebuild.
                        let rebuild = self.objects().any(|o| {
                            o.hole
                                .as_ref()
                                .is_some_and(|h| h.reconstructing == task.target)
                        });
                        self.score_structure_complete(task.target, rebuild);
                        // DozerAIUpdate: recordProduction for the structure's player.
                        if let Some(owner) = self.object(task.target).map(|o| o.actor.player) {
                            self.academy_production(owner, task.target);
                        }
                        self.notices.push(Notice::StructureComplete {
                            object: task.target,
                            builder: id,
                        });
                        self.ai_structure_produced(task.target);
                        // handlePartitionCellMaintenance: the finished building looks
                        // with its full ShroudClearingRange.
                        self.handle_shroud(task.target);
                        // The completed structure runs its upgrade modules now.
                        self.update_upgrade_modules(target_index);
                        self.special_power_build_complete(target_index);
                        self.lock_weapon_build_complete(target_index);
                        let fp = self.footprint(target_index).unwrap();
                        let finder = self.pathfinder.as_mut().unwrap();
                        finder.classify_object_footprint(&fp, false, self.tick);
                        finder.classify_object_footprint(&fp, true, self.tick);
                        let mover = self.mover(index).unwrap();
                        let mut end = task.end;
                        let mut finder = self.pathfinder.take().unwrap();
                        finder.adjust_to_possible_destination(
                            &mover,
                            &UnitsView(self),
                            self.objects[index].as_ref().unwrap().position,
                            &mut end,
                        );
                        self.pathfinder = Some(finder);
                        self.build_move(id, end);
                        self.complete_build_task(id);
                        self.objects[index].as_mut().unwrap().dozer_idle_since = Some(self.tick);
                        return;
                    }
                }
            }
        }
        self.construction
            .as_mut()
            .unwrap()
            .report
            .tasks
            .insert(id, task);
    }
}

impl World {
    /// `Object::getSoleHealingBenefactor`.
    fn sole_benefactor(&self, target: u32) -> Option<u32> {
        let o = self.object(target)?;
        (self.tick <= o.healer_until).then_some(o.healer).flatten()
    }
    /// `Object::attemptHealingFromSoleBenefactor` with `ActiveBody::attemptHealing`
    /// (the armor's HEALING coefficient is its default 100% for structures).
    pub(super) fn heal_from_sole_benefactor(
        &mut self,
        target: u32,
        source: u32,
        amount: f32,
        duration: u32,
    ) -> bool {
        let now = self.tick;
        let Some(index) = self.index(target) else {
            return false;
        };
        let o = self.objects[index].as_ref().unwrap();
        if !(now > o.healer_until || o.healer == Some(source)) {
            return false;
        }
        let armor = o.armor(&self.templates);
        let healing = armor.map_or(amount, |a| {
            a.adjust_damage(crate::damage_types::DamageType::Healing, amount)
        });
        let o = self.objects[index].as_mut().unwrap();
        o.healer = Some(source);
        o.healer_until = now + duration;
        if !Self::effectively_dead(o) && healing > 0.0 {
            let before = o.actor.health;
            o.actor.health = (o.actor.health + healing).min(o.max_health);
            o.last_damage_source = Some(source);
            o.last_damage_type = Some(crate::damage_types::DamageType::Healing);
            o.last_damage_frame = now;
            o.last_damage_cleared.set(false);
            o.last_healing_frame = now;
            let maximum = o.max_health;
            if o.actor.health > before {
                self.poison_on_healing(index);
            }
            self.body_state_changed(index, before, maximum);
        }
        true
    }
    /// `ActionManager::canRepairObject` for a dozer.
    fn can_repair_object(&self, dozer: &Object, target: &Object, source: CommandSource) -> bool {
        if self.shrouded_for_action(dozer.actor.id, target.actor.id, source) {
            return false;
        }
        let t = &self.templates[target.template];
        let under_construction = |o: &Object| {
            self.construction
                .as_ref()
                .and_then(|c| c.report.sites.get(&o.actor.id))
                .is_some_and(|s| s.under_construction)
        };
        !self.hostile(dozer, target)
            && !Self::effectively_dead(target)
            && !t.is_kind_of("BRIDGE")
            && !t.is_kind_of("BRIDGE_TOWER")
            && !under_construction(dozer)
            && !under_construction(target)
            && !t.is_kind_of("REBUILD_HOLE")
            && self.templates[dozer.template].is_kind_of("DOZER")
            && t.is_kind_of("STRUCTURE")
            && target.actor.health != target.max_health
    }
    /// `DozerAIUpdate::privateRepair`: the closest valid friendly structure within
    /// BoredRange is found by `findObjectToRepair`.
    pub(super) fn find_object_to_repair(&self, id: u32, range: f32) -> Option<u32> {
        let me = self.object(id)?;
        let partition = self.partition.as_ref()?;
        let found = partition.in_range(me.position, range, |other| {
            let o = self.object(other)?;
            let (dx, dy) = (
                o.position[0] - me.position[0],
                o.position[1] - me.position[1],
            );
            Some(dx * dx + dy * dy)
        });
        let mut best: Option<(u32, f32)> = None;
        // The original iterator lists the last encountered first.
        for (other, distance) in found.into_iter().rev() {
            let Some(o) = self.object(other) else {
                continue;
            };
            if o.actor.player != me.actor.player
                || !self.templates[o.template].is_kind_of("STRUCTURE")
                || !self.can_repair_object(me, o, CommandSource::Ai)
            {
                continue;
            }
            if best.is_none_or(|(_, d)| distance < d) {
                best = Some((other, distance));
            }
        }
        best.map(|(other, _)| other)
    }
    /// `aiRepair` -> `DozerAIUpdate::aiDoCommand(AICMD_REPAIR)`: without a current task
    /// the dozer idles, then `privateRepair` -> `newTask(DOZER_TASK_REPAIR)`. A build
    /// task being worked on waits until the repair is done.
    pub(super) fn repair_object(&mut self, id: u32, target: u32, source: CommandSource) {
        let Some(index) = self.index(id) else { return };
        if self.objects[index]
            .as_ref()
            .unwrap()
            .dozer_idle_since
            .is_none()
        {
            return;
        }
        self.objects[index]
            .as_mut()
            .unwrap()
            .conditions
            .constructing = false;
        if !self.dozer_command_allowed(id, source) || self.object(target).is_none() {
            return;
        }
        if !self.build_task_current(id) {
            self.build_idle(id);
        }
        let (me, goal) = (self.object(id).unwrap(), self.object(target).unwrap());
        // canAcceptNewRepair: already repairing this target.
        let tasks = &self.construction.as_ref().unwrap().report.tasks;
        if tasks
            .get(&id)
            .is_some_and(|t| t.repair && t.stage != Stage::Idle && t.target == target)
        {
            return;
        }
        if !self.can_repair_object(me, goal, source) {
            return;
        }
        if self.sole_benefactor(target).is_some_and(|h| h != id) {
            return;
        }
        self.cancel_task_kind(id, true);
        let dock = self.find_build_dock(id, target);
        let position = self.object(target).unwrap().position;
        let (dx, dy) = (dock[0] - position[0], dock[1] - position[1]);
        let length = (dx * dx + dy * dy).sqrt();
        let mut end = dock;
        if length != 0.0 {
            end[0] += dx / length * 50.0;
            end[1] += dy / length * 50.0;
        }
        self.exit_supply_truck_state(id);
        self.insert_task(
            id,
            build::Task {
                target,
                order_frame: self.tick,
                stage: Stage::Idle,
                dock,
                end,
                subtask: 0,
                enter_frame: 0,
                repair: true,
            },
        );
    }
    pub(super) fn build_task_current(&self, id: u32) -> bool {
        self.construction
            .as_ref()
            .and_then(|c| c.report.tasks.get(&id))
            .is_some_and(|t| t.stage != Stage::Idle)
    }
    pub(super) fn dozer_command_allowed(&self, id: u32, source: CommandSource) -> bool {
        let Some(o) = self.object(id) else {
            return false;
        };
        let forbid = o
            .modules
            .iter()
            .find_map(|m| {
                if let ModuleData::AiUpdate {
                    forbid_player_commands,
                    ..
                } = m
                {
                    Some(*forbid_player_commands)
                } else {
                    None
                }
            })
            .unwrap_or(false);
        o.ai.as_ref()
            .is_some_and(|ai| ai.allowed(&View(self), id, forbid, source))
    }
    /// `ActionManager::canResumeConstructionOf` for a player's click.
    pub fn can_resume_construction_of(&self, id: u32, target: u32) -> bool {
        self.can_resume_construction_from(id, target, CommandSource::Player)
    }
    /// `ActionManager::canResumeConstructionOf`: an allied living dozer and a site under
    /// construction, in sight, that no builder is currently building.
    fn can_resume_construction_from(&self, id: u32, target: u32, source: CommandSource) -> bool {
        let (Some(me), Some(goal), Some(c)) =
            (self.object(id), self.object(target), &self.construction)
        else {
            return false;
        };
        if self.shrouded_for_action(id, target, source) {
            return false;
        }
        let Some(site) = c.report.sites.get(&target) else {
            return false;
        };
        // ActionManager checks the previous builder's CURRENT task, not just a
        // pending order. Group members can replace a builder still in primary idle.
        let building = self.object(site.builder).is_some()
            && c.report
                .tasks
                .get(&site.builder)
                .is_some_and(|t| t.stage != Stage::Idle && t.target == target);
        self.templates[me.template].is_kind_of("DOZER")
            && self.allied(me, goal)
            && site.under_construction
            && !Self::effectively_dead(me)
            && !building
    }
    /// InGameUI's ACTIONTYPE_REPAIR_OBJECT: `canRepairObject` (any non-enemy) while no
    /// other dozer is the target's sole healing benefactor.
    pub fn can_player_repair(&self, id: u32, target: u32) -> bool {
        let (Some(me), Some(goal)) = (self.object(id), self.object(target)) else {
            return false;
        };
        self.can_repair_object(me, goal, CommandSource::Player)
            && self.sole_benefactor(target).is_none_or(|h| h == id)
    }
    pub(super) fn resume_construction(&mut self, id: u32, target: u32, source: CommandSource) {
        let Some(o) = self.object(id) else {
            return;
        };
        if o.dozer_idle_since.is_none() {
            return;
        }
        let index = self.index(id).unwrap();
        self.objects[index]
            .as_mut()
            .unwrap()
            .conditions
            .constructing = false;
        if !self.dozer_command_allowed(id, source) {
            return;
        }
        // The special AI command idles only if the primary task is invalid. It does
        // not run the base aiDoCommand or replace its last command source.
        if !self.build_task_current(id) {
            self.build_idle(id);
        }
        if !self.can_resume_construction_from(id, target, source) {
            return;
        }
        self.new_build_task(id, target);
    }
    pub(super) fn cancel_construction(&mut self, player: u32, target: u32) {
        let Some(c) = &self.construction else {
            return;
        };
        let Some(site) = c.report.sites.get(&target) else {
            return;
        };
        let Some(o) = self.object(target) else {
            return;
        };
        if o.actor.player != player || !site.under_construction {
            return;
        }
        let template = o.template;
        // Stock unsigned Money::deposit wraps. Rebuilding holes are outside this
        // construction scope; ordinary cancellation refunds the whole current cost.
        let amount = self.build_cost(player, template);
        let Some(p) = self
            .construction
            .as_mut()
            .unwrap()
            .report
            .players
            .get_mut(&player)
        else {
            return;
        };
        p.money = p.money.wrapping_add(amount);
        if amount > 0 {
            self.academy_income(player);
        }
        self.kill_for_construction_cancel(target);
    }
    fn kill_for_construction_cancel(&mut self, id: u32) {
        let index = self.index(id).unwrap();
        let o = self.objects[index].as_ref().unwrap();
        let Some(maximum) = o.modules.iter().find_map(|m| {
            if let ModuleData::ActiveBody { max_health, .. } = m {
                Some(*max_health)
            } else {
                None
            }
        }) else {
            self.boundary(id, "construction: cancelled site has no ported body");
            return;
        };
        let previous = o.actor.health;
        self.objects[index].as_mut().unwrap().actor.health = 0.0;
        if previous > 0.0 {
            self.objects[index].as_mut().unwrap().actor.death_tick = Some(self.tick);
            // Object::kill uses UNRESISTABLE/NORMAL and m_kill, so armor, damage
            // scaling and the regular fear draw cannot alter this health transition.
            self.on_die(index, None, "NORMAL", previous, previous, maximum);
        }
    }
    pub(super) fn remove_construction_power(&mut self, index: usize) {
        let Some(c) = &mut self.construction else {
            return;
        };
        let o = self.objects[index].as_ref().unwrap();
        if c.report
            .sites
            .get(&o.actor.id)
            .is_some_and(|s| s.under_construction)
        {
            return;
        }
        let Some(player) = c.report.players.get_mut(&o.actor.player) else {
            return;
        };
        let energy = c.specs[o.template].energy;
        if energy > 0 {
            player.production -= energy;
        } else if energy < 0 {
            player.consumption += energy;
        }
        if energy != 0 {
            let (owner, brown_out) = (o.actor.player, player.production < player.consumption);
            self.power_brown_out(owner, brown_out);
        }
    }
    /// `Player::onPowerBrownOutChange` (every energy change): `disableRadar` or
    /// `enableRadar`, then POWERED objects of the player are set or cleared
    /// DISABLED_UNDERPOWERED.
    /// While a Saboteur's sabotage lasts every energy change browns out
    /// (`hasSufficientPower` is false).
    pub(super) fn power_brown_out(&mut self, player: u32, brown_out: bool) {
        let mut brown_out = brown_out;
        if let Some(p) = self
            .construction
            .as_mut()
            .and_then(|c| c.report.players.get_mut(&player))
        {
            brown_out |= p.sabotaged_until != 0;
            p.radar_disabled = brown_out;
        }
        let templates = self.templates.clone();
        let mut changed = vec![];
        for index in 0..self.objects.len() {
            let Some(o) = &self.objects[index] else {
                continue;
            };
            if o.actor.player == player && templates[o.template].is_kind_of("POWERED") {
                if o.underpowered != brown_out {
                    let kind = super::emp::PowerDisable::Underpowered;
                    self.power_disable_sound(index, kind, brown_out);
                }
                self.objects[index].as_mut().unwrap().underpowered = brown_out;
                changed.push(index);
            }
        }
        // setDisabled/clearDisabled(DISABLED_UNDERPOWERED): their disabled edges.
        for index in changed {
            self.sync_disabled_edge(index);
        }
    }
    /// `Player::update`: after its frame a power sabotage ends and the power is
    /// re-evaluated.
    pub(super) fn update_power_sabotage(&mut self) {
        let now = self.tick;
        let Some(c) = self.construction.as_mut() else {
            return;
        };
        let ended: Vec<(u32, bool)> = c
            .report
            .players
            .iter_mut()
            .filter(|(_, p)| p.sabotaged_until != 0 && now > p.sabotaged_until)
            .map(|(&player, p)| {
                p.sabotaged_until = 0;
                (player, !p.sufficient())
            })
            .collect();
        for (player, brown_out) in ended {
            self.power_brown_out(player, brown_out);
        }
    }
}
