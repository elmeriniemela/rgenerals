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
    assert_eq!(report["checks"], 1618);
    assert_eq!(report["failures"], serde_json::json!([]));
    let timing: serde_json::Value = serde_json::from_slice(&timed.stderr).unwrap();
    assert_eq!(timing["phase"], "compat.verify");
    assert!(plain.stderr.is_empty());
}

#[test]
fn unsupported_commands_are_not_reported_as_successful() {
    let output = Command::new(env!("CARGO_BIN_EXE_rsage"))
        .args(["sim", "run", "unimplemented.json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
}
