//! Selected MSVC/x86 arithmetic compatibility. These are named operations, not a
//! blanket assertion of floating-point parity for the eventual simulation.
//! WWMath translations: original source copyright Electronic Arts; see docs/LICENSE.md.

/// Host-independent yaw calculation for the source-derived locomotor vectors.
/// Evaluate in binary64 and round once to binary32: host `atan2f` implementations
/// disagree by an ULP even for ordinary headings (including the first 0.2 turn).
/// This is scoped vector evidence, not Windows CRT/stock-executable parity.
pub fn atan2(y: f32, x: f32) -> f32 {
    libm::atan2(f64::from(y), f64::from(x)) as f32
}

/// `ACos` with `DEFAULT_TRIG` is the CRT `acosf`: evaluate in binary64 and round once,
/// like `atan2` above.
pub fn acos(x: f32) -> f32 {
    libm::acos(f64::from(x)) as f32
}

/// `ASin` (`asinf`), evaluated like `acos` above.
pub fn asin(x: f32) -> f32 {
    libm::asin(f64::from(x)) as f32
}

/// `Sin` (`sinf`), evaluated like `atan2` above: simulation state never calls the
/// host's libm, so every rgenerals client computes the same value.
pub fn sin(x: f32) -> f32 {
    libm::sin(f64::from(x)) as f32
}

/// `Cos` (`cosf`), evaluated like `sin`.
pub fn cos(x: f32) -> f32 {
    libm::cos(f64::from(x)) as f32
}

/// `(sin(x), cos(x))`.
pub fn sin_cos(x: f32) -> (f32, f32) {
    (sin(x), cos(x))
}

/// `log` (the CRT's natural logarithm), evaluated like `sin`.
pub fn ln(x: f32) -> f32 {
    libm::log(f64::from(x)) as f32
}

/// The 2D length `sqrt(x² + y²)` without intermediate overflow, evaluated like `sin`.
pub fn hypot(x: f32, y: f32) -> f32 {
    libm::hypot(f64::from(x), f64::from(y)) as f32
}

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

/// BaseType.h `almost1`: (126 << 23) | 0x7fffff, 1 - 2^-24.
const ALMOST1: f32 = f32::from_bits((126 << 23) | 0x7f_ffff);
/// BaseType.h fast_float_trunc: masks the mantissa below the binary point
/// (x86 `sar` masks its count to five bits; |f| < 1 becomes +0.0).
pub fn fast_float_trunc(f: f32) -> f32 {
    let bits = f.to_bits();
    let (shift, below_one) = ((bits >> 23) as u8).overflowing_sub(127);
    let mask = if below_one {
        0
    } else {
        (0xff80_0000_u32 as i32 >> (shift & 31)) as u32
    };
    f32::from_bits(bits & mask)
}
/// BaseType.h fast_float_ceil under setFPMode's PC_24/RC_NEAR: adding `almost1`
/// rounds exact integers n >= 1 up to n + 1, so this is not ceilf.
pub fn fast_float_ceil(mut f: f32) -> f32 {
    if f.to_bits() & 0x8000_0000 == 0 {
        f += ALMOST1;
    }
    fast_float_trunc(f)
}
/// BaseType.h fast_float_floor: exact negative integers n become n - 1.
pub fn fast_float_floor(mut f: f32) -> f32 {
    if f.to_bits() & 0x8000_0000 != 0 {
        f -= ALMOST1;
    }
    fast_float_trunc(f)
}
/// REAL_TO_INT_CEIL.
pub fn real_to_int_ceil(f: f32) -> i32 {
    float_to_long_nearest(fast_float_ceil(f))
}
/// REAL_TO_INT_FLOOR.
pub fn real_to_int_floor(f: f32) -> i32 {
    float_to_long_nearest(fast_float_floor(f))
}

/// INI::parseDurationUnsignedInt: unsigned milliseconds -> ceilf(logic frames).
/// Callers validate the supported finite/range domain before this conversion.
pub fn milliseconds_to_frames(ms: u32) -> u32 {
    (ms as f32 * (30.0_f32 / 1000.0)).ceil() as u32
}
