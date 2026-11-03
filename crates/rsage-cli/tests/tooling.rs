//! Synthetic process contracts, exercised through the existing cargo test harness.
use std::{fs, path::PathBuf, process::Command};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn context_ranges_and_symbol_lengths_are_bounded_and_hashed() {
    let run = |args: &[&str]| {
        Command::new("python3")
            .arg("tools/context.py")
            .args(args)
            .current_dir(root())
            .output()
            .unwrap()
    };
    let output = run(&["--range", "tools/context.py", "1", "3"]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("tools/context.py SHA256 "));
    assert!(text.contains("3: "));
    assert!(!text.contains("4: ") && !text.contains("docs/NEXT.md"));
    let output = run(&[
        "--symbol",
        "tools/context.py",
        "def packet(",
        "--lines",
        "2",
    ]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("    chunks = []"));
    assert!(!text.contains("for path in (()"));
    for args in [
        vec!["--range", "tools/context.py", "0", "3"],
        vec!["--range", "tools/context.py", "3", "2"],
        vec!["--range", "tools/context.py", "1", "99999"],
        vec!["--symbol", "tools/context.py", "missing symbol"],
        vec![
            "--symbol",
            "tools/context.py",
            "def packet(",
            "--lines",
            "0",
        ],
    ] {
        assert!(!run(&args).status.success());
    }
}

#[test]
#[cfg(unix)]
fn check_script_is_quiet_keeps_logs_and_requires_packages() {
    use std::os::unix::fs::PermissionsExt;
    let base = root().join(format!("target/check-contract/{}", std::process::id()));
    fs::create_dir_all(base.join("tools")).unwrap();
    fs::create_dir_all(base.join("bin")).unwrap();
    fs::copy(root().join("tools/check.sh"), base.join("tools/check.sh")).unwrap();
    let cargo = base.join("bin/cargo");
    fs::write(
        &cargo,
        r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> calls
for ((i=0; i<100; i++)); do echo "unchanged test boilerplate"; done
if [ "${FAIL_STAGE:-}" = "$1" ]; then
  echo "error: synthetic failure"
  for ((i=0; i<100; i++)); do echo "diagnostic line $i"; done
  exit 1
fi
if [ "$1" = test ]; then echo 'test result: ok. 1 passed; finished in 0.01s'; fi
"#,
    )
    .unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let run_with = |packages: &[&str], fail: &str| {
        Command::new("bash")
            .arg(base.join("tools/check.sh"))
            .args(packages)
            .env("FAIL_STAGE", fail)
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    base.join("bin").display(),
                    std::env::var("PATH").unwrap()
                ),
            )
            .env("RSAGE_PROFILE", "synthetic-profile")
            .env("RSAGE_VERBOSE", "0")
            .output()
            .unwrap()
    };
    let run = |fail: &str| run_with(&["-p", "rsage-cli"], fail);
    // There is no whole-workspace run.
    let unselected = run_with(&[], "");
    assert_eq!(unselected.status.code(), Some(2));
    assert!(!base.join("calls").exists());
    let passed = run("");
    assert!(passed.status.success());
    assert!(!String::from_utf8_lossy(&passed.stdout).contains("boilerplate"));
    let calls = fs::read_to_string(base.join("calls")).unwrap();
    assert!(calls.contains("clippy -p rsage-cli --all-targets"));
    assert!(calls.contains("test --profile checked --locked -p rsage-cli"));
    assert!(!calls.contains("--workspace"));
    assert!(
        fs::read_to_string(base.join("target/test.log"))
            .unwrap()
            .contains("boilerplate")
    );
    let timings = fs::read(base.join("artifacts/timings.tsv")).unwrap();
    let failed = run("clippy");
    assert!(!failed.status.success());
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(stderr.contains("error: synthetic failure"));
    assert!(stderr.lines().count() <= 21);
    assert_eq!(
        fs::read(base.join("artifacts/timings.tsv")).unwrap(),
        timings
    );
    fs::remove_dir_all(base).unwrap();
}
