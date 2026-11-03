//! Installed-content test support. Tests skip unless `RSAGE_PROFILE` names a local
//! content profile (relative paths resolve from the repository root). Original
//! routines run from `target/reference/<name>/oracle`, built by
//! `python3 tools/reference/<name>.py`. Proprietary bytes stay in memory.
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
        "missing {}: build it with `python3 tools/reference/{name}.py --check`",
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

/// Edit a shipped scenario without duplicating fixture writers; generated JSON stays in target/.
pub fn load_variant(
    scenario: &str,
    name: &str,
    edit: impl FnOnce(&mut serde_json::Value),
) -> Option<rsage_scenario::World> {
    let mut value = scenario_value(scenario);
    edit(&mut value);
    load_value(&format!("{scenario}-{name}"), &value)
}
pub fn scenario_value(scenario: &str) -> serde_json::Value {
    let mut value: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root().join(format!("scenarios/{scenario}.json"))).unwrap(),
    )
    .unwrap();
    value["expect"] = serde_json::json!([]);
    value
}
pub fn load_value(name: &str, value: &serde_json::Value) -> Option<rsage_scenario::World> {
    let vfs = vfs()?;
    let dir = root().join("target/scenario-tests");
    std::fs::create_dir_all(&dir).unwrap();
    // Unique per call: tests in one binary run in parallel and may reuse names.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = dir.join(format!("{name}-{n}.json"));
    std::fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
    Some(rsage_scenario::load_with_vfs(vfs, &path).unwrap().initial)
}
pub fn money(world: &rsage_scenario::World) -> u32 {
    world.core().construction_report().unwrap().players[&1].money
}
pub fn queue(world: &rsage_scenario::World, producer: u32) -> Vec<(u32, f32)> {
    world.core().production_report().unwrap().queues[&producer]
        .entries
        .iter()
        .map(|e| (e.id, e.percent))
        .collect()
}
pub fn run(world: &mut rsage_scenario::World, ticks: u32) {
    for _ in 0..ticks {
        world.step(|_| {});
    }
}
