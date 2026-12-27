use rgenerals_assets::{
    big::BigArchive,
    install::{Installation, Kind, Root},
    normalize_path,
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

fn installation(temp: &Temp) -> Installation {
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
    Installation::new(&temp.0.join("zh"), &temp.0.join("gen")).unwrap()
}

#[test]
fn original_precedence_provenance_duplicate_entries_and_ini_order() {
    let temp = Temp::new();
    let install = installation(&temp);
    let vfs = VirtualFileSystem::mount(&install).unwrap();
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
    std::fs::remove_file(temp.0.join("zh/Data/Shared.ini")).unwrap();
    assert_eq!(
        VirtualFileSystem::mount(&install)
            .unwrap()
            .read("data/shared.ini")
            .unwrap(),
        b"first"
    );
}

#[test]
fn new_files_mount_without_recapture() {
    let temp = Temp::new();
    let install = installation(&temp);
    temp.write("zh/!mod.big", &big(&[("data/shared.ini", b"mod")]));
    temp.write("zh/Data/New.ini", b"new");
    let vfs = VirtualFileSystem::mount(&install).unwrap();
    assert_eq!(vfs.read("data/shared.ini").unwrap(), b"loose");
    assert_eq!(vfs.read("data/new.ini").unwrap(), b"new");
    let shared = vfs.list("data/shared.ini").unwrap().pop().unwrap();
    assert_eq!(shared.shadowed[0].file, "!mod.big");
}

#[test]
fn a_mod_mounts_over_the_installations() {
    let temp = Temp::new();
    let install = installation(&temp);
    // loadMods: every BIG under the mod folder, loaded in name order with overwrite.
    temp.write(
        "mod/01_Art.big",
        &big(&[("data/shared.ini", b"mod"), ("data/top.ini", b"old")]),
    );
    temp.write("mod/Sub/14_Fixes.big", &big(&[("data/top.ini", b"fixed")]));
    temp.write("mod/Data/Movies/Intro.bik", b"movie");
    let vfs =
        VirtualFileSystem::mount(&install.clone().with_mod(&temp.0.join("mod")).unwrap()).unwrap();
    // The mod's BIGs stand before Zero Hour's loose files (a tweaked GameData.ini).
    assert_eq!(vfs.read("data/shared.ini").unwrap(), b"mod");
    let shared = vfs.list("data/shared.ini").unwrap().pop().unwrap();
    assert_eq!(
        (shared.winner.root, shared.winner.file.as_str()),
        (Root::Mod, "01_Art.big")
    );
    assert_eq!(shared.shadowed[0].kind, Kind::Loose);
    assert_eq!(vfs.read("data/top.ini").unwrap(), b"fixed");
    assert_eq!(vfs.read("data/movies/intro.bik").unwrap(), b"movie");
    assert_eq!(vfs.read("data/base.ini").unwrap(), b"base");
    // A single BIG file mod (m_modBIG).
    let single = install.with_mod(&temp.0.join("mod/01_Art.big")).unwrap();
    let vfs = VirtualFileSystem::mount(&single).unwrap();
    assert_eq!(vfs.read("data/top.ini").unwrap(), b"old");
    assert!(vfs.read("data/movies/intro.bik").is_err());
    assert!(
        Installation::new(&temp.0.join("zh"), &temp.0.join("gen"))
            .unwrap()
            .with_mod(&temp.0.join("missing"))
            .is_err()
    );
}

/// Source-derived GameTextManager::init: a mod's `data/generals.str` replaces the
/// compiled `generals.csf` (labels without case, its bytes read as Latin-1), so the
/// mod's own labels (and their `&` hotkeys) resolve.
#[test]
fn a_string_file_replaces_the_compiled_game_text() {
    let temp = Temp::new();
    let install = installation(&temp);
    let mut csf = b" FSC".to_vec();
    for v in [3u32, 1, 1, 0, 0] {
        csf.extend(v.to_le_bytes());
    }
    csf.extend(b" LBL");
    csf.extend(1u32.to_le_bytes());
    csf.extend(6u32.to_le_bytes());
    csf.extend(b"GUI:Ok");
    csf.extend(b" RTS");
    csf.extend(2u32.to_le_bytes());
    for unit in "Go".encode_utf16() {
        csf.extend((!unit).to_le_bytes());
    }
    temp.write("zh/Data/English/generals.csf", &csf);
    let vfs = VirtualFileSystem::mount(&install).unwrap();
    assert_eq!(rgenerals_assets::csf::game_text(&vfs)["gui:ok"], "Go");
    temp.write(
        "zh/Data/generals.str",
        b"// mod text\nCONTROLBAR:AIRF_Patriot\n\"Advanced Patriot &Missile\\nSyst\xe8me\"\nEND\n",
    );
    let vfs = VirtualFileSystem::mount(&install).unwrap();
    let text = rgenerals_assets::csf::game_text(&vfs);
    assert_eq!(
        text["controlbar:airf_patriot"],
        "Advanced Patriot &Missile\nSyst\u{e8}me"
    );
    assert!(!text.contains_key("gui:ok"));
}

#[test]
fn the_players_overrides_load_after_every_definition() {
    use rgenerals_assets::data::{Catalog, Value};
    let temp = Temp::new();
    let install = installation(&temp);
    // No Overrides folder: nothing to mount.
    assert!(
        install
            .clone()
            .with_overrides()
            .unwrap()
            .overrides
            .is_none()
    );
    temp.write(
        "zh/Data/INI/GameData.ini",
        b"GameData\n  MaxCameraHeight = 310.0\n  MinCameraHeight = 120.0\nEnd\n",
    );
    temp.write(
        "Overrides/Data/INI/GameData.ini",
        b"GameData\n  MaxCameraHeight = 600.0\nEnd\n",
    );
    temp.write(
        "Overrides/Data/INI/Huge.big",
        b"a loose file, not an archive",
    );
    // Opt-in: without with_overrides the folder is not mounted.
    let stock = VirtualFileSystem::mount(&install).unwrap();
    assert!(stock.list("overrides/").unwrap().is_empty());
    let install = install.with_overrides().unwrap();
    let vfs = VirtualFileSystem::mount(&install).unwrap();
    // The overrides keep their own folder instead of shadowing the game's file.
    let game = vfs.list("data/ini/gamedata.ini").unwrap().pop().unwrap();
    assert_eq!((game.winner.root, game.shadowed.len()), (Root::ZeroHour, 0));
    let own = vfs
        .list("overrides/data/ini/gamedata.ini")
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(
        (own.winner.root, own.winner.kind),
        (Root::Overrides, Kind::Loose)
    );
    assert_eq!(
        vfs.list("overrides/data/ini/huge.big").unwrap()[0]
            .winner
            .kind,
        Kind::Loose
    );
    // Loaded last, the override's one field wins and the other keeps the game's value.
    let catalog = Catalog::load(&vfs).unwrap();
    let last = |field: &str| {
        let e = catalog
            .of_kind("GameData")
            .flat_map(|b| &b.fields)
            .filter(|e| e.token == field);
        e.last().map(|e| e.value.clone())
    };
    assert!(matches!(last("MaxCameraHeight"), Some(Value::Real(v)) if v == 600.0));
    assert!(matches!(last("MinCameraHeight"), Some(Value::Real(v)) if v == 120.0));
}

#[test]
fn installations_need_two_folders_and_paths_normalize() {
    let temp = Temp::new();
    installation(&temp);
    let (zh, generals) = (temp.0.join("zh"), temp.0.join("gen"));
    assert!(Installation::new(&zh, &zh).is_err());
    assert!(Installation::new(&zh, &temp.0.join("missing")).is_err());
    assert!(Installation::new(&zh, &zh.join("A.big")).is_err());
    assert!(Installation::new(&zh, &generals).is_ok());
    for path in ["../file", "/etc/file", "C:\\file", "file\0bad", ""] {
        assert!(normalize_path(path).is_err());
    }
    assert_eq!(
        normalize_path("Data\\INI//./GameData.INI").unwrap(),
        "data/ini/gamedata.ini"
    );
}

#[cfg(unix)]
#[test]
fn mount_skips_symlinks_and_embedded_base_copy() {
    let temp = Temp::new();
    installation(&temp);
    temp.write("zh/ZH_Generals/INI.big", b"not a real archive");
    std::os::unix::fs::symlink(temp.0.join("gen/INI.big"), temp.0.join("zh/link.big")).unwrap();
    let install = Installation::new(&temp.0.join("zh"), &temp.0.join("gen")).unwrap();
    assert!(
        !(install.files().unwrap())
            .iter()
            .any(|f| f.path.contains("ZH_Generals") || f.path == "link.big")
    );
    assert!(VirtualFileSystem::mount(&install).is_ok());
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
