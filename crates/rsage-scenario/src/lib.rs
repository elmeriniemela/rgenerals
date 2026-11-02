//! Shared read-only scenario preparation for command-line and graphical hosts.
//! Asset I/O belongs here; the authoritative simulation remains in rsage-sim.
mod construction;
pub mod controller;
mod definitions;
pub mod expect;
pub mod factory;
pub mod map_objects;
pub mod ocl;
pub mod pathfinding;
pub mod templates;
pub mod terrain;

use rsage_assets::{Error, Result, profile::Profile, vfs::VirtualFileSystem};
use rsage_sim::Scenario;
mod world;
use std::sync::Arc;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
pub use world::{AiView, ConditionFrame, World};

/// Host-local, read-only mounts. Verify each profile once per bounded batch.
/// Installation files must remain unchanged for the lifetime of the session.
#[derive(Default)]
pub struct Session {
    mounts: BTreeMap<PathBuf, VirtualFileSystem>,
}
impl Session {
    pub fn mount(&mut self, profile: &Path) -> Result<&VirtualFileSystem> {
        let path = fs::canonicalize(profile)?;
        if !self.mounts.contains_key(&path) {
            let vfs = VirtualFileSystem::mount(&Profile::load(&path)?)?;
            self.mounts.insert(path.clone(), vfs);
        }
        Ok(&self.mounts[&path])
    }
}

/// Objects created during play that headless presentation acceptance must see.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Presented {
    pub unit: String,
    pub ids: Vec<u32>,
}

pub struct Prepared {
    pub scenario: Scenario,
    pub initial: World,
    pub fingerprint: String,
    pub templates: Arc<[rsage_sim::objects::ThingTemplate]>,
    /// Logical terrain map; scenarios without one are headless-only.
    pub map: Option<String>,
    /// What the user should watch for in the viewer.
    pub review: String,
    pub expect: Vec<expect::Expectation>,
    pub presented: Vec<Presented>,
    /// Objects spawned from the map's ObjectsList (they take the first object IDs).
    pub map_objects: u32,
}

/// The product template of a recorded MSG_QUEUE_UNIT_CREATE.
fn queued_unit(m: &rsage_sim::objects::MessageRecord) -> Option<String> {
    match &m.message {
        rsage_sim::objects::Message::QueueUnitCreate { unit, .. } => Some(unit.clone()),
        _ => None,
    }
}

pub fn load(profile: &Path, scenario: &Path) -> Result<Prepared> {
    let profile = Profile::load(profile)?;
    let vfs = VirtualFileSystem::mount(&profile)?;
    load_with_vfs(&vfs, scenario)
}

