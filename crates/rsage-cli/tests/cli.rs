use std::process::Command;

#[test]
fn compatibility_json_is_machine_readable_and_timings_do_not_change_it() {
    let exe = env!("CARGO_BIN_EXE_rsage");
    let plain = Command::new(exe)
        .args(["--json", "compat", "verify"])
        .output()
        .unwrap();
    let timed = Command::new(exe)
        .args(["--json", "--timings", "compat", "verify"])
        .output()
        .unwrap();
    assert!(plain.status.success());
    assert!(timed.status.success());
    assert_eq!(plain.stdout, timed.stdout);
    let report: serde_json::Value = serde_json::from_slice(&plain.stdout).unwrap();
    assert_eq!(report["checks"], 1780);
    assert_eq!(report["failures"], serde_json::json!([]));
    let timing: serde_json::Value = serde_json::from_slice(&timed.stderr).unwrap();
    assert_eq!(timing["phase"], "compat.verify");
    assert!(plain.stderr.is_empty());
}

#[test]
fn unsupported_commands_are_not_reported_as_successful() {
    let output = Command::new(env!("CARGO_BIN_EXE_rsage"))
        .args(["sim", "teleport"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn synthetic_scenario_cli_traces_timings_bench_and_failure_codes() {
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
        ],
        "expect": [{"tick": 1, "object": 1, "see": "healthy", "health": 10}]
    });
    let invoke = |extra: &[&str], subcommand: &str| {
        Command::new(env!("CARGO_BIN_EXE_rsage"))
            .args(["--json", "sim", subcommand, "--profile"])
            .arg(&profile_path)
            .arg(&scenario_path)
            .args(extra)
            .output()
            .unwrap()
    };
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let baseline = invoke(&[], "run");
    assert!(
        baseline.status.success(),
        "{}",
        String::from_utf8_lossy(&baseline.stderr)
    );
    // Traces, timings and benchmarks never alter simulation.
    let traced = invoke(&["--trace"], "run");
    let timed = invoke(&["--timings"], "run");
    assert!(traced.status.success() && timed.status.success());
    assert_eq!(baseline.stdout, timed.stdout);
    let bench = invoke(&["--warmup", "1", "--repeats", "2"], "bench");
    assert!(bench.status.success());
    let observed = invoke(
        &["--observe", "1,999@1,10", "--notes", "--only-fail"],
        "run",
    );
    assert!(observed.status.success());
    let baseline: serde_json::Value = serde_json::from_slice(&baseline.stdout).unwrap();
    let observed: serde_json::Value = serde_json::from_slice(&observed.stdout).unwrap();
    let traced: serde_json::Value = serde_json::from_slice(&traced.stdout).unwrap();
    let bench: serde_json::Value = serde_json::from_slice(&bench.stdout).unwrap();
    assert_eq!(traced["checksum"], baseline["checksum"]);
    assert_eq!(bench["checksum"], baseline["checksum"]);
    assert_eq!(traced["tick_checksums"].as_array().unwrap().len(), 10);
    for key in ["checksum", "actors", "random", "messages", "expectations"] {
        assert_eq!(baseline[key], observed[key]);
    }
    assert_eq!(observed["observations"].as_array().unwrap().len(), 4);
    assert_eq!(
        observed["observations"][0]["observed"],
        baseline["expectations"][0]["observed"]
    );
    assert_eq!(observed["observations"][1]["observed"], "object missing");
    assert_eq!(invoke(&["--observe", "1@11"], "run").status.code(), Some(2));
    // Exercise text filtering and boundary notes as well as the JSON contract.
    let text = |flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_rsage"))
            .args(["sim", "run", "--profile"])
            .arg(&profile_path)
            .arg(&scenario_path)
            .args(flags)
            .output()
            .unwrap()
    };
    let quiet = text(&["--only-fail"]);
    assert!(quiet.status.success());
    let quiet = String::from_utf8_lossy(&quiet.stdout);
    assert!(
        !quiet.contains("PASS tick") && !quiet.contains("Actor ") && !quiet.contains("Review:")
    );
    let notes = text(&["--notes", "--observe", "1,999@1"]);
    assert!(notes.status.success());
    let notes = String::from_utf8_lossy(&notes.stdout);
    assert!(notes.contains("tick 1 object 999: object missing"));
    assert!(notes.contains("NOTE tick 0 object 1:"));
    scenario["expect"][0]["health"] = 9.into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let failed = text(&["--only-fail"]);
    assert_eq!(failed.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&failed.stdout).contains("FAIL tick 1 object 1"));
    scenario["expect"] = serde_json::json!([]);
    scenario["presented"] = serde_json::json!([{"unit": "AmericaInfantryRanger", "ids": [1]}]);
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    assert!(invoke(&[], "run").status.success());
    for ids in [
        serde_json::json!([]),
        serde_json::json!([0]),
        serde_json::json!([1, 1]),
    ] {
        scenario["presented"][0]["ids"] = ids;
        fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
        assert_eq!(invoke(&[], "run").status.code(), Some(2));
    }
    scenario.as_object_mut().unwrap().remove("presented");
    scenario["content_fingerprint"] = "mismatch".into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    assert_eq!(invoke(&[], "run").status.code(), Some(2));
    scenario["schema_version"] = 1.into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    assert_eq!(invoke(&[], "run").status.code(), Some(2));
    fs::remove_dir_all(base).unwrap();
}
