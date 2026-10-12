use rsage_assets::{
    ini,
    profile::{Profile, Root},
    vfs::VirtualFileSystem,
};
use std::path::{Path, PathBuf};

/// Local content profile from RSAGE_PROFILE (relative to the repository root);
/// `None` skips installed-content tests.
fn profile() -> Option<PathBuf> {
    let path = std::env::var_os("RSAGE_PROFILE");
    if path.is_none() {
        eprintln!("skipped: set RSAGE_PROFILE to run installed-content tests");
    }
    Some(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path?),
    )
}

#[test]
fn supplied_installation_indexes_and_lexes_original_ini() {
    let Some(profile_path) = profile() else {
        return;
    };
    let profile = Profile::load(&profile_path).unwrap();
    let vfs = VirtualFileSystem::mount(&profile).unwrap();
    let data = vfs.read("DATA\\INI\\GameData.INI").unwrap();
    // Original lookups ignore case and slash direction.
    assert_eq!(data, vfs.read("Data/INI/GameData.ini").unwrap());
    assert_eq!(
        vfs.source("Data/INI/GameData.ini").unwrap().root,
        Root::ZeroHour
    );
    let lines = ini::lines(&data, "Data/INI/GameData.ini").unwrap();
    assert!(
        lines
            .iter()
            .any(|line| ini::Tokens::new(&line.text).next() == Some("GameData"))
    );
    assert!(
        lines
            .iter()
            .any(|line| ini::Tokens::new(&line.text).next() == Some("ShellMapName"))
    );
    let paths = vfs.ini_load_order("Data/INI").unwrap();
    let mut line_count = 0;
    for path in &paths {
        line_count += ini::lines(&vfs.read(path).unwrap(), path).unwrap().len();
    }
    let files = vfs.list("").unwrap();
    let fallback = files
        .iter()
        .find(|f| f.winner.root == Root::Generals && f.winner.size > 0 && f.winner.size < 1024)
        .expect("base-game fallback content");
    assert_eq!(
        vfs.read(&fallback.path).unwrap().len() as u64,
        fallback.winner.size
    );
    println!(
        "{} effective files; {} INIs / {} processed lines; base fallback {}",
        files.len(),
        paths.len(),
        line_count,
        fallback.path
    );
}

/// Source-derived local integration: every stock INI loads through the generated
/// original tables; spot values use the original parse conversions.
#[test]
fn supplied_installation_loads_all_stock_definitions() {
    use rsage_assets::data::{Catalog, Things, Value, table};
    let Some(profile_path) = profile() else {
        return;
    };
    let vfs = VirtualFileSystem::mount(&Profile::load(&profile_path).unwrap()).unwrap();
    let catalog = Catalog::load(&vfs).unwrap();
    let things = Things::build(&catalog).unwrap();
    let report = &catalog.report;
    assert!(
        report.missing_files.is_empty(),
        "{:?}",
        report.missing_files
    );
    for kind in rsage_assets::data::catalog::GAMEPLAY_BLOCKS {
        assert!(
            report.blocks.get(kind).copied().unwrap_or(0) > 0,
            "no {kind} blocks"
        );
    }
    let field = |kind: &str, name: &str, token: &str| -> Value {
        let blocks = catalog.definitions(kind, name);
        assert_eq!(blocks.len(), 1, "{kind} {name}");
        blocks[0]
            .fields
            .iter()
            .find(|e| e.token == token)
            .unwrap()
            .value
            .clone()
    };
    let frames = |ms: i32| (ms as f32 * (30.0_f32 / 1000.0)).ceil() as i32;
    // unit, MaxHealth, primary weapon, damage, range, delay ms, armor, locomotor, speed
    for (unit, health, weapon, damage, range, delay, armor, loco, speed) in [
        (
            "AmericaInfantryRanger",
            180.0,
            "RangerAdvancedCombatRifle",
            5.0,
            100.0,
            100,
            "HumanArmor",
            "BasicHumanLocomotor",
            20.0,
        ),
        (
            "AmericaTankCrusader",
            480.0,
            "CrusaderTankGun",
            60.0,
            150.0,
            2000,
            "TankArmor",
            "CrusaderLocomotor",
            30.0,
        ),
        (
            "ChinaTankBattleMaster",
            400.0,
            "BattleMasterTankGun",
            60.0,
            150.0,
            2000,
            "TankArmor",
            "BattleMasterLocomotor",
            25.0,
        ),
        (
            "GLAInfantryRebel",
            120.0,
            "GLARebelMachineGun",
            5.0,
            100.0,
            100,
            "HumanArmor",
            "BasicHumanLocomotor",
            20.0,
        ),
        (
            "GLATankScorpion",
            370.0,
            "ScorpionTankGun",
            20.0,
            150.0,
            1000,
            "TankArmor",
            "ScorpionLocomotor",
            40.0,
        ),
    ] {
        let t = things.get(unit).unwrap();
        let body: Vec<_> = t
            .behaviors
            .iter()
            .filter(|m| m.interfaces & table::MODULEINTERFACE_BODY != 0)
            .collect();
        assert_eq!(body.len(), 1, "{unit}");
        let max = body[0]
            .module
            .fields
            .iter()
            .find(|e| e.token == "MaxHealth")
            .unwrap();
        assert_eq!(max.value.real(), Some(health), "{unit}");
        let none = |set: &&Vec<rsage_assets::data::Entry>| {
            set.iter().any(|e| matches!(&e.value, Value::Flags(f) if e.token == "Conditions" && f == &["None"]))
        };
        let weapons = t.weapon_sets.iter().find(none).unwrap();
        assert!(
            weapons
                .iter()
                .any(|e| matches!(&e.value, Value::Slot(0, w) if w == weapon)),
            "{unit}"
        );
        let armors = t.armor_sets.iter().find(none).unwrap();
        assert!(
            armors
                .iter()
                .any(|e| matches!(&e.value, Value::Str(a) if a == armor)),
            "{unit}"
        );
        assert_eq!(t.locomotors[0], ["SET_NORMAL", loco], "{unit}");
        assert_eq!(
            field("Weapon", weapon, "PrimaryDamage").real(),
            Some(damage)
        );
        assert_eq!(field("Weapon", weapon, "AttackRange").real(), Some(range));
        assert!(
            matches!(field("Weapon", weapon, "DelayBetweenShots"), Value::Ints(v) if v == [frames(delay), frames(delay)])
        );
        assert_eq!(
            field("Locomotor", loco, "Speed").real(),
            Some(speed * (1.0_f32 / 30.0))
        );
    }
    let tank_armor = &catalog.definitions("Armor", "TankArmor")[0].fields;
    assert!(
        tank_armor
            .iter()
            .any(|e| matches!(&e.value, Value::Keyed(d, c) if d == "SMALL_ARMS" && *c == 0.25))
    );
    assert!(matches!(
        field("Weapon", "GLARebelMachineGun", "ClipReloadTime"),
        Value::UInt(21)
    ));
    println!(
        "{} files, {} blocks, {} thing templates; generated tables {}",
        report.files.len(),
        catalog.blocks.len(),
        things.templates.len(),
        report.source_sha256
    );
}
