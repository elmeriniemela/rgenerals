//! Original rotating-add checksums, NOT polynomial CRC32.
//! Translated from Common/CRC.h and System/XferCRC.cpp.
//! Original source copyright Electronic Arts; see docs/LICENSE.md and docs/NOTICE.md.

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Crc(u32);
impl Crc {
    pub fn update(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = self.0.rotate_left(1).wrapping_add(u32::from(b));
        }
    }
    pub fn value(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct XferCrc(u32);
impl XferCrc {
    /// Call boundaries matter: each call pads its own trailing partial word.
    /// Full words are interpreted in network order, but the original swaps the
    /// leftover word twice. Preserve that quirk rather than unifying the paths.
    pub fn update(&mut self, bytes: &[u8]) {
        let (words, remainder) = bytes.as_chunks::<4>();
        for word in words {
            self.add(u32::from_be_bytes(*word));
        }
        if !remainder.is_empty() {
            let mut padded = [0u8; 4];
            padded[..remainder.len()].copy_from_slice(remainder);
            self.add(u32::from_le_bytes(padded));
        }
    }
    fn add(&mut self, word: u32) {
        self.0 = self.0.rotate_left(1).wrapping_add(word);
    }
    pub fn value(self) -> u32 {
        self.0.swap_bytes()
    }
}
