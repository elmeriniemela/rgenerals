//! Source order: Zero Hour loose files, sorted Zero Hour BIGs, sorted Generals BIGs.
//! First archive wins; duplicate entries inside one BIG use the final entry.
use crate::{
    Error, Result,
    big::{BigArchive, Entry, MAX_READ_BYTES},
    normalize_path,
    profile::{Kind, Profile, Root},
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Write},
    path::PathBuf,
};

#[derive(Debug, Clone, Serialize)]
pub struct Source {
    pub root: Root,
    pub file: String,
    pub kind: Kind,
    pub offset: u64,
    pub size: u64,
    #[serde(skip)]
    physical: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct VirtualFile {
    pub path: String,
    pub winner: Source,
    pub shadowed: Vec<Source>,
}

pub struct VirtualFileSystem {
    pub fingerprint: String,
    files: BTreeMap<String, Vec<Source>>,
    archives: BTreeMap<PathBuf, BigArchive>,
}

impl VirtualFileSystem {
    /// A file system without files (synthetic tests).
    pub fn empty() -> Self {
        Self {
            fingerprint: String::new(),
            files: BTreeMap::new(),
            archives: BTreeMap::new(),
        }
    }
    pub fn mount(profile: &Profile) -> Result<Self> {
        profile.validate()?;
        Self::from_captured_profile(profile)
    }

    pub(crate) fn from_captured_profile(profile: &Profile) -> Result<Self> {
        let mut vfs = Self {
            fingerprint: profile.fingerprint()?,
            files: BTreeMap::new(),
            archives: BTreeMap::new(),
        };
        let mut files: Vec<_> = profile.files.iter().collect();
        files.sort_by_key(|f| (f.root, normalize_path(&f.path).unwrap_or_default()));
        // Only the Zero Hour working directory participates in local file lookup.
        for f in files
            .iter()
            .filter(|f| f.root == Root::ZeroHour && f.kind == Kind::Loose)
        {
            let path = normalize_path(&f.path)?;
            vfs.files.entry(path).or_default().push(Source {
                root: f.root,
                file: f.path.clone(),
                kind: f.kind,
                offset: 0,
                size: f.size,
                physical: profile.physical_path(f)?,
            });
        }
        for f in files.iter().filter(|f| f.kind == Kind::Archive) {
            let physical = profile.physical_path(f)?;
            let big = BigArchive::open(&physical)?;
            let mut entries = BTreeMap::new();
            for e in &big.entries {
                entries.insert(e.path.clone(), e.clone());
            }
            vfs.archives.insert(physical.clone(), big);
            for (path, entry) in entries {
                vfs.files.entry(path).or_default().push(Source {
                    root: f.root,
                    file: f.path.clone(),
                    kind: f.kind,
                    offset: entry.offset,
                    size: entry.size,
                    physical: physical.clone(),
                });
            }
        }
        Ok(vfs)
    }

    pub fn list(&self, prefix: &str) -> Result<Vec<VirtualFile>> {
        let prefix = if prefix.is_empty() {
            String::new()
        } else {
            normalize_path(prefix)?
        };
        Ok(self
            .files
            .iter()
            .filter(|(p, _)| p.starts_with(&prefix))
            .map(|(p, s)| VirtualFile {
                path: p.clone(),
                winner: s[0].clone(),
                shadowed: s[1..].to_vec(),
            })
            .collect())
    }

    pub fn source(&self, path: &str) -> Result<&Source> {
        let normalized = normalize_path(path)?;
        self.files
            .get(&normalized)
            .map(|v| &v[0])
            .ok_or_else(|| Error(format!("virtual file not found: {path}")))
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let source = self.source(path)?;
        if source.size > MAX_READ_BYTES {
            return Err(Error(
                "file exceeds in-memory read limit; use copy_to".into(),
            ));
        }
        let mut bytes = Vec::with_capacity(source.size as usize);
        self.copy_to(path, &mut bytes)?;
        Ok(bytes)
    }

    /// The first `max` bytes of a file (all of a shorter one).
    pub fn read_head(&self, path: &str, max: u64) -> Result<Vec<u8>> {
        let source = self.source(path)?;
        let size = source.size.min(max);
        let mut bytes = Vec::with_capacity(size as usize);
        if source.kind == Kind::Archive {
            self.archives[&source.physical].copy_to(
                &Entry {
                    path: normalize_path(path)?,
                    offset: source.offset,
                    size,
                },
                &mut bytes,
            )?;
        } else {
            File::open(&source.physical)?
                .take(size)
                .read_to_end(&mut bytes)?;
        }
        Ok(bytes)
    }

    pub fn copy_to(&self, path: &str, output: &mut impl Write) -> Result<u64> {
        let source = self.source(path)?;
        if source.kind == Kind::Archive {
            let big = &self.archives[&source.physical];
            big.copy_to(
                &Entry {
                    path: normalize_path(path)?,
                    offset: source.offset,
                    size: source.size,
                },
                output,
            )
        } else {
            let n = std::io::copy(&mut File::open(&source.physical)?.take(source.size), output)?;
            if n != source.size {
                return Err(Error("loose file was truncated after mounting".into()));
            }
            Ok(n)
        }
    }

    /// Original INI::loadDirectory loads direct children first, then all descendants.
    pub fn ini_load_order(&self, directory: &str) -> Result<Vec<String>> {
        let prefix = format!("{}/", normalize_path(directory)?);
        let mut paths: Vec<_> = self
            .files
            .keys()
            .filter(|p| p.starts_with(&prefix) && p.ends_with(".ini"))
            .cloned()
            .collect();
        paths.sort_by_key(|p| (p[prefix.len()..].contains('/'), p.clone()));
        Ok(paths)
    }
}
