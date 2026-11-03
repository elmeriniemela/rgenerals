//! Stock script decoding: SkirmishScripts.scb through the original readers, and the
//! generated templates against the reference source. Skips without RSAGE_PROFILE or
//! the reference source.
use rsage_assets::map::scripts::{self, ACTIONS, CONDITIONS};
use rsage_assets::{profile::Profile, vfs::VirtualFileSystem};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn generated_templates_match_the_reference_source() {
    let engine = root().join("assets/CnC_Generals_Zero_Hour/GeneralsMD/Code/GameEngine");
    let (Ok(header), Ok(init)) = (
        std::fs::read(engine.join("Include/GameLogic/Scripts.h")),
        std::fs::read(engine.join("Source/GameLogic/ScriptEngine/ScriptEngine.cpp")),
    ) else {
        eprintln!("skipped: reference source not present");
        return;
    };
    let digest = Sha256::new()
        .chain_update(header)
        .chain_update(init)
        .finalize();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        hex,
        scripts::SOURCE_SHA256,
        "run python3 tools/reference/script_tables.py"
    );
    assert_eq!((CONDITIONS.len(), ACTIONS.len()), (109, 344));
}

#[test]
fn stock_skirmish_scripts_decode_with_every_call_valid() {
    let Some(path) = std::env::var_os("RSAGE_PROFILE") else {
        eprintln!("skipped: set RSAGE_PROFILE to run installed-content tests");
        return;
    };
    let vfs = VirtualFileSystem::mount(&Profile::load(&root().join(path)).unwrap()).unwrap();
    let file = scripts::decode(&vfs.read("data/scripts/skirmishscripts.scb").unwrap()).unwrap();
    let report = scripts::Report::new(&file);
    // Every stored name and parameter count matches the generated templates.
    assert_eq!(report.invalid, 0);
    assert_eq!(file.players.len(), file.lists.len());
    assert_eq!(file.players[1], "SkirmishAmerica");
    let usa = &report.players[1];
    assert_eq!((usa.scripts, usa.groups), (323, 32));
    assert!(usa.actions.contains(&("SKIRMISH_BUILD_BUILDING", 35)));
    assert!(usa.conditions.contains(&("START_POSITION_IS", 24)));
    assert_eq!((report.conditions.len(), report.actions.len()), (33, 56));
    assert_eq!(file.teams.len(), 1340);
    // OBJECT_TYPE parameters name stock templates, e.g. the USA build list.
    let list = &file.lists[1];
    let build = scripts::index(ACTIONS, "SKIRMISH_BUILD_BUILDING");
    let built: Vec<&str> = list
        .scripts
        .iter()
        .chain(list.groups.iter().flat_map(|g| &g.scripts))
        .flat_map(|s| s.actions.iter().chain(&s.false_actions))
        .filter(|a| a.kind == build)
        .map(|a| a.parameters[0].string.as_str())
        .collect();
    assert!(built.contains(&"AmericaPowerPlant"), "{built:?}");
}
