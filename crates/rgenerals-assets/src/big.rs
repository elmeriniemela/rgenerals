//! BIGF reader, based on Win32BIGFileSystem::openArchiveFile.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
use crate::{Error, Result, normalize_path};
use serde::Serialize;
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_READ_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    pub path: String,
    pub offset: u64,
    pub size: u64,
}

#[derive(Debug)]
pub struct BigArchive {
    pub path: PathBuf,
    pub size: u64,
    pub declared_size: u32,
    pub index_end: u32,
    pub entries: Vec<Entry>,
    file: Mutex<File>,
}

impl BigArchive {
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let file = File::open(path).map_err(|e| Error(format!("{}: {e}", path.display())))?;
        let size = file.metadata()?.len();
        let mut reader = BufReader::new(file);
        let mut header = [0u8; 16];
        reader.read_exact(&mut header)?;
        if &header[..4] != b"BIGF" {
            return Err(Error(format!("{}: expected BIGF", path.display())));
        }
        // Unlike directory integers, the declared archive length is little endian.
        let declared_size = u32::from_le_bytes(header[4..8].try_into().unwrap());
        let count = u32::from_be_bytes(header[8..12].try_into().unwrap()) as u64;
        let index_end = u32::from_be_bytes(header[12..16].try_into().unwrap());
        let end = u64::from(index_end);
        if !(16..=size).contains(&end) || end > MAX_INDEX_BYTES || count > (end - 16) / 9 {
            return Err(Error(format!(
                "{}: invalid BIG directory bounds",
                path.display()
            )));
        }
        let mut index = reader.take(end - 16);
        let mut entries = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let mut numbers = [0u8; 8];
            index.read_exact(&mut numbers)?;
            let offset = u32::from_be_bytes(numbers[..4].try_into().unwrap()) as u64;
            let length = u32::from_be_bytes(numbers[4..].try_into().unwrap()) as u64;
            let mut name = Vec::new();
            // Bound each name independently as well as the complete directory.
            index.by_ref().take(4097).read_until(0, &mut name)?;
            if name.last() != Some(&0) {
                return Err(Error("unterminated or oversized BIG filename".into()));
            }
            name.pop();
            let original: String = name.iter().map(|&b| char::from(b)).collect();
            let virtual_path = normalize_path(&original)?;
            if offset.checked_add(length).is_none_or(|v| v > size) || (length > 0 && offset < end) {
                return Err(Error(format!(
                    "{}: invalid entry bounds for {original}",
                    path.display()
                )));
            }
            entries.push(Entry {
                path: virtual_path,
                offset,
                size: length,
            });
        }
        // Source ignores the declared size; retain it for diagnostics rather than rejecting it.
        Ok(Self {
            path: path.to_owned(),
            size,
            declared_size,
            index_end,
            entries,
            file: Mutex::new(index.into_inner().into_inner()),
        })
    }

    pub fn read(&self, entry: &Entry) -> Result<Vec<u8>> {
        if entry.size > MAX_READ_BYTES {
            return Err(Error("entry exceeds in-memory limit; use copy_to".into()));
        }
        let mut bytes = Vec::with_capacity(entry.size as usize);
        self.copy_to(entry, &mut bytes)?;
        Ok(bytes)
    }

    pub fn copy_to(&self, entry: &Entry, output: &mut impl Write) -> Result<u64> {
        if entry
            .offset
            .checked_add(entry.size)
            .is_none_or(|end| end > self.size)
        {
            return Err(Error("entry lies outside archive".into()));
        }
        let mut file = self
            .file
            .lock()
            .map_err(|_| Error("archive read lock poisoned".into()))?;
        file.seek(SeekFrom::Start(entry.offset))?;
        let copied = std::io::copy(&mut (&mut *file).take(entry.size), output)?;
        if copied != entry.size {
            return Err(Error("archive was truncated after indexing".into()));
        }
        Ok(copied)
    }
}
