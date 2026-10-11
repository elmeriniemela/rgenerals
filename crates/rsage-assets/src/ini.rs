//! INI line processing and token cursors, translated from INI.cpp.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.
//! Domain-specific block schemas and inheritance are intentionally not parsed here.
use crate::{Error, Result};
use serde::Serialize;

pub const MAX_LINE_BYTES: usize = 1028;
pub const DEFAULT_SEPARATORS: &str = " \n\r\t=";
pub const PERCENT_SEPARATORS: &str = " \n\r\t=%";
pub const COLON_SEPARATORS: &str = " \n\r\t=:";
pub const QUOTE_SEPARATORS: &str = "\"\n=";

#[derive(Debug, Serialize)]
pub struct Line {
    pub number: usize,
    /// Original whitespace is preserved, including CR converted to a space.
    pub text: String,
    /// Original single-byte encoding; use these bytes for XferCRC, not UTF-8 text.
    pub checksum_bytes: Vec<u8>,
}

pub fn lines(bytes: &[u8], filename: &str) -> Result<Vec<Line>> {
    bytes
        .split(|&b| b == b'\n')
        .enumerate()
        .map(|(i, raw)| {
            if raw.len() >= MAX_LINE_BYTES {
                return Err(Error(format!(
                    "{filename}:{}: line exceeds original INI buffer",
                    i + 1
                )));
            }
            let checksum_bytes: Vec<u8> = raw
                .iter()
                .take_while(|&&b| b != b';' && b != 0)
                .map(|&b| if b > 0 && b < 32 { b' ' } else { b })
                .collect();
            let text = checksum_bytes.iter().map(|&b| char::from(b)).collect();
            Ok(Line {
                number: i + 1,
                text,
                checksum_bytes,
            })
        })
        .collect()
}

/// Like strtok, the delimiter set may change between successive calls.
pub struct Tokens<'a> {
    remaining: &'a str,
}
impl<'a> Tokens<'a> {
    pub fn new(line: &'a str) -> Self {
        Self { remaining: line }
    }
    pub fn next_with(&mut self, separators: &str) -> Option<&'a str> {
        self.remaining = self
            .remaining
            .trim_start_matches(|c| separators.contains(c));
        if self.remaining.is_empty() {
            return None;
        }
        let end = self
            .remaining
            .find(|c| separators.contains(c))
            .unwrap_or(self.remaining.len());
        let result = &self.remaining[..end];
        self.remaining = if end == self.remaining.len() {
            ""
        } else {
            let delimiter = self.remaining[end..].chars().next().unwrap().len_utf8();
            &self.remaining[end + delimiter..]
        };
        Some(result)
    }
}
impl<'a> Iterator for Tokens<'a> {
    type Item = &'a str;
    fn next(&mut self) -> Option<Self::Item> {
        self.next_with(DEFAULT_SEPARATORS)
    }
}

/// sscanf("%d") accepts a decimal prefix, including in tokens such as "12ms".
pub fn scan_int(token: &str) -> Result<i32> {
    let (negative, digits) = integer_prefix(token)?;
    let magnitude: i64 = digits
        .parse()
        .map_err(|_| Error(format!("integer overflow: {token}")))?;
    i32::try_from(if negative { -magnitude } else { magnitude })
        .map_err(|_| Error(format!("integer overflow: {token}")))
}

pub fn scan_unsigned_int(token: &str) -> Result<u32> {
    let (negative, digits) = integer_prefix(token)?;
    let magnitude: u32 = digits
        .parse()
        .map_err(|_| Error(format!("unsigned integer overflow: {token}")))?;
    Ok(if negative {
        magnitude.wrapping_neg()
    } else {
        magnitude
    })
}

fn integer_prefix(token: &str) -> Result<(bool, &str)> {
    let trimmed = token.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let negative = trimmed.starts_with('-');
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let end = unsigned.bytes().take_while(u8::is_ascii_digit).count();
    if end == 0 {
        return Err(Error(format!("invalid integer: {token}")));
    }
    Ok((negative, &unsigned[..end]))
}

pub fn scan_bool(token: &str) -> Result<bool> {
    if token.eq_ignore_ascii_case("yes") {
        Ok(true)
    } else if token.eq_ignore_ascii_case("no") {
        Ok(false)
    } else {
        Err(Error(format!("expected Yes or No: {token}")))
    }
}

/// Decimal scanf-style prefix parsing. Exotic CRT forms are rejected explicitly
/// until Windows CRT reference tests establish their exact semantics.
pub fn scan_real(token: &str) -> Result<f32> {
    let token = token.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = token.as_bytes();
    let mut i = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    if token[i..].starts_with("0x") || token[i..].starts_with("0X") {
        return Err(Error("hexadecimal INI floats are not verified".into()));
    }
    let start = i;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let mut digits = i - start;
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        digits += i - start;
    }
    if digits == 0 {
        return Err(Error(format!("unsupported or invalid INI float: {token}")));
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        let start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return Err(Error(format!("incomplete INI float exponent: {token}")));
        }
    }
    token[..i]
        .parse::<f32>()
        .map_err(|_| Error(format!("invalid INI float: {token}")))
}

pub fn scan_percent(token: &str) -> Result<f32> {
    Ok(scan_real(token)? / 100.0)
}
