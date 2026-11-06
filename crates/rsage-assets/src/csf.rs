//! Compiled string file (`Data/English/generals.csf`): the original `GameTextManager`
//! reader. Labels are case-insensitive; every text is UTF-16 with inverted bits.
use crate::{Error, Result};
use std::collections::BTreeMap;

fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    let slice = bytes
        .get(at..at + 4)
        .ok_or_else(|| Error("truncated CSF".into()))?;
    Ok(u32::from_le_bytes(slice.try_into().unwrap()))
}

/// Read the label -> first string table, labels lowercased.
pub fn parse(bytes: &[u8]) -> Result<BTreeMap<String, String>> {
    if bytes.get(..4) != Some(b" FSC") {
        return Err(Error("not a CSF file".into()));
    }
    let count = u32_at(bytes, 8)?;
    let mut at = 24;
    let mut table = BTreeMap::new();
    for _ in 0..count {
        if bytes.get(at..at + 4) != Some(b" LBL") {
            return Err(Error("CSF label chunk expected".into()));
        }
        let strings = u32_at(bytes, at + 4)?;
        let length = u32_at(bytes, at + 8)? as usize;
        at += 12;
        let label = bytes
            .get(at..at + length)
            .ok_or_else(|| Error("truncated CSF label".into()))?;
        let label = String::from_utf8_lossy(label).to_ascii_lowercase();
        at += length;
        for index in 0..strings {
            let wide = bytes.get(at..at + 4) == Some(b"WRTS");
            if !wide && bytes.get(at..at + 4) != Some(b" RTS") {
                return Err(Error("CSF string chunk expected".into()));
            }
            let units = u32_at(bytes, at + 4)? as usize;
            at += 8;
            let raw = bytes
                .get(at..at + units * 2)
                .ok_or_else(|| Error("truncated CSF string".into()))?;
            let text: Vec<u16> = raw
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| !u16::from_le_bytes(*c))
                .collect();
            at += units * 2;
            if wide {
                at += 4 + u32_at(bytes, at)? as usize;
            }
            if index == 0 {
                table.insert(label.clone(), String::from_utf16_lossy(&text));
            }
        }
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_inverted_utf16_labels() {
        let mut file = b" FSC".to_vec();
        for v in [3u32, 1, 1, 0, 0] {
            file.extend(v.to_le_bytes());
        }
        file.extend(b" LBL");
        file.extend(1u32.to_le_bytes());
        file.extend(5u32.to_le_bytes());
        file.extend(b"A:Ok_");
        file.extend(b" RTS");
        file.extend(2u32.to_le_bytes());
        for unit in "Go".encode_utf16() {
            file.extend((!unit).to_le_bytes());
        }
        assert_eq!(super::parse(&file).unwrap()["a:ok_"], "Go");
        assert!(super::parse(b"nope").is_err());
    }
}
