//! Installed-content test support. Tests skip unless `RSAGE_PROFILE` names a local
//! content profile (relative paths resolve from the repository root). Original
//! routines run from `target/reference/<name>/oracle`, built by
//! `python3 tools/<name>.py`. Proprietary bytes stay in memory.
#![allow(dead_code)]
use rsage_assets::{profile::Profile, vfs::VirtualFileSystem};
use sha2::{Digest, Sha256};
use std::{
    fmt::Display,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    sync::OnceLock,
};

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The verified profile, mounted once per test binary; `None` skips the test.
pub fn vfs() -> Option<&'static VirtualFileSystem> {
    static VFS: OnceLock<Option<VirtualFileSystem>> = OnceLock::new();
    let vfs = VFS
        .get_or_init(|| {
            let path = root().join(std::env::var_os("RSAGE_PROFILE")?);
            Some(VirtualFileSystem::mount(&Profile::load(&path).unwrap()).unwrap())
        })
        .as_ref();
    if vfs.is_none() {
        eprintln!("skipped: set RSAGE_PROFILE to run installed-content tests");
    }
    vfs
}

/// Run an extracted original routine on `input` and return its stdout.
pub fn oracle(name: &str, input: &[u8]) -> Vec<u8> {
    let path = root().join("target/reference").join(name).join("oracle");
    assert!(
        path.is_file(),
        "missing {}: build it with `python3 tools/{name}.py --check`",
        path.display()
    );
    let mut child = Command::new(&path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    let writer = std::thread::spawn(move || stdin.write_all(&input).unwrap());
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    assert!(output.status.success(), "{name} oracle failed");
    output.stdout
}

pub fn oracle_json(name: &str, input: &str) -> serde_json::Value {
    serde_json::from_slice(&oracle(name, input.as_bytes())).unwrap()
}

pub fn json(value: impl serde::Serialize) -> serde_json::Value {
    serde_json::to_value(value).unwrap()
}

pub fn sha(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Space-separated decimal values, as the oracles read them.
pub fn join<T: Display>(values: impl IntoIterator<Item = T>) -> String {
    values
        .into_iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

pub fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(data[at..at + 2].try_into().unwrap())
}

pub fn i32_at(data: &[u8], at: usize) -> i32 {
    i32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

/// W3D chunks in file order (IDs repeat; the high length bit marks sub-chunks).
pub fn children(data: &[u8]) -> Vec<(u32, &[u8])> {
    let mut out = vec![];
    let mut at = 0;
    while at < data.len() {
        let kind = u32_at(data, at);
        let length = (u32_at(data, at + 4) & 0x7fff_ffff) as usize;
        out.push((kind, &data[at + 8..at + 8 + length]));
        at += 8 + length;
    }
    assert_eq!(at, data.len());
    out
}

pub fn chunk(data: &[u8], kind: u32) -> &[u8] {
    children(data)
        .into_iter()
        .find(|(k, _)| *k == kind)
        .unwrap_or_else(|| panic!("missing chunk {kind:#x}"))
        .1
}

pub fn fixed(data: &[u8]) -> String {
    let end = data.iter().position(|&b| b == 0).unwrap_or(data.len());
    String::from_utf8(data[..end].to_vec()).unwrap()
}

/// f32 bits of a JSON number (JSON holds the f32 widened exactly).
pub fn bits(value: &serde_json::Value) -> u32 {
    (value.as_f64().unwrap() as f32).to_bits()
}

/// A decompressed map: its chunks by name, in file order, from the terrain oracle.
pub struct MapData {
    pub stored: Vec<u8>,
    pub decoded: Vec<u8>,
    pub chunks: Vec<(String, u16, Vec<u8>)>,
}
impl MapData {
    pub fn chunk(&self, name: &str) -> Option<(u16, &[u8])> {
        self.chunks
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, v, p)| (*v, p.as_slice()))
    }
}

/// Original terrain routine `kind` (0 decompress, 1 height map) on raw bytes.
pub fn terrain_oracle(kind: u32, data: &[u8], version: u32) -> serde_json::Value {
    let request = format!("1\n{kind} {} {version}\n{}\n", data.len(), join(data));
    oracle_json("terrain", &request)[0].take()
}

/// Decompress an installed map through the original RefPack decoder; parse chunks.
pub fn map_data(vfs: &VirtualFileSystem, path: &str) -> MapData {
    let stored = vfs.read(path).unwrap();
    assert_eq!(&stored[..4], b"EAR\0", "requires an EAR/RefPack map");
    let size = u32_at(&stored, 4);
    let decoded = terrain_oracle(0, &stored[8..], size);
    assert_eq!(decoded["length"], size);
    assert_eq!(decoded["consumed"], stored.len() - 8);
    let data: Vec<u8> = decoded["bytes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as u8)
        .collect();
    assert_eq!(&data[..4], b"CkMp");
    let mut at = 8;
    let mut symbols = std::collections::BTreeMap::new();
    for _ in 0..i32_at(&data, 4) {
        let n = data[at] as usize;
        let name = data[at + 1..at + 1 + n]
            .iter()
            .map(|&b| b as char)
            .collect::<String>();
        at += 1 + n;
        symbols.insert(u32_at(&data, at), name);
        at += 4;
    }
    let mut chunks = vec![];
    while at < data.len() {
        let (symbol, version, n) = (
            u32_at(&data, at),
            u16_at(&data, at + 4),
            i32_at(&data, at + 6),
        );
        at += 10;
        let n = n as usize;
        chunks.push((symbols[&symbol].clone(), version, data[at..at + n].to_vec()));
        at += n;
    }
    assert_eq!(at, data.len());
    MapData {
        stored,
        decoded: data,
        chunks,
    }
}

pub fn values(value: &serde_json::Value) -> Vec<u64> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap())
        .collect()
}

