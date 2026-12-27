//! Source order: the mod's loose files, the mod's BIGs in reverse sorted order, Zero
//! Hour loose files, sorted Zero Hour BIGs, sorted Generals BIGs. First archive
//! wins, except that a later mod BIG overrides an earlier one (`loadMods` loads them
//! with overwrite); duplicate entries inside one BIG use the final entry.
use crate::{
    Error, Result,
    big::{BigArchive, Entry, MAX_READ_BYTES},
    install::{ContentFile, Installation, Kind, Root},
    normalize_path,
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

/// The virtual folder of the player's own maps.
pub const USER_MAPS: &str = "user/maps/";
/// The virtual folder of `assets/Overrides` (`Installation::with_overrides`).
pub const OVERRIDES: &str = "overrides/";

pub struct VirtualFileSystem {
    files: BTreeMap<String, Vec<Source>>,
    archives: BTreeMap<PathBuf, BigArchive>,
    user_maps: Option<PathBuf>,
}

impl VirtualFileSystem {
    /// A file system without files (synthetic tests).
    pub fn empty() -> Self {
        Self {
            files: BTreeMap::new(),
            archives: BTreeMap::new(),
            user_maps: None,
        }
    }
    pub fn mount(install: &Installation) -> Result<Self> {
        let files = install.files()?;
        let mut vfs = Self::empty();
        let mut files: Vec<_> = files.iter().collect();
        files.sort_by_key(|f| (f.root, normalize_path(&f.path).unwrap_or_default()));
        // loadBigFilesFromDirectory goes through the sorted names with overwrite, so
        // the last mod BIG wins.
        let mods = files.iter().take_while(|f| f.root == Root::Mod).count();
        files[..mods].reverse();
        // The mod comes first: its loose files (such as its movies), then its BIGs.
        // Only the Zero Hour working directory participates in local file lookup; its
        // loose files (a player's tweaked GameData.ini) stand behind the mod, so a mod
        // keeps its own definitions, then come the Zero Hour and Generals BIGs.
        let loose = |f: &&&ContentFile| f.kind == Kind::Loose && f.root != Root::Generals;
        let archive = |f: &&&ContentFile| f.kind == Kind::Archive;
        let (modded, stock): (Vec<_>, Vec<_>) = files.iter().partition(|f| f.root == Root::Mod);
        let order = (modded.iter().filter(loose))
            .chain(modded.iter().filter(archive))
            .chain(stock.iter().filter(loose))
            .chain(stock.iter().filter(archive));
        for f in order {
            if f.kind == Kind::Loose {
                let path = normalize_path(&f.path)?;
                // The player's overrides keep their own folder, loaded last by name.
                let path = match f.root {
                    Root::Overrides => format!("{OVERRIDES}{path}"),
                    _ => path,
                };
                vfs.files.entry(path).or_default().push(Source {
                    root: f.root,
                    file: f.path.clone(),
                    kind: f.kind,
                    offset: 0,
                    size: f.size,
                    physical: install.physical_path(f)?,
                });
                continue;
            }
            let physical = install.physical_path(f)?;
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

    /// `MapCache::getUserMapDir`: every file of each `<dir>/<folder>/` reads as
    /// `user/maps/<folder>/<file>` (the map, its TGA preview, map.ini and map.str).
    /// The folder is read on each lookup, so maps added later (a map transfer) appear.
    pub fn set_user_maps(&mut self, dir: PathBuf) {
        self.user_maps = Some(dir);
    }
    pub fn user_maps(&self) -> Option<&std::path::Path> {
        self.user_maps.as_deref()
    }
    /// The user map folder's files, by virtual path.
    fn user_files(&self) -> BTreeMap<String, Source> {
        let mut out = BTreeMap::new();
        let Some(folders) = self
            .user_maps
            .as_ref()
            .and_then(|d| std::fs::read_dir(d).ok())
        else {
            return out;
        };
        for folder in folders.flatten() {
            let Ok(files) = std::fs::read_dir(folder.path()) else {
                continue;
            };
            let folder = folder.file_name().to_string_lossy().into_owned();
            for file in files.flatten() {
                let Ok(meta) = file.metadata() else { continue };
                let name = file.file_name().to_string_lossy().into_owned();
                let Ok(path) = normalize_path(&format!("{USER_MAPS}{folder}/{name}")) else {
                    continue;
                };
                if !meta.is_file() {
                    continue;
                }
                out.insert(
                    path,
                    Source {
                        root: Root::User,
                        file: file.path().display().to_string(),
                        kind: Kind::Loose,
                        offset: 0,
                        size: meta.len(),
                        physical: file.path(),
                    },
                );
            }
        }
        out
    }

    pub fn list(&self, prefix: &str) -> Result<Vec<VirtualFile>> {
        let prefix = if prefix.is_empty() {
            String::new()
        } else {
            normalize_path(prefix)?
        };
        let mut out: Vec<VirtualFile> = self
            .files
            .iter()
            .filter(|(p, _)| p.starts_with(&prefix))
            .map(|(p, s)| VirtualFile {
                path: p.clone(),
                winner: s[0].clone(),
                shadowed: s[1..].to_vec(),
            })
            .collect();
        if USER_MAPS.starts_with(&prefix) || prefix.starts_with(USER_MAPS) {
            out.extend(
                (self.user_files().into_iter())
                    .filter(|(p, _)| p.starts_with(&prefix))
                    .map(|(path, winner)| VirtualFile {
                        path,
                        winner,
                        shadowed: vec![],
                    }),
            );
            out.sort_by(|a, b| a.path.cmp(&b.path));
        }
        Ok(out)
    }

    pub fn source(&self, path: &str) -> Result<Source> {
        let normalized = normalize_path(path)?;
        let found = if normalized.starts_with(USER_MAPS) {
            self.user_files().remove(&normalized)
        } else {
            self.files.get(&normalized).map(|v| v[0].clone())
        };
        found.ok_or_else(|| Error(format!("virtual file not found: {path}")))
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
