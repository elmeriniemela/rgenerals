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

/// `GameTextManager::init`: `data/generals.str` when there is one (a mod's text
/// file; the release game reads it first), else `data/english/generals.csf`. The
/// string file's bytes are characters as they are (`translateCopy`).
pub fn game_text(vfs: &crate::vfs::VirtualFileSystem) -> BTreeMap<String, String> {
    if let Ok(bytes) = vfs.read("data/generals.str") {
        let text: String = bytes.iter().map(|&b| char::from(b)).collect();
        return parse_map_strings(&text);
    }
    vfs.read("data/english/generals.csf")
        .ok()
        .and_then(|bytes| parse(&bytes).ok())
        .unwrap_or_default()
}

/// `GameTextManager::parseMapStringFile`: a map's map.str, label then a quoted string
/// (`\n` escapes, runs of spaces collapsed) up to END; `//` lines are comments.
/// Labels are lowercased.
pub fn parse_map_strings(text: &str) -> BTreeMap<String, String> {
    let mut table = BTreeMap::new();
    let mut lines = text.lines().map(str::trim);
    while let Some(label) = lines.next() {
        if label.is_empty() || label.starts_with("//") {
            continue;
        }
        let mut value: Option<String> = None;
        let mut quoted: Option<String> = None;
        for line in lines.by_ref() {
            if let Some(q) = &mut quoted {
                q.push('\n');
                match line.split_once('"') {
                    Some((head, _)) => {
                        q.push_str(head);
                        value.get_or_insert(std::mem::take(q));
                        quoted = None;
                    }
                    None => q.push_str(line),
                }
            } else if let Some(rest) = line.strip_prefix('"') {
                match rest.split_once('"') {
                    Some((text, _)) => {
                        value.get_or_insert(text.to_owned());
                    }
                    None => quoted = Some(rest.to_owned()),
                }
            } else if line.eq_ignore_ascii_case("END") {
                break;
            }
        }
        let text = value
            .unwrap_or_default()
            .replace("\\n", "\n")
            .replace("\\\\", "\\");
        let text = text
            .split(' ')
            .filter(|w| !w.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        table.insert(label.to_ascii_lowercase(), text);
    }
    table
}

#[cfg(test)]
mod map_string_tests {
    use super::*;

    /// Source-derived: labels, quoted strings with escapes, comments and END.
    #[test]
    fn map_strings_read_labels_and_quotes() {
        let t = parse_map_strings(
            "// comment\nMAP:MyMap\n\"My  Map\\nTwo\"\nEND\n\nOBJ:Two\n\"a\nb\"\nEND\n",
        );
        assert_eq!(t["map:mymap"], "My Map\nTwo");
        assert_eq!(t["obj:two"], "a\nb");
    }
}
