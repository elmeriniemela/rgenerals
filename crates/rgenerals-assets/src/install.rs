//! The local game installations: `assets/ZeroHour` and `assets/Generals`, whose files
//! mount (see `vfs`), an optional mod (the original's `-mod`) and the player's
//! optional `assets/Overrides` INI files. They are only ever read.
use crate::{Error, Result, normalize_path};
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Root {
    /// The `-mod` folder or BIG file (`GlobalData::m_modDir`, `m_modBIG`).
    Mod,
    ZeroHour,
    Generals,
    /// The player's own files (user maps), outside the installations.
    User,
    /// `assets/Overrides`: the player's INI edits, read as `overrides/...` and loaded
    /// over every other definition (no original counterpart).
    Overrides,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Archive,
    Loose,
}

/// One installation file that mounts: a BIG archive, or a Zero Hour loose file.
#[derive(Debug, Clone, Serialize)]
pub struct ContentFile {
    pub root: Root,
    pub path: String,
    pub kind: Kind,
    pub size: u64,
}

/// The Zero Hour and Generals installation folders, and the mod mounted over them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Installation {
    pub zero_hour: PathBuf,
    pub generals: PathBuf,
    /// `-mod`: a folder of BIG files or a single BIG file.
    pub mod_path: Option<PathBuf>,
    /// `assets/Overrides`, when the player has one and the host opts in.
    pub overrides: Option<PathBuf>,
}

/// `assets/ZeroHour` and `assets/Generals` under the current directory or its nearest
/// ancestor that has both. Warns on stderr and returns `None` when there is none, or
/// when `RGENERALS_NO_ASSETS` is set (runs only the synthetic tests, as CI does).
pub fn local() -> Option<Installation> {
    if std::env::var_os("RGENERALS_NO_ASSETS").is_some() {
        return None;
    }
    let dir = std::env::current_dir().ok()?;
    let found = dir.ancestors().find_map(|d| {
        let install = Installation::new(&d.join("assets/ZeroHour"), &d.join("assets/Generals"));
        install.ok()
    });
    if found.is_none() {
        eprintln!(
            "warning: no assets/ZeroHour and assets/Generals in {} or its parents; installed content is unavailable",
            dir.display()
        );
    }
    found
}

impl Installation {
    /// Both folders, resolved; they must exist and differ.
    pub fn new(zero_hour: &Path, generals: &Path) -> Result<Self> {
        let zero_hour = fs::canonicalize(zero_hour)?;
        let generals = fs::canonicalize(generals)?;
        if !zero_hour.is_dir() || !generals.is_dir() || zero_hour == generals {
            return Err(Error("Zero Hour and Generals must be two folders".into()));
        }
        Ok(Self {
            zero_hour,
            generals,
            mod_path: None,
            overrides: None,
        })
    }

    /// CommandLine's `parseMod`: the mod must exist; a folder mounts every BIG file
    /// under it, anything else mounts as one BIG file.
    pub fn with_mod(mut self, path: &Path) -> Result<Self> {
        self.mod_path = Some(fs::canonicalize(path)?);
        Ok(self)
    }

    /// The `Overrides` folder beside the Zero Hour folder, when it exists: the
    /// player's own INI files, loaded after the game's and the mod's.
    pub fn with_overrides(mut self) -> Result<Self> {
        let dir = self.zero_hour.parent().map(|p| p.join("Overrides"));
        if let Some(dir) = dir.filter(|d| d.is_dir()) {
            self.overrides = Some(fs::canonicalize(dir)?);
        }
        Ok(self)
    }

    /// The folder that holds the mod's files.
    fn mod_root(&self) -> Option<&Path> {
        let path = self.mod_path.as_deref()?;
        if path.is_dir() {
            Some(path)
        } else {
            path.parent()
        }
    }

    pub fn root(&self, root: Root) -> &Path {
        match root {
            Root::Mod => self.mod_root().expect("no mod mounted"),
            Root::ZeroHour => &self.zero_hour,
            Root::Generals => &self.generals,
            Root::User => unreachable!("user files are not installation files"),
            Root::Overrides => self.overrides.as_deref().expect("no overrides mounted"),
        }
    }

    /// The files that mount, sorted by root and path: the mod's files, every file
    /// under the Zero Hour folder (except an embedded `ZH_Generals` copy) and the
    /// Generals folder's files, each a BIG archive or a loose file. Symbolic links
    /// are skipped.
    pub fn files(&self) -> Result<Vec<ContentFile>> {
        let mut files = Vec::new();
        let roots = self.mod_path.is_some().then_some(Root::Mod);
        let overrides = self.overrides.is_some().then_some(Root::Overrides);
        let roots = roots.into_iter().chain([Root::ZeroHour, Root::Generals]);
        for root in roots.chain(overrides) {
            let physical_root = self.root(root).to_owned();
            let mut paths = Vec::new();
            let mod_big = self
                .mod_path
                .as_ref()
                .filter(|p| root == Root::Mod && !p.is_dir());
            match mod_big {
                Some(big) => {
                    let name = big.file_name().and_then(|n| n.to_str());
                    let name = name.ok_or_else(|| Error("non-UTF-8 mod file name".into()))?;
                    paths.push(name.to_owned());
                }
                None => walk(
                    &physical_root,
                    &physical_root,
                    root == Root::ZeroHour,
                    &mut paths,
                )?,
            }
            paths.sort_by_key(|p| p.to_ascii_lowercase());
            for relative in paths {
                let big = relative.to_ascii_lowercase().ends_with(".big");
                let kind = if mod_big.is_some() || (big && root != Root::Overrides) {
                    Kind::Archive
                } else {
                    Kind::Loose
                };
                files.push(ContentFile {
                    root,
                    size: fs::metadata(physical_root.join(&relative))?.len(),
                    path: relative,
                    kind,
                });
            }
        }
        Ok(files)
    }

    pub fn physical_path(&self, file: &ContentFile) -> Result<PathBuf> {
        normalize_path(&file.path)?;
        let root = self.root(file.root);
        let path = fs::canonicalize(root.join(file.path.replace('\\', "/")))?;
        if !path.starts_with(root) {
            return Err(Error(format!(
                "content escapes installation root: {}",
                file.path
            )));
        }
        Ok(path)
    }
}

fn walk(root: &Path, dir: &Path, exclude_embedded: bool, paths: &mut Vec<String>) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        let relative = path.strip_prefix(root).unwrap();
        // The Generals folder is mounted on its own; don't mount a second copy.
        if exclude_embedded
            && relative
                .components()
                .next()
                .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case("ZH_Generals"))
        {
            continue;
        }
        let ty = item.file_type()?;
        if ty.is_dir() {
            walk(root, &path, exclude_embedded, paths)?;
        } else if ty.is_file() {
            let name = relative
                .to_str()
                .ok_or_else(|| Error("non-UTF-8 host path in installation".into()))?;
            normalize_path(name)?;
            paths.push(name.to_owned());
        }
    }
    Ok(())
}
