//! Shared read-only scenario preparation for command-line and graphical hosts.
//! Asset I/O belongs here; the authoritative simulation remains in rsage-sim.
mod definitions;

use rsage_assets::{Error, Result, profile::Profile, vfs::VirtualFileSystem};
use rsage_sim::{Scenario, World};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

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
}

pub fn load(profile: &Path, scenario: &Path) -> Result<Prepared> {
    let profile = Profile::load(profile)?;
    let vfs = VirtualFileSystem::mount(&profile)?;
    load_with_vfs(&vfs, scenario)
}

/// Reuse verified immutable content, but construct a fresh world for every request.
pub fn load_with_vfs(vfs: &VirtualFileSystem, scenario: &Path) -> Result<Prepared> {
    let scenario: Scenario = serde_json::from_slice(&fs::read(scenario)?)?;
    let definitions = definitions::load(vfs, scenario.scope == rsage_sim::RANGE_SCOPE)?;
    let initial = World::new(&scenario, definitions, &vfs.fingerprint).map_err(Error)?;
    Ok(Prepared {
        scenario,
        initial,
        fingerprint: vfs.fingerprint.clone(),
    })
}
