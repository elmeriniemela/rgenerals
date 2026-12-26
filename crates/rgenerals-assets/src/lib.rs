//! Read-only access to original game content. No renderer or platform services.
pub mod big;
pub mod bink;
pub mod csf;
pub mod data;
pub mod ini;
pub mod install;
pub mod langdata;
pub mod map;
pub mod mp3;
pub mod texture;
pub mod vfs;
pub mod w3d;
pub mod wav;
pub mod wnd;

use std::{fmt, io};

#[derive(Debug)]
pub struct Error(pub String);
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self(e.to_string())
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self(e.to_string())
    }
}
pub type Result<T> = std::result::Result<T, Error>;

/// English Windows content uses ASCII case folding and either path separator.
/// Reject host-absolute paths and parent traversal before resolving any files.
pub fn normalize_path(path: &str) -> Result<String> {
    if path.starts_with(['/', '\\']) || path.contains([':', '\0']) {
        return Err(Error(format!("invalid virtual path: {path:?}")));
    }
    let mut parts = Vec::new();
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => return Err(Error(format!("parent traversal in path: {path:?}"))),
            p => parts.push(p.to_ascii_lowercase()),
        }
    }
    if parts.is_empty() {
        return Err(Error("empty virtual path".into()));
    }
    Ok(parts.join("/"))
}
