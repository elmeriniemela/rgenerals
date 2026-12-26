//! Windows RIFF ANI/CUR subset used by the installed stock cursors.
pub struct Frame {
    pub rgba: Vec<u8>,
    pub width: u16,
    pub height: u16,
    pub hotspot: [u16; 2],
}
pub struct Animation {
    pub frames: Vec<Frame>,
    /// Frame index and duration in Windows jiffies (1/60 second).
    pub steps: Vec<(usize, u32)>,
}
fn word(b: &[u8], o: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        b.get(o..o + 4)
            .ok_or("truncated ANI word")?
            .try_into()
            .unwrap(),
    ))
}
fn short(b: &[u8], o: usize) -> Result<u16, String> {
    Ok(u16::from_le_bytes(
        b.get(o..o + 2)
            .ok_or("truncated CUR word")?
            .try_into()
            .unwrap(),
    ))
}
type Chunk<'a> = (&'a [u8], &'a [u8]);
fn chunks(mut b: &[u8]) -> Result<Vec<Chunk<'_>>, String> {
    let mut out = Vec::new();
    while !b.is_empty() {
        let len = word(b, 4)? as usize;
        let data = b.get(8..8 + len).ok_or("truncated ANI chunk")?;
        out.push((&b[..4], data));
        b = b
            .get(8 + len + (len & 1)..)
            .ok_or("truncated ANI padding")?;
    }
    Ok(out)
}
pub fn decode(b: &[u8]) -> Result<Animation, String> {
    if b.len() > 2 * 1024 * 1024 || b.get(..4) != Some(b"RIFF") || b.get(8..12) != Some(b"ACON") {
        return Err("unsupported ANI header/size".into());
    }
    // Stock files count the RIFF header in the size, unlike standard RIFF.
    let declared = word(b, 4)? as usize;
    if declared + 8 != b.len() && declared != b.len() {
        return Err("ANI length mismatch".into());
    }
    let parts = chunks(&b[12..])?;
    let header = parts
        .iter()
        .find(|(id, _)| *id == b"anih")
        .ok_or("missing ANI header")?
        .1;
    if header.len() != 36 || word(header, 0)? != 36 || word(header, 32)? & 1 == 0 {
        return Err("unsupported ANI frame format".into());
    }
    let frame_count = word(header, 4)? as usize;
    let step_count = word(header, 8)? as usize;
    if frame_count == 0 || frame_count > 256 || step_count == 0 || step_count > 4096 {
        return Err("ANI frame/step limit".into());
    }
    let mut frames = Vec::new();
    for (id, data) in &parts {
        if *id == b"LIST" && data.get(..4) == Some(b"fram") {
            for (id, data) in chunks(&data[4..])? {
                if id == b"icon" {
                    frames.push(cur(data)?);
                }
            }
        }
    }
    if frames.len() != frame_count {
        return Err("ANI frame count mismatch".into());
    }
    let sequence = parts
        .iter()
        .find(|(id, _)| *id == b"seq ")
        .map(|(_, data)| *data);
    let rates = parts
        .iter()
        .find(|(id, _)| *id == b"rate")
        .map(|(_, data)| *data);
    if sequence.is_some_and(|s| s.len() != step_count * 4)
        || rates.is_some_and(|s| s.len() != step_count * 4)
    {
        return Err("ANI sequence/rate length mismatch".into());
    }
    let mut steps = Vec::with_capacity(step_count);
    for i in 0..step_count {
        let frame = if word(header, 32)? & 2 != 0 {
            word(sequence.ok_or("missing ANI sequence")?, i * 4)? as usize
        } else {
            i
        };
        let rate = if let Some(rates) = rates {
            word(rates, i * 4)?
        } else {
            word(header, 28)?
        };
        if frame >= frame_count || rate == 0 {
            return Err("invalid ANI step".into());
        }
        steps.push((frame, rate));
    }
    Ok(Animation { frames, steps })
}
fn cur(b: &[u8]) -> Result<Frame, String> {
    if short(b, 0)? != 0 || short(b, 2)? != 2 || short(b, 4)? != 1 {
        return Err("unsupported CUR directory".into());
    }
    let hotspot = [short(b, 10)?, short(b, 12)?];
    let offset = word(b, 18)? as usize;
    let len = word(b, 14)? as usize;
    let dib = b
        .get(offset..offset.checked_add(len).ok_or("CUR size overflow")?)
        .ok_or("truncated CUR image")?;
    if word(dib, 0)? != 40 || short(dib, 12)? != 1 || short(dib, 14)? != 4 || word(dib, 16)? != 0 {
        return Err("unsupported CUR: require stock uncompressed 4-bit DIB".into());
    }
    let w = word(dib, 4)? as usize;
    let h = word(dib, 8)? as usize / 2;
    if w == 0
        || h == 0
        || w > 256
        || h > 256
        || word(dib, 8)? as usize != h * 2
        || hotspot[0] as usize >= w
        || hotspot[1] as usize >= h
    {
        return Err("CUR dimensions/hotspot limit".into());
    }
    let colors = word(dib, 32)? as usize;
    if colors != 0 && colors != 16 {
        return Err("unsupported CUR palette".into());
    }
    let palette = dib.get(40..104).ok_or("truncated CUR palette")?;
    let xor_stride = (w * 4).div_ceil(32) * 4;
    let and_stride = w.div_ceil(32) * 4;
    let xor = dib
        .get(104..104 + xor_stride * h)
        .ok_or("truncated CUR color mask")?;
    let and = dib
        .get(104 + xor_stride * h..104 + (xor_stride + and_stride) * h)
        .ok_or("truncated CUR alpha mask")?;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in (0..h).rev() {
        for x in 0..w {
            let index = (xor[y * xor_stride + x / 2] >> if x & 1 == 0 { 4 } else { 0 }) & 15;
            let p = &palette[index as usize * 4..];
            if and[y * and_stride + x / 8] & (0x80 >> (x & 7)) != 0 {
                // Stock transparent pixels have a black XOR mask. Windows'
                // destination inversion cannot be represented by an RGBA cursor.
                if p[..3] != [0, 0, 0] {
                    return Err("unsupported CUR destination inversion".into());
                }
                rgba.extend([0, 0, 0, 0]);
            } else {
                rgba.extend([p[2], p[1], p[0], 255]);
            }
        }
    }
    Ok(Frame {
        rgba,
        width: w as u16,
        height: h as u16,
        hotspot,
    })
}
