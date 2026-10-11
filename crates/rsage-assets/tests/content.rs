use rsage_assets::{
    big::BigArchive,
    normalize_path,
    profile::{self, Kind, Root},
    vfs::VirtualFileSystem,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
};

static NEXT: AtomicUsize = AtomicUsize::new(0);
struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../target/test-content/{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn write(&self, path: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn big(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let index_end = 16
        + entries
            .iter()
            .map(|(name, _)| 9 + name.len())
            .sum::<usize>();
    let size = index_end + entries.iter().map(|(_, bytes)| bytes.len()).sum::<usize>();
    let mut bytes = b"BIGF".to_vec();
    bytes.extend_from_slice(&(size as u32).to_le_bytes());
    bytes.extend_from_slice(&(entries.len() as u32).to_be_bytes());
    bytes.extend_from_slice(&(index_end as u32).to_be_bytes());
    let mut offset = index_end;
    for (name, data) in entries {
        bytes.extend_from_slice(&(offset as u32).to_be_bytes());
        bytes.extend_from_slice(&(data.len() as u32).to_be_bytes());
        bytes.extend_from_slice(name.as_bytes());
        bytes.push(0);
        offset += data.len();
    }
    for (_, data) in entries {
        bytes.extend_from_slice(data);
    }
    bytes
}

#[test]
fn mixed_endian_archive_and_latin1_content() {
    let temp = Temp::new();
    let path = temp.write(
        "archive.big",
        &big(&[("Data\\INI\\GameData.ini", b"abc\xff"), ("empty", b"")]),
    );
    let archive = BigArchive::open(&path).unwrap();
    assert_eq!(archive.declared_size as u64, archive.size);
    assert_eq!(archive.entries[0].path, "data/ini/gamedata.ini");
    assert_eq!(archive.read(&archive.entries[0]).unwrap(), b"abc\xff");
    assert!(archive.read(&archive.entries[1]).unwrap().is_empty());
    let mut mismatched = fs::read(&path).unwrap();
    mismatched[4..8].copy_from_slice(&0u32.to_le_bytes());
    assert!(
        BigArchive::open(temp.write("declared.big", &mismatched)).is_ok(),
        "source ignores declared size"
    );
}

#[test]
fn malformed_archive_directory_and_payload_are_rejected() {
    let temp = Temp::new();
    let good = big(&[("a", b"abc")]);
    let mut cases = vec![vec![], good[..8].to_vec()];
    let mut bytes = good.clone();
    bytes[..4].copy_from_slice(b"BIG4");
    cases.push(bytes);
    let mut bytes = good.clone();
    bytes[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
    cases.push(bytes);
    let mut bytes = good.clone();
    bytes[12..16].copy_from_slice(&15u32.to_be_bytes());
    cases.push(bytes);
    let mut bytes = good.clone();
    bytes[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
    cases.push(bytes);
    let mut bytes = good.clone();
    bytes[20..24].copy_from_slice(&u32::MAX.to_be_bytes());
    cases.push(bytes);
    let mut bytes = good.clone();
    bytes[25] = b'x';
    cases.push(bytes); // Missing name terminator inside index.
    let mut bytes = good.clone();
    bytes[16..20].copy_from_slice(&0u32.to_be_bytes());
    cases.push(bytes);
    cases.push(big(&[("../escape", b"x")]));
    for (i, bytes) in cases.iter().enumerate() {
        assert!(
            BigArchive::open(temp.write(&format!("{i}.big"), bytes)).is_err(),
            "malformed case {i}"
        );
    }
}

#[test]
fn copying_detects_post_index_truncation() {
    let temp = Temp::new();
    let path = temp.write("a.big", &big(&[("a", b"abc")]));
    let archive = BigArchive::open(&path).unwrap();
    fs::write(&path, b"short").unwrap();
    assert!(archive.read(&archive.entries[0]).is_err());
}

fn installation(temp: &Temp) -> profile::Profile {
    temp.write(
        "zh/A.big",
        &big(&[
            ("Data/Shared.ini", b"first"),
            ("Data/Duplicate.ini", b"old"),
            ("DATA/DUPLICATE.INI", b"last"),
        ]),
    );
    temp.write(
        "zh/INIZH.big",
        &big(&[
            ("Data/Shared.ini", b"second"),
            ("Data/Top.ini", b"top"),
            ("Data/Sub/Child.ini", b"child"),
        ]),
    );
    temp.write("zh/Data/Shared.ini", b"loose");
    temp.write(
        "gen/INI.big",
        &big(&[("Data/Shared.ini", b"fallback"), ("Data/Base.ini", b"base")]),
    );
    temp.write("gen/Data/OnlyLoose.ini", b"not mounted");
    profile::audit(
        &temp.0.join("gen"),
        &temp.0.join("zh"),
        "synthetic fixture".into(),
    )
    .unwrap()
    .profile
}

#[test]
fn original_precedence_provenance_duplicate_entries_and_ini_order() {
    let temp = Temp::new();
    let profile = installation(&temp);
    let vfs = VirtualFileSystem::mount(&profile).unwrap();
    assert_eq!(vfs.read("DATA\\SHARED.INI").unwrap(), b"loose");
    let shared = vfs.list("data/shared.ini").unwrap().pop().unwrap();
    assert_eq!(shared.winner.kind, Kind::Loose);
    assert_eq!(shared.shadowed.len(), 3);
    assert_eq!(shared.shadowed[0].file, "A.big");
    assert_eq!(shared.shadowed[2].root, Root::Generals);
    assert_eq!(vfs.read("data/duplicate.ini").unwrap(), b"last");
    assert_eq!(vfs.read("data/base.ini").unwrap(), b"base");
    assert!(vfs.read("data/onlyloose.ini").is_err());
    assert_eq!(
        vfs.ini_load_order("DATA").unwrap(),
        [
            "data/base.ini",
            "data/duplicate.ini",
            "data/shared.ini",
            "data/top.ini",
            "data/sub/child.ini"
        ]
    );
    let mut archives_only = profile.clone();
    archives_only.files.retain(|f| f.kind == Kind::Archive);
    assert_eq!(
        VirtualFileSystem::mount(&archives_only)
            .unwrap()
            .read("data/shared.ini")
            .unwrap(),
        b"first"
    );
}

#[test]
fn allowlist_ignores_new_files_but_rejects_changed_content() {
    let temp = Temp::new();
    let profile = installation(&temp);
    temp.write("zh/!mod.big", &big(&[("data/shared.ini", b"mod")]));
    temp.write("zh/Data/New.ini", b"unlisted");
    let vfs = VirtualFileSystem::mount(&profile).unwrap();
    assert_eq!(vfs.read("data/shared.ini").unwrap(), b"loose");
    assert!(vfs.read("data/new.ini").is_err());
    temp.write("zh/Data/Shared.ini", b"LOOSE"); // Same size, different hash.
    assert!(
        VirtualFileSystem::mount(&profile)
            .err()
            .unwrap()
            .to_string()
            .contains("changed since capture")
    );
}

#[test]
fn profiles_validate_paths_schema_collisions_and_location_independent_fingerprints() {
    let temp = Temp::new();
    let profile = installation(&temp);
    let mut moved = profile.clone();
    moved.zero_hour = PathBuf::from("/another/installation");
    moved.files.reverse();
    assert_eq!(profile.fingerprint().unwrap(), moved.fingerprint().unwrap());
    for path in ["../file", "/etc/file", "C:\\file", "file\0bad", ""] {
        assert!(normalize_path(path).is_err());
    }
    assert_eq!(
        normalize_path("Data\\INI//./GameData.INI").unwrap(),
        "data/ini/gamedata.ini"
    );
    let mut invalid = profile.clone();
    invalid.schema_version = 2;
    assert!(invalid.validate().is_err());
    let mut invalid = profile.clone();
    invalid.files.push(profile.files[0].clone());
    assert!(invalid.validate().is_err());
    let mut invalid = profile.clone();
    invalid.files[0].path = "../escape.big".into();
    assert!(invalid.validate().is_err());
    let mut invalid = profile.clone();
    invalid.files[0].sha256 = "bad".into();
    assert!(invalid.validate().is_err());
}

#[cfg(unix)]
#[test]
fn capture_excludes_symlinks_and_embedded_base_copy() {
    let temp = Temp::new();
    installation(&temp);
    temp.write("zh/ZH_Generals/INI.big", b"not a real archive");
    std::os::unix::fs::symlink(temp.0.join("gen/INI.big"), temp.0.join("zh/link.big")).unwrap();
    let audit = profile::audit(&temp.0.join("gen"), &temp.0.join("zh"), "test".into()).unwrap();
    assert!(
        !audit
            .profile
            .files
            .iter()
            .any(|f| f.path.contains("ZH_Generals") || f.path == "link.big")
    );
    assert!(audit.issues.iter().any(|i| i.contains("symbolic link")));
}

#[test]
fn retained_archive_handle_serializes_concurrent_reads_without_cursor_leakage() {
    let temp = Temp::new();
    let path = temp.write(
        "cached.big",
        &big(&[("a", b"first"), ("b", b"second-longer")]),
    );
    let archive = std::sync::Arc::new(BigArchive::open(path).unwrap());
    std::thread::scope(|scope| {
        for n in 0..8 {
            let archive = archive.clone();
            scope.spawn(move || {
                for i in 0..50 {
                    let index = (n + i) % 2;
                    let expected: &[u8] = if index == 0 {
                        b"first"
                    } else {
                        b"second-longer"
                    };
                    assert_eq!(archive.read(&archive.entries[index]).unwrap(), expected);
                }
            });
        }
    });
}
