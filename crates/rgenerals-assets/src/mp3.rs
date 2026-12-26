//! MPEG audio stream length from its first frame header, for the music tracks the
//! scripts wait on (MilesAudioManager::hasMusicTrackCompleted counts finished plays).
//! A Xing/Info or VBRI header gives the frame count; otherwise the stream is constant
//! bit rate and its length follows from the byte count.

/// Kilobits per second by MPEG-1 layer (I, II, III), then MPEG-2/2.5 (I, II/III).
const BITRATES: [[u32; 15]; 5] = [
    [
        0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
    ],
    [
        0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
    ],
    [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ],
    [
        0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
    ],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

struct Header {
    mpeg1: bool,
    layer: u8,
    bitrate: u32,
    rate: u32,
    mono: bool,
}
impl Header {
    fn parse(b: &[u8]) -> Option<Header> {
        if b.len() < 4 || b[0] != 0xFF || b[1] & 0xE0 != 0xE0 {
            return None;
        }
        let version = (b[1] >> 3) & 3;
        let layer = 4 - ((b[1] >> 1) & 3);
        let (bitrate, rate) = ((b[2] >> 4) as usize, ((b[2] >> 2) & 3) as usize);
        if version == 1 || layer == 4 || bitrate == 0 || bitrate == 15 || rate == 3 {
            return None;
        }
        let mpeg1 = version == 3;
        let table = match (mpeg1, layer) {
            (true, l) => l as usize - 1,
            (false, 1) => 3,
            (false, _) => 4,
        };
        let base = [44100, 48000, 32000][rate];
        Some(Header {
            mpeg1,
            layer,
            bitrate: BITRATES[table][bitrate] * 1000,
            rate: base >> [2, 0, 1, 0][version as usize],
            mono: b[3] >> 6 == 3,
        })
    }
    fn samples(&self) -> u32 {
        match (self.layer, self.mpeg1) {
            (1, _) => 384,
            (3, false) => 576,
            _ => 1152,
        }
    }
}

/// The play length in milliseconds of an MPEG audio file of `size` bytes whose first
/// bytes are `head` (an ID3v2 tag and the first frame).
pub fn duration_ms(head: &[u8], size: u64) -> Option<u32> {
    let mut start = 0usize;
    if head.len() >= 10 && &head[..3] == b"ID3" {
        let tag = head[6..10]
            .iter()
            .fold(0usize, |n, &b| (n << 7) | usize::from(b & 0x7F));
        start = 10 + tag + if head[5] & 0x10 != 0 { 10 } else { 0 };
    }
    let (at, h) = (start..head.len().saturating_sub(4))
        .find_map(|i| Header::parse(&head[i..]).map(|h| (i, h)))?;
    let frame = &head[at..];
    let side = match (h.mpeg1, h.mono) {
        (true, false) => 32,
        (true, true) | (false, false) => 17,
        (false, true) => 9,
    };
    let word = |i: usize| {
        frame
            .get(i..i + 4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    };
    let tag = frame.get(4 + side..8 + side);
    let frames = if tag == Some(b"Xing") || tag == Some(b"Info") {
        word(8 + side)
            .filter(|flags| flags & 1 != 0)
            .and(word(12 + side))
    } else if frame.get(36..40) == Some(b"VBRI") {
        word(50)
    } else {
        None
    };
    let ms = match frames {
        Some(n) => u64::from(n) * u64::from(h.samples()) * 1000 / u64::from(h.rate),
        None => size.checked_sub(at as u64)? * 8000 / u64::from(h.bitrate),
    };
    u32::try_from(ms).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic: a constant bit rate stream behind an ID3v2 tag, and a Xing count.
    #[test]
    fn lengths_follow_the_byte_count_or_the_frame_count() {
        // MPEG-1 layer III, 192 kbit/s, 44.1 kHz, joint stereo.
        let header = [0xFF, 0xFB, 0xB0, 0x44];
        let mut head = b"ID3\x03\x00\x00\x00\x00\x00\x0A".to_vec();
        head.extend([0; 10]);
        head.extend(header);
        head.extend([0; 600]);
        // 24,000 bytes of frames at 24,000 bytes per second.
        assert_eq!(duration_ms(&head, 20 + 24_000), Some(1000));
        let mut xing = header.to_vec();
        xing.extend([0; 32]);
        xing.extend(b"Xing");
        xing.extend(1u32.to_be_bytes());
        xing.extend(100u32.to_be_bytes());
        // 100 frames of 1,152 samples at 44.1 kHz.
        assert_eq!(duration_ms(&xing, 1_000_000), Some(2612));
        assert_eq!(duration_ms(&[0; 64], 64), None);
    }
}
