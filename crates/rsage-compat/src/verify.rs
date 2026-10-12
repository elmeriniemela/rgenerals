//! Committed source-derived vectors make the default check fast and portable.
use crate::{
    checksum::{Crc, XferCrc},
    numeric,
    random::Random,
};
use serde::{Deserialize, Serialize};

pub const VECTORS_JSON: &str = include_str!("../../../tools/reference/vectors.json");

#[derive(Debug, Serialize)]
pub struct Report {
    pub evidence: String,
    pub checks: usize,
    pub failures: Vec<String>,
}
impl Report {
    fn check<T: std::fmt::Debug + PartialEq>(&mut self, label: &str, got: T, expected: T) {
        self.checks += 1;
        if got != expected && self.failures.is_empty() {
            self.failures
                .push(format!("{label}: expected {expected:?}, got {got:?}"));
        }
    }
}

#[derive(Deserialize)]
struct Vectors {
    metadata: Metadata,
    rng: Vec<RngCase>,
    ranges: Vec<RangeCase>,
    reals: Vec<RealCase>,
    checksums: Vec<ChecksumCase>,
    numeric: Vec<NumericCase>,
}
#[derive(Deserialize)]
struct Metadata {
    evidence: String,
}
#[derive(Deserialize)]
struct RngCase {
    seed: u32,
    custom_state: bool,
    initial: [u32; 6],
    values: Vec<u32>,
    state: [u32; 6],
    state_crc: u32,
}
#[derive(Deserialize)]
struct RangeCase {
    lo: i32,
    hi: i32,
    values: Vec<i32>,
    state: [u32; 6],
}
#[derive(Deserialize)]
struct RealCase {
    lo_bits: u32,
    hi_bits: u32,
    bits: Vec<u32>,
    state: [u32; 6],
}
#[derive(Deserialize)]
struct ChecksumCase {
    size: usize,
    crc: u32,
    xfer: u32,
    xfer_chunks: u32,
}
#[derive(Deserialize)]
struct NumericCase {
    bits: u32,
    nearest: i32,
    chop: i32,
    floor: i32,
    fast_trunc: u32,
    fast_ceil: i32,
    fast_floor: i32,
}

pub fn verify() -> Report {
    let vectors: Vectors =
        serde_json::from_str(VECTORS_JSON).expect("committed reference vector schema");
    let mut report = Report {
        evidence: vectors.metadata.evidence,
        checks: 0,
        failures: Vec::new(),
    };
    for (case, v) in vectors.rng.iter().enumerate() {
        if !v.custom_state {
            report.check(
                &format!("seed {} initial state", v.seed),
                Random::new(v.seed).state(),
                v.initial,
            );
        }
        let mut rng = Random::from_state(v.seed, v.initial);
        for (i, expected) in v.values.iter().enumerate() {
            report.check(
                &format!("rng case {case} draw {i}"),
                rng.next_u32(),
                *expected,
            );
        }
        report.check(
            &format!("rng case {case} final state"),
            rng.state(),
            v.state,
        );
        report.check(
            &format!("rng case {case} state CRC"),
            rng.state_crc(),
            v.state_crc,
        );
    }
    for v in vectors.ranges {
        let mut rng = Random::new(42);
        for (i, expected) in v.values.iter().enumerate() {
            report.check(
                &format!("range {}..{} draw {i}", v.lo, v.hi),
                rng.int(v.lo, v.hi),
                *expected,
            );
        }
        report.check("range final state", rng.state(), v.state);
    }
    for v in vectors.reals {
        let mut rng = Random::new(42);
        for (i, expected) in v.bits.iter().enumerate() {
            report.check(
                &format!("real {:08x}..{:08x} draw {i}", v.lo_bits, v.hi_bits),
                rng.real(f32::from_bits(v.lo_bits), f32::from_bits(v.hi_bits))
                    .to_bits(),
                *expected,
            );
        }
        report.check("real final state", rng.state(), v.state);
    }
    for v in vectors.checksums {
        let data: Vec<_> = (0..v.size)
            .map(|i| (i as u8).wrapping_mul(37).wrapping_add(11))
            .collect();
        let mut crc = Crc::default();
        crc.update(&data);
        let mut xfer = XferCrc::default();
        xfer.update(&data);
        let mut chunks = XferCrc::default();
        for chunk in data.chunks(3) {
            chunks.update(chunk);
        }
        report.check(&format!("CRC {} bytes", v.size), crc.value(), v.crc);
        report.check(&format!("XferCRC {} bytes", v.size), xfer.value(), v.xfer);
        report.check(
            &format!("XferCRC {} bytes, 3-byte calls", v.size),
            chunks.value(),
            v.xfer_chunks,
        );
    }
    for v in vectors.numeric {
        let value = f32::from_bits(v.bits);
        report.check(
            &format!("FISTP {:08x}", v.bits),
            numeric::float_to_long_nearest(value),
            v.nearest,
        );
        report.check(
            &format!("Float_To_Int_Chop {:08x}", v.bits),
            numeric::float_to_int_chop(value),
            v.chop,
        );
        report.check(
            &format!("Float_To_Int_Floor {:08x}", v.bits),
            numeric::float_to_int_floor(value),
            v.floor,
        );
        report.check(
            &format!("fast_float_trunc {:08x}", v.bits),
            numeric::fast_float_trunc(value).to_bits(),
            v.fast_trunc,
        );
        report.check(
            &format!("REAL_TO_INT_CEIL {:08x}", v.bits),
            numeric::real_to_int_ceil(value),
            v.fast_ceil,
        );
        report.check(
            &format!("REAL_TO_INT_FLOOR {:08x}", v.bits),
            numeric::real_to_int_floor(value),
            v.fast_floor,
        );
    }
    report
}
