//! HCompressedAnimClass and TimeCoded/AdaptiveDeltaMotionChannelClass readers.
use super::*;

fn word(r: &mut Reader<'_>) -> Result<u16> {
    Ok(u16::from_le_bytes(r.take(2)?.try_into().unwrap()))
}
fn validate_kind(kind: u16, len: u16) -> Result<()> {
    if !matches!((kind, len), (0..=2, 1) | (6, 4)) {
        return Err(Error("unsupported compressed animation channel".into()));
    }
    Ok(())
}
fn timecode(r: &mut Reader<'_>, previous: Option<u32>, frames: u32) -> Result<u32> {
    let time = r.u32()?;
    let frame = time & 0x7fff_ffff;
    if frame >= frames || previous.is_some_and(|p| frame <= (p & 0x7fff_ffff)) {
        return Err(Error("compressed animation timecode order/range".into()));
    }
    Ok(time)
}
pub(super) fn decode(root: &Chunk<'_>) -> Result<Clip> {
    only(root, &[0x281, 0x282, 0x283])?;
    let mut r = Reader::new(root.one(0x281)?.data);
    let version = r.u32()?;
    if version != 1 {
        return Err(Error("unsupported compressed animation version".into()));
    }
    let name = r.name(16)?;
    let hierarchy = r.name(16)?;
    let frame_count = r.u32()?;
    let frame_rate = u32::from(word(&mut r)?);
    let flavor = word(&mut r)?;
    r.done()?;
    if frame_count == 0 || frame_count > 65_536 || frame_rate == 0 || frame_rate > 240 || flavor > 1
    {
        return Err(Error("compressed animation frame/rate/flavor limit".into()));
    }
    let mut channels = vec![];
    let mut bit_channels = vec![];
    let mut budget = MAX_VALUES;
    for chunk in root.children.iter().filter(|c| c.id != 0x281) {
        if channels.len() + bit_channels.len() >= 16_384 {
            return Err(Error("animation channel count limit".into()));
        }
        let mut r = Reader::new(chunk.data);
        let count = r.u32()? as usize;
        let pivot = word(&mut r)?;
        let len_or_kind = u16::from(r.take(1)?[0]);
        let kind_or_default = u16::from(r.take(1)?[0]);
        if count == 0 || count > frame_count as usize {
            return Err(Error("compressed animation sample count limit".into()));
        }
        if chunk.id == 0x283 {
            if len_or_kind != 0 {
                return Err(Error("unsupported compressed bit channel".into()));
            }
            let mut times = vec![];
            for _ in 0..count {
                times.push(timecode(&mut r, times.last().copied(), frame_count)?);
            }
            bit_channels.push(BitChannel {
                first: 0,
                last: (frame_count - 1) as u16,
                pivot,
                default: kind_or_default == 1,
                bits: vec![],
                timecodes: times,
                ignored_trailing_bytes: chunk.data.len() - r.pos,
            });
            continue;
        }
        let vector_len = len_or_kind;
        let kind = kind_or_default;
        validate_kind(kind, vector_len)?;
        let n = count * usize::from(vector_len);
        budget = budget
            .checked_sub(n)
            .ok_or_else(|| Error("animation decoded value limit".into()))?;
        let mut times = vec![];
        let data = if flavor == 0 {
            let mut values = Vec::with_capacity(n);
            for _ in 0..count {
                times.push(timecode(&mut r, times.last().copied(), frame_count)?);
                for _ in 0..vector_len {
                    values.push(r.float()?);
                }
            }
            if times[0] & 0x7fff_ffff != 0 {
                return Err(Error(
                    "compressed motion requires first timecode zero".into(),
                ));
            }
            values
        } else {
            // Decode the adaptive stream once. Sampling stays independent of the
            // original mutable two-frame lookup cache and its access order.
            if count != frame_count as usize {
                return Err(Error("adaptive animation frame count mismatch".into()));
            }
            let scale = r.float()?;
            let len = usize::from(vector_len);
            let mut values = vec![0.0; n];
            for value in &mut values[..len] {
                *value = r.float()?;
            }
            let packets = (count - 1).div_ceil(16);
            let stream = r.take(packets * len * 9)?;
            for frame in 1..count {
                let packet = (frame - 1) / 16;
                let nibble = (frame - 1) % 16;
                for axis in 0..len {
                    let offset = (packet * len + axis) * 9;
                    let filter = filter(stream[offset]) * scale;
                    let packed = stream[offset + 1 + nibble / 2];
                    let unsigned = (packed >> ((nibble % 2) * 4)) & 15;
                    let signed = if unsigned & 8 != 0 {
                        i16::from(unsigned) - 16
                    } else {
                        i16::from(unsigned)
                    };
                    let value = values[(frame - 1) * len + axis] + f32::from(signed) * filter;
                    if !value.is_finite() {
                        return Err(Error("adaptive animation value overflow".into()));
                    }
                    values[frame * len + axis] = value;
                }
            }
            values
        };
        channels.push(Channel {
            first: 0,
            last: (frame_count - 1) as u16,
            kind,
            pivot,
            vector_len,
            ignored_trailing_bytes: chunk.data.len() - r.pos,
            data,
            timecodes: times,
            interpolated: true,
        });
    }
    Ok(Clip {
        version,
        name: format!("{hierarchy}.{name}"),
        hierarchy,
        frame_count,
        frame_rate,
        channels,
        bit_channels,
        flavor: Some(flavor),
        pivot_count: None,
    })
}
fn filter(index: u8) -> f32 {
    if usize::from(index) < filters::FILTER_SEEDS.len() {
        return filters::FILTER_SEEDS[usize::from(index)];
    }
    let ratio = f32::from(index - 16) / 240.0;
    1.0 - rgenerals_compat::numeric::sin((90.0 * ratio).to_radians())
}
impl Channel {
    /// Timecoded vectors interpolate unless the next key marks a binary movement;
    /// adaptive vectors interpolate adjacent decoded frames. Quaternions use slerp.
    pub fn sample(&self, frame: f32) -> [f32; 4] {
        if !self.interpolated {
            return self.value(frame as i32);
        }
        let len = usize::from(self.vector_len);
        let vector = |index: usize| {
            let mut out = [0.0; 4];
            out[..len].copy_from_slice(&self.data[index * len..(index + 1) * len]);
            out
        };
        let (index, next, ratio) = if self.timecodes.is_empty() {
            let frame = frame.clamp(0.0, f32::from(self.last));
            let index = frame as usize;
            (
                index,
                (index + 1).min(usize::from(self.last)),
                frame - index as f32,
            )
        } else {
            let index = self
                .timecodes
                .partition_point(|t| t & 0x7fff_ffff <= frame as u32)
                .saturating_sub(1);
            if index + 1 == self.timecodes.len() || self.timecodes[index + 1] & 0x8000_0000 != 0 {
                return vector(index);
            }
            let first = (self.timecodes[index] & 0x7fff_ffff) as f32;
            let last = (self.timecodes[index + 1] & 0x7fff_ffff) as f32;
            (index, index + 1, (frame - first) / (last - first))
        };
        let a = vector(index);
        let b = vector(next);
        if self.kind == 6 {
            slerp(a, b, ratio)
        } else {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * ratio)
        }
    }
}
/// WWMath Fast_Sin/Fast_Acos interpolate their 1024-entry tables. Evaluate just
/// the two required entries with the same initialization formula.
fn fast_sin(mut angle: f32) -> f32 {
    angle *= 1024.0 / (2.0 * std::f32::consts::PI);
    let index = angle.floor() as i32;
    let frac = angle - index as f32;
    let entry = |i: i32| {
        let phase = (i & 1023) as f32 * 2.0 * std::f32::consts::PI / 1024.0;
        rgenerals_compat::numeric::sin(phase)
    };
    (1.0 - frac) * entry(index) + frac * entry(index + 1)
}
fn fast_acos(value: f32) -> f32 {
    if value.abs() > 0.975 {
        return rgenerals_compat::numeric::acos(value);
    }
    let scaled = value * 512.0;
    let index = scaled.floor();
    let frac = scaled - index;
    let entry = |i: f32| rgenerals_compat::numeric::acos(i * (1.0 / 512.0));
    (1.0 - frac) * entry(index) + frac * entry(index + 1.0)
}
fn slerp(a: [f32; 4], b: [f32; 4], mut alpha: f32) -> [f32; 4] {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
    let cos = dot.abs();
    let beta = if 1.0 - cos < 0.0001 * 0.0001 {
        1.0 - alpha
    } else {
        let theta = fast_acos(cos);
        let inv_sin = 1.0 / fast_sin(theta);
        let beta = fast_sin(theta - alpha * theta) * inv_sin;
        alpha = fast_sin(alpha * theta) * inv_sin;
        beta
    };
    if dot < 0.0 {
        alpha = -alpha;
    }
    std::array::from_fn(|i| beta * a[i] + alpha * b[i])
}
