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
fn synthetic_probe_cli_traces_timings_bench_and_failure_codes() {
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
    let mut scenario = serde_json::json!({"schema_version":1, "scope":rsage_sim::SCOPE,
        "rules":rsage_sim::RULES, "content_fingerprint":audit.fingerprint, "seed":7,"tick_limit":10,
        "actors":[{"id":1,"player":1,"unit":"AmericaInfantryRanger"},{"id":2,"player":2,"unit":"AmericaInfantryRanger"}],
        "commands":[{"tick":0,"player":1,"actor":1,"order":{"action":"engage","target":2}}],
        "assertions":[{"kind":"death_tick","actor":2,"tick":4}]});
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let invoke = |extra: &[&str], subcommand: &str| {
        Command::new(env!("CARGO_BIN_EXE_rsage"))
            .args(["--json", "sim", subcommand, "--profile"])
            .arg(&profile_path)
            .arg(&scenario_path)
            .args(extra)
            .output()
            .unwrap()
    };
    let plain = invoke(&[], "run");
    assert!(
        plain.status.success(),
        "{}",
        String::from_utf8_lossy(&plain.stderr)
    );
    let traced = invoke(&["--trace"], "run");
    let timed = invoke(&["--timings"], "run");
    assert!(traced.status.success());
    assert!(timed.status.success());
    assert_eq!(plain.stdout, timed.stdout);
    let plain: serde_json::Value = serde_json::from_slice(&plain.stdout).unwrap();
    let traced: serde_json::Value = serde_json::from_slice(&traced.stdout).unwrap();
    for key in ["checksum", "actors", "random", "commands"] {
        assert_eq!(plain[key], traced[key]);
    }
    assert_eq!(traced["events"].as_array().unwrap().len(), 3);
    assert_eq!(
        traced["definitions"]["excluded_modules"][0],
        "AIUpdateInterface Test"
    );
    let bench = invoke(&["--warmup", "1", "--repeats", "2"], "bench");
    assert!(bench.status.success());
    let bench: serde_json::Value = serde_json::from_slice(&bench.stdout).unwrap();
    assert_eq!(bench["checksum"], plain["checksum"]);
    scenario["scope"] = rsage_sim::ATTACK_SCOPE.into();
    scenario["assertions"][0]["tick"] = 7.into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let attack = invoke(&["--trace"], "run");
    assert!(
        attack.status.success(),
        "{}",
        String::from_utf8_lossy(&attack.stderr)
    );
    let attack: serde_json::Value = serde_json::from_slice(&attack.stdout).unwrap();
    let firing_ticks: Vec<_> = attack["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["tick"].as_u64().unwrap())
        .collect();
    assert_eq!(firing_ticks, [1, 3, 7]);
    assert_eq!(attack["tick_attack_states"].as_array().unwrap().len(), 10);
    assert_eq!(
        attack["tick_attack_states"][0]["states"][0]["machine"]["current"],
        rsage_sim::attack::FIRE
    );
    assert_eq!(
        attack["tick_attack_states"][1]["states"][0]["machine"]["current"],
        rsage_sim::attack::AIM
    );
    assert_ne!(attack["checksum"], plain["checksum"]);
    assert!(attack["attack_states"][0]["machine"]["current"].is_null());
    let attack_bench = invoke(&["--repeats", "2"], "bench");
    assert!(attack_bench.status.success());
    let attack_bench: serde_json::Value = serde_json::from_slice(&attack_bench.stdout).unwrap();
    assert_eq!(attack_bench["checksum"], attack["checksum"]);
    scenario["scope"] = rsage_sim::SCHEDULED_SCOPE.into();
    scenario["assertions"][0]["tick"] = 8.into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let scheduled = invoke(&["--trace"], "run");
    assert!(scheduled.status.success());
    let scheduled: serde_json::Value = serde_json::from_slice(&scheduled.stdout).unwrap();
    let scheduled_plain = invoke(&[], "run");
    let scheduled_timed = invoke(&["--timings"], "run");
    assert!(scheduled_plain.status.success() && scheduled_timed.status.success());
    assert_eq!(scheduled_plain.stdout, scheduled_timed.stdout);
    let scheduled_plain: serde_json::Value =
        serde_json::from_slice(&scheduled_plain.stdout).unwrap();
    for key in ["checksum", "actors", "random", "scheduler", "attack_states"] {
        assert_eq!(scheduled[key], scheduled_plain[key]);
    }
    let scheduled_ticks: Vec<_> = scheduled["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["tick"].as_u64().unwrap())
        .collect();
    assert_eq!(scheduled_ticks, [2, 4, 8]);
    assert_eq!(scheduled["tick_schedulers"].as_array().unwrap().len(), 10);
    assert_eq!(
        scheduled["tick_schedulers"][0]["scheduler"]["heap"],
        serde_json::json!([0, 1])
    );
    assert_eq!(
        scheduled["tick_schedulers"][1]["scheduler"]["heap"],
        serde_json::json!([1, 0])
    );
    assert!(
        scheduled_plain["tick_schedulers"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let scheduled_bench = invoke(&["--repeats", "2"], "bench");
    assert!(scheduled_bench.status.success());
    let scheduled_bench: serde_json::Value =
        serde_json::from_slice(&scheduled_bench.stdout).unwrap();
    assert_eq!(scheduled_bench["checksum"], scheduled["checksum"]);
    scenario["assertions"][0]["tick"] = 5.into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    assert_eq!(invoke(&[], "run").status.code(), Some(1));
    scenario["content_fingerprint"] = "mismatch".into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    assert_eq!(invoke(&[], "run").status.code(), Some(2));
    // Compact diagnostics share the checker formatter and never alter simulation.
    let saved = scenario.clone();
    scenario = serde_json::json!({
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
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let baseline = invoke(&[], "run");
    assert!(
        baseline.status.success(),
        "{}",
        String::from_utf8_lossy(&baseline.stderr)
    );
    let observed = invoke(
        &["--observe", "1,999@1,10", "--notes", "--only-fail"],
        "run",
    );
    assert!(observed.status.success());
    let baseline: serde_json::Value = serde_json::from_slice(&baseline.stdout).unwrap();
    let observed: serde_json::Value = serde_json::from_slice(&observed.stdout).unwrap();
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
    assert!(!String::from_utf8_lossy(&quiet.stdout).contains("PASS tick"));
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
    scenario = saved;
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    // Unsupported gameplay fields must be rejected after a valid recapture too.
    let weapon_path = zh.join("Data/INI/Weapon.ini");
    let weapon = fs::read_to_string(&weapon_path)
        .unwrap()
        .replace("End\n", " SecondaryDamage = 1\nEnd\n");
    fs::write(weapon_path, weapon).unwrap();
    let recaptured = profile::audit(&generals, &zh, "synthetic".into()).unwrap();
    fs::write(
        &profile_path,
        serde_json::to_vec(&recaptured.profile).unwrap(),
    )
    .unwrap();
    scenario["content_fingerprint"] = recaptured.fingerprint.into();
    fs::write(&scenario_path, serde_json::to_vec(&scenario).unwrap()).unwrap();
    let rejected = invoke(&[], "run");
    assert_eq!(rejected.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("unsupported nonzero SecondaryDamage")
    );
    fs::remove_dir_all(base).unwrap();
}
