//! Shared read-only scenario preparation for command-line and graphical hosts.
//! Asset I/O belongs here; the authoritative simulation remains in rsage-sim.
mod definitions;

use rsage_assets::{Error, Result, profile::Profile, vfs::VirtualFileSystem};
use rsage_sim::{Scenario, World};
use std::{fs, path::Path};

pub struct Prepared {
    pub scenario: Scenario,
    pub initial: World,
    pub fingerprint: String,
}

pub fn load(profile: &Path, scenario: &Path) -> Result<Prepared> {
    let profile = Profile::load(profile)?;
    let vfs = VirtualFileSystem::mount(&profile)?;
    let scenario: Scenario = serde_json::from_slice(&fs::read(scenario)?)?;
    let definitions = definitions::load(&vfs, scenario.scope == rsage_sim::RANGE_SCOPE)?;
    let initial = World::new(&scenario, definitions, &vfs.fingerprint).map_err(Error)?;
    Ok(Prepared {
        scenario,
        initial,
        fingerprint: vfs.fingerprint,
    })
}
