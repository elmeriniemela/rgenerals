//! RIFF WAVE play lengths (the speech and sound files' `getFileLengthMS`).

/// The play length in milliseconds of a WAVE file of `size` bytes whose first bytes
/// are `head` (through the `data` chunk header): the `fact` sample count when present,
/// else PCM bytes over the byte rate, else IMA ADPCM blocks of `samplesPerBlock`.
pub fn duration_ms(head: &[u8], size: u64) -> Option<u32> {
    if head.len() < 12 || &head[..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        return None;
    }
    let u16_at = |i: usize| head.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |i: usize| {
        head.get(i..i + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let (mut format, mut rate, mut byte_rate, mut block, mut per_block) = (0, 0, 0, 0, 0);
    let mut samples = None;
    let mut at = 12;
    while let (Some(id), Some(len)) = (head.get(at..at + 4), u32_at(at + 4)) {
        let body = at + 8;
        match id {
            b"fmt " => {
                format = u16_at(body)?;
                rate = u32_at(body + 4)?;
                byte_rate = u32_at(body + 8)?;
                block = u16_at(body + 12)?;
                per_block = if len >= 20 { u16_at(body + 18)? } else { 0 };
            }
            b"fact" => samples = u32_at(body),
            b"data" => {
                let data = u64::from(len).min(size.saturating_sub(body as u64));
                let samples = match (samples, format) {
                    (Some(n), _) if format != 1 => u64::from(n),
                    (_, 0x11) if block > 0 && per_block > 0 => {
                        let blocks = data.div_ceil(u64::from(block));
                        blocks * u64::from(per_block)
                    }
                    _ => {
                        return u32::try_from(data * 1000 / u64::from(byte_rate).max(1)).ok();
                    }
                };
                return u32::try_from(samples * 1000 / u64::from(rate).max(1)).ok();
            }
            _ => {}
        }
        at = body + len as usize + (len as usize & 1);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(
        format: u16,
        rate: u32,
        byte_rate: u32,
        block: u16,
        extra: &[u8],
        data: u32,
    ) -> Vec<u8> {
        let mut fmt = vec![];
        fmt.extend(format.to_le_bytes());
        fmt.extend(1u16.to_le_bytes());
        fmt.extend(rate.to_le_bytes());
        fmt.extend(byte_rate.to_le_bytes());
        fmt.extend(block.to_le_bytes());
        fmt.extend(4u16.to_le_bytes());
        fmt.extend(extra);
        let mut w = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        w.extend((fmt.len() as u32).to_le_bytes());
        w.extend(fmt);
        w.extend(b"data");
        w.extend(data.to_le_bytes());
        w
    }

    /// Synthetic: PCM by byte rate, IMA ADPCM by whole blocks.
    #[test]
    fn lengths_follow_pcm_bytes_and_adpcm_blocks() {
        let pcm = wave(1, 22_050, 44_100, 2, &[], 44_100);
        assert_eq!(duration_ms(&pcm, pcm.len() as u64 + 44_100), Some(1000));
        // 1,017 samples per 512-byte block: 43 blocks at 22.05 kHz.
        let adpcm = wave(0x11, 22_050, 11_100, 512, &[2, 0, 0xF9, 0x03], 512 * 43);
        assert_eq!(
            duration_ms(&adpcm, adpcm.len() as u64 + 512 * 43),
            Some(1983)
        );
        assert_eq!(duration_ms(b"RIFF", 4), None);
    }
}