/// Plays a stock-data world on Tournament Desert up to its last expectation and fails
/// with every expectation that does not hold. `objects` are `[id, player, unit,
/// position]`, `[player, unit, position]` (the next free ID) or full setups, `messages` are `[tick, player, message]` and `money`
/// lists `[player, money]` with the shroud disabled; `initial_health` lists
/// `[object, percent]` for synthetic initial damage; `allowed_boundaries` optionally
/// rejects any reached boundary other than its listed names; `scripts` (script lists) replace
/// the world's scripts; other keys pass through.
pub fn play(mut setup: serde_json::Value) {
    use serde_json::{Value, json};
    let Some(vfs) = vfs() else { return };
    let s = setup.as_object_mut().unwrap();
    let mut objects = vec![];
    for o in s.remove("objects").unwrap_or(json!([])).as_array().unwrap() {
        let mut full = json!({"aim_inputs": {"relative_angle": 0.0, "aim_delta": 0.0,
            "preventing_aim": false}, "module_tags": null});
        let given = match o {
            Value::Array(a) if a.len() == 3 => {
                json!({"player": a[0], "unit": a[1], "position": a[2]})
            }
            Value::Array(a) => json!({"id": a[0], "player": a[1], "unit": a[2], "position": a[3]}),
            _ => o.clone(),
        };
        full.as_object_mut()
            .unwrap()
            .extend(given.as_object().unwrap().clone());
        objects.push(full);
    }
    let messages: Vec<Value> = s
        .remove("messages")
        .unwrap_or(json!([]))
        .as_array()
        .unwrap()
        .iter()
        .map(|m| json!({"tick": m[0], "player": m[1], "message": m[2]}))
        .collect();
    if let Some(money) = s.remove("money") {
        let players: Vec<Value> = money
            .as_array()
            .unwrap()
            .iter()
            .map(|p| json!({"player": p[0], "money": p[1]}))
            .collect();
        s.insert(
            "construction".into(),
            json!({"players": players, "shroud_disabled": true}),
        );
    }
    let ticks = s["expect"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["tick"].as_u64().unwrap())
        .max()
        .unwrap();
    let initial_health = s.remove("initial_health").unwrap_or(json!([]));
    let allowed_boundaries = s.remove("allowed_boundaries");
    let mut scenario = json!({
        "schema_version": 2, "rules": "zero_hour_1_04_source_subset_v1",
        "content_fingerprint": vfs.fingerprint, "seed": 1, "tick_limit": ticks,
        "terrain": {"map": "maps/tournament desert/tournament desert.map", "active_boundary": 0},
        "objects": objects, "messages": messages, "assertions": [],
    });
    let scripts = s.remove("scripts");
    scenario.as_object_mut().unwrap().extend(s.clone());
    let prepared = rsage_scenario::load_value(vfs, scenario).unwrap();
    let mut world = prepared.initial;
    for entry in initial_health.as_array().unwrap() {
        world
            .core_mut()
            .set_initial_health(
                entry[0].as_u64().unwrap() as u32,
                entry[1].as_i64().unwrap() as i32,
            )
            .unwrap();
    }
    if let Some(lists) = scripts {
        world
            .core_mut()
            .enable_scripts(serde_json::from_value(lists).unwrap())
            .unwrap();
    }
    let mut checker = rsage_scenario::expect::Checker::new(&prepared.expect);
    for _ in 0..ticks {
        world.step(|_| {});
        checker.observe(&world);
    }
    let failures: Vec<String> = checker
        .outcomes
        .iter()
        .filter(|o| o.passed != Some(true))
        .map(|o| {
            let e = &o.expectation;
            format!(
                "tick {} object {}: {} [{}]",
                e.tick, e.object, e.see, o.observed
            )
        })
        .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    if let Some(allowed) = allowed_boundaries {
        let allowed: Vec<_> = allowed
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_str().unwrap())
            .collect();
        let unexpected: std::collections::BTreeSet<_> = world
            .core()
            .boundaries()
            .iter()
            .map(|b| b.note)
            .filter(|n| !allowed.contains(n))
            .collect();
        assert!(
            unexpected.is_empty(),
            "unexpected reached boundaries: {unexpected:?}; script calls: {:?}",
            world.core().script_engine().map(|e| &e.unported)
        );
    }
}
