//! Selected MSVC/x86 arithmetic compatibility. These are named operations, not a
//! blanket assertion of floating-point parity for the eventual simulation.
//! WWMath translations: original source copyright Electronic Arts; see docs/LICENSE.md.

/// x87 FISTP under the original round-to-nearest, ties-to-even mode. Out-of-range
/// values and NaNs return the x86 integer-indefinite result, unlike Rust casts.
pub fn float_to_long_nearest(value: f32) -> i32 {
    let rounded = value.round_ties_even();
    if !rounded.is_finite() || !(-2147483648.0..2147483648.0).contains(&rounded) {
        i32::MIN
    } else {
        rounded as i32
    }
}

/// WWMath's bit-based Float_To_Int_Chop, reproducing x86's masked shift count.
pub fn float_to_int_chop(value: f32) -> i32 {
    let bits = value.to_bits() as i32;
    let sign = bits >> 31;
    let mantissa = (bits & ((1 << 23) - 1)) | (1 << 23);
    let exponent = ((bits & 0x7fffffff) >> 23) - 127;
    let r = (mantissa as u32)
        .wrapping_shl(8)
        .wrapping_shr((31 - exponent) as u32) as i32;
    (r ^ sign).wrapping_sub(sign) & !(exponent >> 31)
}

pub fn float_to_int_floor(value: f32) -> i32 {
    let bits = value.to_bits() as i32;
    let sign = bits >> 31;
    let a = bits & 0x7fffffff;
    let exponent = (a >> 23) - 127;
    let expsign = !(exponent >> 31);
    let imask = 1i32.wrapping_shl((31 - exponent) as u32).wrapping_sub(1);
    let mantissa = a & ((1 << 23) - 1);
    let r = ((mantissa | (1 << 23)) as u32)
        .wrapping_shl(8)
        .wrapping_shr((31 - exponent) as u32) as i32;
    let correction = i32::from((mantissa.wrapping_shl(8) & imask) == 0)
        & (expsign ^ (a.wrapping_sub(1) >> 31))
        & sign;
    ((r & expsign) ^ sign).wrapping_add(correction)
}

/// INI::parseDurationUnsignedInt: unsigned milliseconds -> ceilf(logic frames).
/// Callers validate the supported finite/range domain before this conversion.
pub fn milliseconds_to_frames(ms: u32) -> u32 {
    (ms as f32 * (30.0_f32 / 1000.0)).ceil() as u32
}