/// Reuse verified immutable content, but construct a fresh world for every request.
pub fn load_with_vfs(vfs: &VirtualFileSystem, scenario: &Path) -> Result<Prepared> {
    let bytes = fs::read(scenario)?;
    let mut header: serde_json::Value = serde_json::from_slice(&bytes)?;
    // Host-level review fields; the simulation scenario never sees them.
    let review = match header.as_object_mut().and_then(|o| o.remove("review")) {
        Some(v) => serde_json::from_value(v)?,
        None => String::new(),
    };
    let expectations: Vec<expect::Expectation> =
        match header.as_object_mut().and_then(|o| o.remove("expect")) {
            Some(v) => serde_json::from_value(v)?,
            None => vec![],
        };
    let controller_configs: Vec<controller::Config> =
        match header.as_object_mut().and_then(|o| o.remove("controllers")) {
            Some(v) => serde_json::from_value(v)?,
            None => vec![],
        };
    let presented: Vec<Presented> = match header.as_object_mut().and_then(|o| o.remove("presented"))
    {
        Some(v) => serde_json::from_value(v)?,
        None => vec![],
    };
    let mut ids = std::collections::BTreeSet::new();
    for group in &presented {
        if group.unit.is_empty()
            || group.ids.is_empty()
            || group.ids.iter().any(|&id| id == 0 || !ids.insert(id))
        {
            return Err(Error(
                "presented requires a unit and unique positive object IDs".into(),
            ));
        }
    }
    let mut store = templates::Store::new(vfs)?;
    if header.get("schema_version").and_then(|v| v.as_u64()) == Some(2) {
        let mut source: rsage_sim::objects::Scenario = serde_json::from_value(header)?;
        // One world: every ported system runs wherever it applies. Only the
        // diagnostic force/locomotor probes run without the shared movement world.
        let movement = source.terrain.is_some()
            && source.forces.is_empty()
            && source.locomotor_probes.is_empty();
        if movement && source.construction.is_none() {
            // Scenario players without an explicit setup start with no money.
            let mut players: Vec<u32> = source
                .objects
                .iter()
                .map(|o| o.player)
                .filter(|&p| p < rsage_sim::objects::MAP_PLAYER_BASE)
                .collect();
            players.sort();
            players.dedup();
            source.construction = Some(rsage_sim::construction::Setup {
                players: players
                    .into_iter()
                    .map(|player| rsage_sim::construction::PlayerSetup { player, money: 0 })
                    .collect(),
                shroud_disabled: true,
            });
        }
        let mut map_notes = vec![];
        let controller_units: Vec<String> = controller_configs
            .iter()
            .map(|c| match c {
                controller::Config::Rush(r) => r.unit.clone(),
            })
            .collect();
        let mut map_count = 0;
        if source.map_objects {
            let setup = source
                .terrain
                .as_ref()
                .ok_or_else(|| Error("map objects require terrain".into()))?;
            let logical = terrain::load(vfs, &setup.map, setup.active_boundary)?;
            let spawn = map_objects::spawn(vfs, &setup.map, &logical, &store)?;
            map_notes = spawn.notes;
            map_count = spawn.setups.len() as u32;
            let own = std::mem::take(&mut source.objects);
            source.objects = spawn.setups;
            source.objects.extend(own);
        }
        let mut data: Vec<rsage_sim::objects::ThingTemplate> = vec![];
        let mut lists = std::collections::BTreeMap::new();
        let mut wanted: Vec<String> = source.objects.iter().map(|o| o.unit.clone()).collect();
        wanted.extend(controller_units);
        wanted.extend(source.messages.iter().filter_map(|m| match &m.message {
            rsage_sim::objects::Message::DozerConstruct { unit, .. } => Some(unit.clone()),
            _ => queued_unit(m),
        }));
        while let Some(name) = wanted.pop() {
            if data.iter().any(|t| t.name == name) {
                continue;
            }
            let template = store.load_unit(&name)?.clone();
            // A projectile weapon's shell is created when it fires.
            wanted.extend(
                template
                    .definitions
                    .iter()
                    .flat_map(|d| (0..3).filter_map(|slot| d.slot(slot)?.projectile))
                    .map(|p| p.template),
            );
            // Death effects create objects from their lists.
            for module in &template.modules {
                let names: Vec<&String> = match &module.data {
                    rsage_sim::objects::ModuleData::SlowDeath { data, .. } => {
                        let mut names: Vec<&String> = data.ocl.iter().flatten().collect();
                        if let Some(h) = &data.heli {
                            names.extend(
                                [&h.ocl_blade, &h.ocl_hit_ground, &h.ocl_final]
                                    .into_iter()
                                    .flatten(),
                            );
                            wanted.extend(h.final_rubble.iter().cloned());
                        }
                        names
                    }
                    rsage_sim::objects::ModuleData::CreateObjectDie { ocl, .. } => vec![ocl],
                    _ => vec![],
                };
                for name in names {
                    if let Some(list) = ocl::load(&store.catalog, name)? {
                        wanted.extend(ocl::templates(&list));
                        lists.insert(name.clone(), list);
                    }
                }
            }
            // BuildVariations are chosen at creation; missing ones keep the original.
            wanted.extend(
                template
                    .build_variations
                    .iter()
                    .filter(|v| store.contains(v))
                    .cloned(),
            );
            data.push(template);
        }
        for template in &mut data {
            for m in &mut template.modules {
                if let rsage_sim::objects::ModuleData::Transport { data, .. } = &mut m.data {
                    // Garrisons burst from their center and use garrison points.
                    if let Some(g) = &mut data.garrison {
                        g.points = store.garrison_points(vfs, &template.name)?;
                    } else {
                        (data.exit_bones, data.fire_points) =
                            store.exit_bones(vfs, &template.name, data.exit_paths)?;
                    }
                }
            }
        }
        data.sort_by(|a, b| a.name.cmp(&b.name));
        let templates: Arc<[_]> = data.into();
        let terrain = source
            .terrain
            .as_ref()
            .map(|s| terrain::load(vfs, &s.map, s.active_boundary).map(Arc::new))
            .transpose()?;
        let mut initial = rsage_sim::objects::World::with_terrain(
            &source,
            templates.clone(),
            &vfs.fingerprint,
            terrain.clone(),
        )
        .map_err(Error)?;
        // Map objects are the first created objects, in spawn order.
        let ids: Vec<u32> = initial.objects().map(|o| o.actor.id).collect();
        for (id, notes) in ids.iter().zip(&map_notes) {
            for note in notes {
                initial.record_boundary(*id, note);
            }
        }
        if source.terrain.is_some() {
            let geometries = templates
                .iter()
                .map(|t| store.geometry(&t.name))
                .collect::<Result<Vec<_>>>()?;
            initial
                .enable_partition(store.partition_cell_size(), &geometries)
                .map_err(Error)?;
            let physics = templates
                .iter()
                .map(|t| store.physics(&t.name))
                .collect::<Result<Vec<_>>>()?;
            if source.forces.iter().any(|f| f.tick >= source.tick_limit) {
                return Err(Error("force tick exceeds scenario limit".into()));
            }
            initial
                .enable_physics(&physics, &source.forces)
                .map_err(Error)?;
            if !source.locomotor_probes.is_empty() {
                if source
                    .locomotor_probes
                    .iter()
                    .any(|p| p.tick >= source.tick_limit)
                {
                    return Err(Error("locomotor probe tick exceeds scenario limit".into()));
                }
                let mut locomotors = vec![None; templates.len()];
                for p in &source.locomotor_probes {
                    let o = initial
                        .object(p.object)
                        .ok_or_else(|| Error("missing locomotor probe object".into()))?;
                    locomotors[o.template] =
                        Some(store.ground_locomotor(&templates[o.template].name)?);
                }
                initial
                    .enable_locomotor_probes(&locomotors, &source.locomotor_probes)
                    .map_err(Error)?;
            }
            if movement && let Some(setup) = &source.terrain {
                let grid = pathfinding::with_terrain(vfs, &setup.map, terrain.clone().unwrap())?;
                let specs = templates
                    .iter()
                    .map(|t| store.move_spec(&t.name))
                    .collect::<Result<Vec<_>>>()?;
                let heights = templates
                    .iter()
                    .map(|t| store.geometry_heights(&t.name))
                    .collect::<Result<Vec<_>>>()?;
                initial
                    .set_group_config(store.group_config())
                    .map_err(Error)?;
                initial
                    .enable_movement(&specs, &heights, &grid)
                    .map_err(Error)?;
            }
        } else if !source.forces.is_empty() || !source.locomotor_probes.is_empty() {
            return Err(Error(
                "diagnostic force inputs require logical terrain".into(),
            ));
        }
        if let Some(setup) = &source.construction {
            let specs = templates
                .iter()
                .map(|t| store.construction_spec(&t.name))
                .collect::<Result<Vec<_>>>()?;
            let terrain_setup = source
                .terrain
                .as_ref()
                .ok_or_else(|| Error("construction requires terrain".into()))?;
            let (restricted, width, border) = store.construction_tiles(vfs, &terrain_setup.map)?;
            initial
                .enable_construction(
                    setup,
                    specs,
                    store.construction_rules()?,
                    restricted,
                    width,
                    border,
                )
                .map_err(Error)?;
        }
        if movement {
            let docks = templates
                .iter()
                .map(|t| store.dock_spec(vfs, t))
                .collect::<Result<Vec<_>>>()?;
            let trucks = templates
                .iter()
                .map(|t| store.truck_spec(&t.name))
                .collect::<Result<Vec<_>>>()?;
            initial
                .enable_supply(&docks, &trucks, store.supply_box_value())
                .map_err(Error)?;
        }
        initial
            .enable_veterancy(store.veterancy_rules()?)
            .map_err(Error)?;
        if !lists.is_empty() {
            initial.enable_effects(lists).map_err(Error)?;
        }
        // Collision bounds serve projectiles and units entering transports.
        let transports = templates.iter().any(|t| {
            t.modules
                .iter()
                .any(|m| matches!(m.data, rsage_sim::objects::ModuleData::Transport { .. }))
        });
        if templates.iter().any(|t| {
            t.definitions.as_ref().is_some_and(|d| {
                (0..3).any(|slot| d.slot(slot).is_some_and(|w| w.projectile.is_some()))
            })
        }) || (transports && movement)
        {
            if !movement {
                return Err(Error("projectile weapons require ground movement".into()));
            }
            let specs = templates
                .iter()
                .map(|t| store.projectile_spec(vfs, t))
                .collect::<Result<Vec<_>>>()?;
            initial.enable_projectiles(specs).map_err(Error)?;
        }
        initial
            .enable_upgrades(store.upgrade_templates())
            .map_err(Error)?;
        if movement {
            let specs = templates
                .iter()
                .map(|t| store.production_spec(vfs, &t.name))
                .collect::<Result<Vec<_>>>()?;
            initial
                .enable_production(specs, store.rally_surfaces()?)
                .map_err(Error)?;
        }
        // Common host report/playback configuration; production core has no scope flags.
        let scenario = Scenario {
            schema_version: 2,
            scope: "object_world_v1".into(),
            rules: source.rules,
            content_fingerprint: source.content_fingerprint,
            seed: source.seed,
            tick_limit: source.tick_limit,
            // Identities come from the created world (setup or allocateObjectID).
            actors: initial
                .objects()
                .zip(&source.objects)
                .map(|(o, setup)| rsage_sim::ActorSetup {
                    id: o.actor.id,
                    player: o.actor.player,
                    unit: setup.unit.clone(),
                })
                .collect(),
            positions: Some(
                initial
                    .objects()
                    .map(|o| rsage_sim::geometry::Placement {
                        actor: o.actor.id,
                        position: o.position,
                    })
                    .collect(),
            ),
            // Object worlds record original GameMessages instead (World::messages).
            commands: vec![],
            assertions: source.assertions,
        };
        let mut initial: World = initial.into();
        let controllers: Vec<controller::Controller> = controller_configs
            .into_iter()
            .map(controller::Controller::new)
            .collect();
        for c in &controllers {
            c.validate(initial.core().unwrap()).map_err(Error)?;
        }
        initial.set_controllers(controllers);
        expect::validate(&expectations, &initial, scenario.tick_limit)?;
        return Ok(Prepared {
            scenario,
            initial,
            fingerprint: vfs.fingerprint.clone(),
            templates,
            map: source.terrain.map(|t| t.map),
            review,
            expect: expectations,
            presented,
            map_objects: map_count,
        });
    }
    if !expectations.is_empty() || !controller_configs.is_empty() || !presented.is_empty() {
        return Err(Error(
            "expectations, presented and controllers require a schema-2 object world".into(),
        ));
    }
    let scenario: Scenario = serde_json::from_value(header)?;
    let definitions = store.probe_definitions(
        "AmericaInfantryRanger",
        scenario.scope == rsage_sim::RANGE_SCOPE,
    )?;
    let mut template = store.load_unit("AmericaInfantryRanger")?.clone();
    template.definitions = Some(definitions.clone());
    let initial = rsage_sim::World::new(&scenario, definitions, &vfs.fingerprint).map_err(Error)?;
    Ok(Prepared {
        scenario,
        initial: initial.into(),
        fingerprint: vfs.fingerprint.clone(),
        templates: vec![template].into(),
        map: None,
        review,
        expect: vec![],
        presented: vec![],
        map_objects: 0,
    })
}

