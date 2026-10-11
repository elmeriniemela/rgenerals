//! Shared read-only scenario preparation for command-line and graphical hosts.
//! Asset I/O belongs here; the authoritative simulation remains in rsage-sim.
mod definitions;
pub mod templates;

use rsage_assets::{Error, Result, profile::Profile, vfs::VirtualFileSystem};
use rsage_sim::Scenario;
mod world;
use std::sync::Arc;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
pub use world::{ConditionFrame, World};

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

pub struct Prepared {
    pub scenario: Scenario,
    pub initial: World,
    pub fingerprint: String,
    pub templates: Arc<[rsage_sim::objects::ThingTemplate]>,
}

pub fn load(profile: &Path, scenario: &Path) -> Result<Prepared> {
    let profile = Profile::load(profile)?;
    let vfs = VirtualFileSystem::mount(&profile)?;
    load_with_vfs(&vfs, scenario)
}

/// Reuse verified immutable content, but construct a fresh world for every request.
pub fn load_with_vfs(vfs: &VirtualFileSystem, scenario: &Path) -> Result<Prepared> {
    let bytes = fs::read(scenario)?;
    let header: serde_json::Value = serde_json::from_slice(&bytes)?;
    let mut store = templates::Store::new(vfs);
    if header.get("schema_version").and_then(|v| v.as_u64()) == Some(2) {
        let source: rsage_sim::objects::Scenario = serde_json::from_slice(&bytes)?;
        let mut data = vec![];
        for setup in &source.objects {
            if !data
                .iter()
                .any(|t: &rsage_sim::objects::ThingTemplate| t.definitions.unit == setup.unit)
            {
                data.push(store.load_unit(&setup.unit)?.clone());
            }
        }
        let templates: Arc<[_]> = data.into();
        let initial = rsage_sim::objects::World::new(&source, templates.clone(), &vfs.fingerprint)
            .map_err(Error)?;
        // Common host report/playback configuration; production core has no scope flags.
        let scenario = Scenario {
            schema_version: 2,
            scope: "object_world_v1".into(),
            rules: source.rules,
            content_fingerprint: source.content_fingerprint,
            seed: source.seed,
            tick_limit: source.tick_limit,
            actors: source
                .objects
                .iter()
                .map(|o| rsage_sim::ActorSetup {
                    id: o.id,
                    player: o.player,
                    unit: o.unit.clone(),
                })
                .collect(),
            positions: Some(
                source
                    .objects
                    .iter()
                    .map(|o| rsage_sim::geometry::Placement {
                        actor: o.id,
                        position: o.position,
                    })
                    .collect(),
            ),
            commands: source.commands,
            assertions: source.assertions,
        };
        return Ok(Prepared {
            scenario,
            initial: initial.into(),
            fingerprint: vfs.fingerprint.clone(),
            templates,
        });
    }
    let scenario: Scenario = serde_json::from_slice(&bytes)?;
    let template = store
        .load_projection(
            "AmericaInfantryRanger",
            "data/ini/object/americainfantry.ini",
            scenario.scope == rsage_sim::RANGE_SCOPE,
        )?
        .clone();
    let initial = rsage_sim::World::new(&scenario, template.definitions.clone(), &vfs.fingerprint)
        .map_err(Error)?;
    Ok(Prepared {
        scenario,
        initial: initial.into(),
        fingerprint: vfs.fingerprint.clone(),
        templates: vec![template].into(),
    })
}
