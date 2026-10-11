use rsage_assets::{
    ini,
    profile::{Profile, Root},
    vfs::VirtualFileSystem,
};
use std::path::Path;

#[test]
#[ignore = "requires RSAGE_TEST_PROFILE pointing to a local, user-supplied game profile"]
fn supplied_installation_indexes_and_lexes_original_ini() {
    let profile_path = std::env::var("RSAGE_TEST_PROFILE").expect("set RSAGE_TEST_PROFILE");
    let profile = Profile::load(Path::new(&profile_path)).unwrap();
    let vfs = VirtualFileSystem::mount(&profile).unwrap();
    let data = vfs.read("DATA\\INI\\GameData.INI").unwrap();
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
