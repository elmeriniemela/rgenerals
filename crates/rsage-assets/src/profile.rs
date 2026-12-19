//! The local installations: the Zero Hour and Generals folders whose files mount.
use crate::{Error, Result, big::BigArchive, normalize_path};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::{Path, PathBuf},
};

/// Where the local content profile lives, relative to the repository root.
pub const LOCAL: &str = "artifacts/stock.json";

/// The local content profile: [`LOCAL`] under the current directory or its nearest
/// ancestor that has one. Warns on stderr and returns `None` when there is none.
pub fn local() -> Option<PathBuf> {
    let dir = std::env::current_dir().ok()?;
    let found = dir.ancestors().map(|d| d.join(LOCAL)).find(|p| p.is_file());
    if found.is_none() {
        eprintln!(
            "warning: no {LOCAL} in {} or its parents; installed content is unavailable",
            dir.display()
        );
    }
    found
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Root {
    ZeroHour,
    Generals,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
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

/// The two installation folders (other fields of older profiles are ignored).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    pub zero_hour: PathBuf,
    pub generals: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct Audit {
    pub profile: Profile,
    pub archive_count: usize,
    pub archive_entries: usize,
    pub loose_count: usize,
    pub overrides: Vec<crate::vfs::VirtualFile>,
    pub issues: Vec<String>,
}

impl Profile {
    pub fn load(path: &Path) -> Result<Self> {
        let profile: Self = serde_json::from_reader(File::open(path)?)?;
        profile.validate()?;
        Ok(profile)
    }

    pub fn root(&self, root: Root) -> &Path {
        match root {
            Root::ZeroHour => &self.zero_hour,
            Root::Generals => &self.generals,
        }
    }

    pub fn validate(&self) -> Result<()> {
        if !self.zero_hour.is_absolute() || !self.generals.is_absolute() {
            return Err(Error("profile roots must be absolute".into()));
        }
        Ok(())
    }

    /// The files that mount, sorted by root and path: every file under the Zero Hour
    /// folder (except an embedded `ZH_Generals` copy) and the Generals folder's
    /// files, each a BIG archive or a loose file; plus what was skipped.
    pub fn files(&self) -> Result<(Vec<ContentFile>, Vec<String>)> {
        let mut files = Vec::new();
        let mut issues = Vec::new();
        for root in [Root::ZeroHour, Root::Generals] {
            let physical_root = self.root(root).to_owned();
            let mut paths = Vec::new();
            walk(
                &physical_root,
                &physical_root,
                root == Root::ZeroHour,
                &mut paths,
                &mut issues,
            )?;
            paths.sort_by_key(|p| p.to_ascii_lowercase());
            for relative in paths {
                let kind = if relative.to_ascii_lowercase().ends_with(".big") {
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
        Ok((files, issues))
    }

    pub fn physical_path(&self, file: &ContentFile) -> Result<PathBuf> {
        normalize_path(&file.path)?;
        let root = fs::canonicalize(self.root(file.root))?;
        let path = fs::canonicalize(root.join(file.path.replace('\\', "/")))?;
        if !path.starts_with(&root) {
            return Err(Error(format!(
                "content escapes installation root: {}",
                file.path
            )));
        }
        Ok(path)
    }
}

/// Inventory the installations without mounting or altering them.
pub fn audit(generals: &Path, zero_hour: &Path) -> Result<Audit> {
    let generals = fs::canonicalize(generals)?;
    let zero_hour = fs::canonicalize(zero_hour)?;
    if generals == zero_hour {
        return Err(Error("Generals and Zero Hour roots must differ".into()));
    }
    let profile = Profile {
        zero_hour,
        generals,
    };
    let (files, mut issues) = profile.files()?;
    let mut archive_count = 0;
    let mut archive_entries = 0;
    for f in files.iter().filter(|f| f.kind == Kind::Archive) {
        archive_count += 1;
        let path = profile.physical_path(f)?;
        match BigArchive::open(&path) {
            Ok(big) => {
                archive_entries += big.entries.len();
                if u64::from(big.declared_size) != big.size {
                    issues.push(format!(
                        "{}: declared BIG size differs from actual size",
                        path.display()
                    ));
                }
                let mut names = BTreeMap::new();
                for entry in big.entries {
                    if names.insert(entry.path.clone(), ()).is_some() {
                        issues.push(format!(
                            "{}: duplicate entry {} (last entry wins)",
                            path.display(),
                            entry.path
                        ));
                    }
                }
            }
            Err(e) => issues.push(format!("{}: {e}", path.display())),
        }
    }
    let has = |root, name: &str| {
        files
            .iter()
            .any(|f| f.root == root && f.path.eq_ignore_ascii_case(name))
    };
    if !has(Root::ZeroHour, "INIZH.big") {
        issues.push("Zero Hour INIZH.big is missing".into());
    }
    if !has(Root::Generals, "INI.big") {
        issues.push("Generals INI.big is missing".into());
    }
    let loose_count = files.len() - archive_count;
    let overrides = if issues.is_empty() {
        crate::vfs::VirtualFileSystem::from_files(&profile, &files)?
            .list("")?
            .into_iter()
            .filter(|f| !f.shadowed.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    Ok(Audit {
        profile,
        archive_count,
        archive_entries,
        loose_count,
        overrides,
        issues,
    })
}

fn walk(
    root: &Path,
    dir: &Path,
    exclude_embedded: bool,
    paths: &mut Vec<String>,
    issues: &mut Vec<String>,
) -> Result<()> {
    for item in fs::read_dir(dir)? {
        let item = item?;
        let path = item.path();
        let relative = path.strip_prefix(root).unwrap();
        // The caller explicitly selects the base-game root; don't mount a second copy.
        if exclude_embedded
            && relative
                .components()
                .next()
                .is_some_and(|p| p.as_os_str().eq_ignore_ascii_case("ZH_Generals"))
        {
            continue;
        }
        let ty = item.file_type()?;
        if ty.is_symlink() {
            issues.push(format!("{}: symbolic link not mounted", path.display()));
            continue;
        }
        if ty.is_dir() {
            walk(root, &path, exclude_embedded, paths, issues)?;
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
