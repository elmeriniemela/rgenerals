//! Explicit, hashed content allowlists. Capture never certifies retail authenticity.
use crate::{Error, Result, big::BigArchive, normalize_path};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

pub const SCHEMA_VERSION: u32 = 1;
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentFile {
    pub root: Root,
    pub path: String,
    pub kind: Kind,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub schema_version: u32,
    pub zero_hour: PathBuf,
    pub generals: PathBuf,
    pub provenance: String,
    pub files: Vec<ContentFile>,
}

#[derive(Debug, Serialize)]
pub struct Audit {
    pub profile: Profile,
    pub fingerprint: String,
    pub baseline_status: &'static str,
    pub archive_count: usize,
    pub archive_entries: usize,
    pub loose_count: usize,
    pub overrides: Vec<crate::vfs::VirtualFile>,
    pub issues: Vec<String>,
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0u8; 128 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        digest.update(&buffer[..n]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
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

    /// Independent of installation location and descriptive provenance.
    pub fn fingerprint(&self) -> Result<String> {
        let mut files = self.files.clone();
        for f in &mut files {
            f.path = normalize_path(&f.path)?;
            f.sha256.make_ascii_lowercase();
        }
        files.sort_by_key(|f| (f.root, normalize_path(&f.path).unwrap_or_default()));
        let bytes = serde_json::to_vec(&(self.schema_version, files))?;
        Ok(Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect())
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(Error(format!(
                "unsupported profile schema {}",
                self.schema_version
            )));
        }
        if !self.zero_hour.is_absolute() || !self.generals.is_absolute() {
            return Err(Error(
                "profile roots must be absolute; recapture after moving an installation".into(),
            ));
        }
        let mut paths = BTreeMap::new();
        for f in &self.files {
            let path = normalize_path(&f.path)?;
            if paths.insert((f.root, path), ()).is_some() {
                return Err(Error(format!(
                    "case-colliding or duplicate profile path: {}",
                    f.path
                )));
            }
            if f.sha256.len() != 64 || !f.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error(format!("invalid SHA-256 for {}", f.path)));
            }
            if (f.kind == Kind::Archive) != f.path.to_ascii_lowercase().ends_with(".big") {
                return Err(Error(format!(
                    "content kind does not match extension: {}",
                    f.path
                )));
            }
        }
        Ok(())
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

    pub fn verify(&self) -> Result<()> {
        self.validate()?;
        for f in &self.files {
            let path = self.physical_path(f)?;
            if fs::metadata(&path)?.len() != f.size
                || sha256_file(&path)? != f.sha256.to_ascii_lowercase()
            {
                return Err(Error(format!(
                    "content changed since capture: {} (recapture intentionally)",
                    path.display()
                )));
            }
        }
        Ok(())
    }
}

/// Discover and hash without mounting or altering any installation files.
pub fn audit(generals: &Path, zero_hour: &Path, provenance: String) -> Result<Audit> {
    let generals = fs::canonicalize(generals)?;
    let zero_hour = fs::canonicalize(zero_hour)?;
    if generals == zero_hour {
        return Err(Error("Generals and Zero Hour roots must differ".into()));
    }
    let mut profile = Profile {
        schema_version: SCHEMA_VERSION,
        zero_hour,
        generals,
        provenance,
        files: Vec::new(),
    };
    let mut issues = Vec::new();
    let mut archive_count = 0;
    let mut archive_entries = 0;
    for root in [Root::ZeroHour, Root::Generals] {
        let physical_root = profile.root(root).to_owned();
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
            let path = physical_root.join(&relative);
            let kind = if relative.to_ascii_lowercase().ends_with(".big") {
                Kind::Archive
            } else {
                Kind::Loose
            };
            if kind == Kind::Archive {
                archive_count += 1;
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
            profile.files.push(ContentFile {
                root,
                path: relative,
                kind,
                size: fs::metadata(&path)?.len(),
                sha256: sha256_file(&path)?,
            });
        }
    }
    if !profile
        .files
        .iter()
        .any(|f| f.root == Root::ZeroHour && f.path.eq_ignore_ascii_case("INIZH.big"))
    {
        issues.push("Zero Hour INIZH.big is missing".into());
    }
    if !profile
        .files
        .iter()
        .any(|f| f.root == Root::Generals && f.path.eq_ignore_ascii_case("INI.big"))
    {
        issues.push("Generals INI.big is missing".into());
    }
    profile.validate()?;
    let loose_count = profile.files.len() - archive_count;
    let overrides = if issues.is_empty() {
        crate::vfs::VirtualFileSystem::from_captured_profile(&profile)?
            .list("")?
            .into_iter()
            .filter(|f| !f.shadowed.is_empty())
            .collect()
    } else {
        Vec::new()
    };
    Ok(Audit {
        fingerprint: profile.fingerprint()?,
        profile,
        baseline_status: "captured_not_executable_verified",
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
            issues.push(format!(
                "{}: symbolic link excluded from capture",
                path.display()
            ));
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
