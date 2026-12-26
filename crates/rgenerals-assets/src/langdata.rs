//! `LanguageFilter`: the bad word list of `langdata.dat` (UTF-16 words separated by
//! spaces, each character XORed with 0x5555) and `filterLine`, which stars out every
//! listed word of a line, also when spelled with the `unHaxor` substitutions.
use std::collections::BTreeSet;
use std::sync::Arc;

/// `BadWordFileName`.
pub const FILE: &str = "langdata.dat";
/// LANGUAGE_XOR_KEY.
const XOR: u16 = 0x5555;
/// `filterLine`'s token delimiters.
const DELIMITERS: &str = " ;,.!?:=\\/><`~()&^%#\n\t";
/// `ignoredChars`: dropped by `unHaxor`.
const IGNORED: &str = "-_*'\"";

/// The loaded word list (`m_wordList`), compared without case (`compareNoCase`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LanguageFilter {
    words: Arc<BTreeSet<String>>,
}
impl LanguageFilter {
    /// `LanguageFilter::init` over the file's bytes: `readWord` splits at spaces, a
    /// trailing odd byte ends the list, and empty words are skipped.
    pub fn parse(bytes: &[u8]) -> Self {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect();
        let mut words = BTreeSet::new();
        for word in units.split(|&u| u == u16::from(b' ')) {
            if word.is_empty() {
                continue;
            }
            let plain: Vec<u16> = word.iter().map(|&u| u ^ XOR).collect();
            let text = String::from_utf16_lossy(&plain);
            words.insert(fold(&un_haxor(&text)));
        }
        Self {
            words: Arc::new(words),
        }
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    /// The listed words in their `unHaxor`, lowercase form.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.words.iter().map(String::as_str)
    }
    /// `filterLine`: each token between the delimiters whose `unHaxor` form is a listed
    /// word has its original length starred, at the token's first occurrence in the
    /// line as filtered so far (`wcsstr` over the buffer).
    pub fn filter_line(&self, line: &str) -> String {
        let mut buf: Vec<char> = line.chars().collect();
        for token in line
            .split(|c| DELIMITERS.contains(c))
            .filter(|t| !t.is_empty())
        {
            let token_chars: Vec<char> = token.chars().collect();
            let Some(at) = buf
                .windows(token_chars.len())
                .position(|w| w == token_chars.as_slice())
            else {
                continue;
            };
            if self.words.contains(&fold(&un_haxor(token))) {
                for c in &mut buf[at..at + token_chars.len()] {
                    *c = '*';
                }
            }
        }
        buf.into_iter().collect()
    }
}
/// `compareNoCase`'s folding.
fn fold(word: &str) -> String {
    word.chars().flat_map(char::to_lowercase).collect()
}
/// `LanguageFilter::unHaxor`: "ph" reads as f, digits and symbols as the letters they
/// stand for, and the ignored characters drop.
pub fn un_haxor(word: &str) -> String {
    let chars: Vec<char> = word.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            'p' | 'P' if matches!(chars.get(i + 1), Some('h' | 'H')) => {
                out.push('f');
                i += 1;
            }
            '1' => out.push('l'),
            '3' => out.push('e'),
            '4' | '@' => out.push('a'),
            '5' | '$' => out.push('s'),
            '6' => out.push('b'),
            '7' | '+' => out.push('t'),
            '0' => out.push('o'),
            _ if IGNORED.contains(c) => {}
            _ => out.push(c),
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file's layout: XORed words between raw spaces (`readWord` splits before
    /// decoding).
    fn encoded(words: &[&str]) -> Vec<u8> {
        let mut bytes = vec![];
        for (i, word) in words.iter().enumerate() {
            if i > 0 {
                bytes.extend(u16::from(b' ').to_le_bytes());
            }
            bytes.extend(word.encode_utf16().flat_map(|u| (u ^ XOR).to_le_bytes()));
        }
        bytes
    }

    /// Synthetic LanguageFilter: words are decoded with the XOR key and matched without
    /// case through unHaxor; a match stars the token's own length at its first
    /// occurrence, and delimiters split tokens.
    #[test]
    fn filter_stars_listed_words_and_their_spellings() {
        let bytes = encoded(&["darn", "phooey"]);
        let filter = LanguageFilter::parse(&bytes);
        assert_eq!(filter.filter_line("Oh DARN it"), "Oh **** it");
        assert_eq!(filter.filter_line("d4rn!fooey"), "****!*****");
        assert_eq!(filter.filter_line("d-a-r-n, darnit"), "*******, darnit");
        assert_eq!(filter.filter_line("pHooey"), "******");
        assert_eq!(un_haxor("$+0p"), "stop");
    }
}
