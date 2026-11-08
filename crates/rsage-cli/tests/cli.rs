use std::process::Command;

#[test]
fn unsupported_commands_are_not_reported_as_successful() {
    let output = Command::new(env!("CARGO_BIN_EXE_rsage"))
        .args(["sim", "teleport"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn synthetic_scenario_cli_runs_and_reports_failure_codes() {
    // Constructed diagnostic definitions, not extracted proprietary fixtures.
    use rsage_assets::profile;
    use std::fs;
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../target/test-probe/{}", std::process::id()));
    let zh = base.join("zh");
    let generals = base.join("generals");
    fs::create_dir_all(zh.join("Data/INI/Object")).unwrap();
    fs::create_dir_all(&generals).unwrap();
    fs::write(zh.join("Data/INI/Object/AmericaInfantry.ini"), "Object AmericaInfantryRanger\n KindOf = SELECTABLE CAN_ATTACK INFANTRY\n Draw = W3DModelDraw Test\n DefaultConditionState\n Model = Test\n End\n End\n Prerequisites\n Object = Test\n End\n Body = ActiveBody Test\n MaxHealth = 10\n InitialHealth = 10\n End\n WeaponSet\n Conditions = None\n Weapon = PRIMARY TestGun\n End\n ArmorSet\n Conditions = None\n Armor = TestArmor\n End\n Behavior = AIUpdateInterface Test\n End\nEnd\n").unwrap();
    fs::write(zh.join("Data/INI/Weapon.ini"), "Weapon TestGun\n PrimaryDamage = 4\n DamageType = SMALL_ARMS\n DelayBetweenShots = 1\n ClipSize = 2\n ClipReloadTime = 100\nEnd\n").unwrap();
    fs::write(
        zh.join("Data/INI/Armor.ini"),
        "Armor TestArmor\n Armor = Default 50%\n Armor = SMALL_ARMS 100%\nEnd\n",
    )
    .unwrap();
    let audit = profile::audit(&generals, &zh, "synthetic".into()).unwrap();
    let profile_path = base.join("profile.json");
    fs::write(&profile_path, serde_json::to_vec(&audit.profile).unwrap()).unwrap();
    let scenario_path = base.join("scenario.json");
    let mut scenario = serde_json::json!({
        "schema_version": 2, "rules": rsage_sim::RULES,
        "content_fingerprint": audit.fingerprint, "seed": 7, "tick_limit": 10,
        "objects": [{"id": 1, "player": 1, "unit": "AmericaInfantryRanger",
            "position": [0,0,0], "aim_inputs": {"relative_angle": 0, "aim_delta": 0,
            "preventing_aim": false}, "module_tags": null}],
        "messages": [
            {"tick": 0, "player": 1, "message": {"type": "create_selected_group", "new_group": true, "objects": [1]}},
            {"tick": 0, "player": 1, "message": {"type": "do_move_to", "position": [100,0,0]}}
        ]
    });
    let invoke = || {
        Command::new(env!("CARGO_BIN_EXE_rsage"))
            .args(["--json", "sim", "run", "--profile"])
            .arg(&profile_path)
            .arg(&scenario_path)
            .output()
            .unwrap()
    };
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let baseline = invoke();
    assert!(
        baseline.status.success(),
        "{}",
        String::from_utf8_lossy(&baseline.stderr)
    );
    let baseline: serde_json::Value = serde_json::from_slice(&baseline.stdout).unwrap();
    assert_eq!(baseline["ticks"], 10);
    assert!(baseline["checksum"].is_u64());
    // Text output with boundary notes.
    let text = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rsage"))
            .args(["sim", "run", "--profile"])
            .arg(&profile_path)
            .arg(&scenario_path)
            .args(flags)
            .output()
            .unwrap()
    };
    let notes = text(&["--notes"]);
    assert!(notes.status.success());
    let notes = String::from_utf8_lossy(&notes.stdout);
    assert!(notes.contains("NOTE tick 0 object 1:"));
    scenario["presented"] = serde_json::json!([{"unit": "AmericaInfantryRanger", "ids": [1]}]);
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    assert!(invoke().status.success());
    for ids in [
        serde_json::json!([]),
        serde_json::json!([0]),
        serde_json::json!([1, 1]),
    ] {
        scenario["presented"][0]["ids"] = ids;
        fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
        assert_eq!(invoke().status.code(), Some(2));
    }
    scenario.as_object_mut().unwrap().remove("presented");
    scenario["content_fingerprint"] = "mismatch".into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    assert_eq!(invoke().status.code(), Some(2));
    scenario["schema_version"] = 1.into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    assert_eq!(invoke().status.code(), Some(2));
    fs::remove_dir_all(base).unwrap();
}