/// Headless ThingFactory coverage: every stock template created in one world.
#[derive(serde::Serialize)]
pub struct FactoryReport {
    pub templates: usize,
    pub objects: usize,
    pub failures: Vec<(String, String)>,
    /// Module name -> [ported, stub] instance counts (helpers included).
    pub modules: BTreeMap<String, [usize; 2]>,
    pub update_modules: usize,
    pub frames: u32,
    pub stub_updates: u64,
    pub checksum: u32,
}
pub fn factory_report(vfs: &VirtualFileSystem, frames: u32) -> Result<FactoryReport> {
    use rsage_sim::objects::{AimInputs, ModuleData, Scenario as Objects, Setup, World as Core};
    let mut store = templates::Store::new(vfs)?;
    let names: Vec<String> = store.names().map(str::to_owned).collect();
    let mut templates = vec![];
    let mut failures = vec![];
    for name in &names {
        match store.load_unit(name) {
            Ok(t) => templates.push(t.clone()),
            Err(e) => failures.push((name.clone(), e.0)),
        }
    }
    let setups = templates
        .iter()
        .map(|t| Setup {
            angle: 0.0,
            id: None,
            player: 1,
            unit: t.name.clone(),
            position: [0.0; 3],
            aim_inputs: AimInputs {
                relative_angle: 0.0,
                aim_delta: 0.0,
                preventing_aim: false,
            },
            module_tags: None,
        })
        .collect();
    let scenario = Objects {
        schema_version: 2,
        rules: rsage_sim::RULES.into(),
        content_fingerprint: vfs.fingerprint.clone(),
        seed: 1,
        tick_limit: frames.max(1),
        objects: setups,
        ..Default::default()
    };
    let count = templates.len();
    let mut world = Core::new(&scenario, templates.into(), &vfs.fingerprint).map_err(Error)?;
    let mut modules: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for o in world.objects() {
        for m in &o.modules {
            let (name, ported) = match m {
                ModuleData::Stub { name, .. } => (name.as_str(), false),
                ModuleData::ActiveBody { .. } => ("ActiveBody", true),
                ModuleData::AiUpdate {
                    dozer_bored_frames: Some(_),
                    ..
                } => ("DozerAIUpdate", true),
                ModuleData::AiUpdate { .. } => ("AIUpdateInterface", true),
                ModuleData::SlowDeath { .. } => ("SlowDeathBehavior", true),
                ModuleData::DestroyDie { .. } => ("DestroyDie", true),
                ModuleData::CrateDie { .. } => ("CreateCrateDie", true),
                ModuleData::CreateObjectDie { .. } => ("CreateObjectDie", true),
                ModuleData::Upgrade { effect, .. } => match effect {
                    rsage_sim::upgrade::Effect::MaxHealth { .. } => ("MaxHealthUpgrade", true),
                    rsage_sim::upgrade::Effect::ExperienceScalar { .. } => {
                        ("ExperienceScalarUpgrade", true)
                    }
                    rsage_sim::upgrade::Effect::Unported { name } => (name.as_str(), false),
                },
                ModuleData::UnportedDie { name, .. } => (name.as_str(), false),
                ModuleData::DiagnosticSleep { .. } => ("DiagnosticSleep", true),
                ModuleData::Projectile { .. } => ("DumbProjectileBehavior", true),
                ModuleData::Missile { .. } => ("MissileAIUpdate", true),
                ModuleData::AutoHeal { .. } => ("AutoHealBehavior", true),
                ModuleData::Transport { .. } => ("TransportContain", true),
                ModuleData::InstantDeath { .. } => ("InstantDeathBehavior", true),
            };
            modules.entry(name.into()).or_default()[usize::from(!ported)] += 1;
        }
    }
    for _ in 0..frames {
        world.step(|_| {});
    }
    Ok(FactoryReport {
        templates: count,
        objects: world.objects().count(),
        failures,
        modules,
        update_modules: world.module_refs().len(),
        frames,
        stub_updates: world.stub_updates(),
        checksum: world.checksum(),
    })
}
