//! rgenerals-compat integration tests in one binary (one build and link per change).
mod docs;
mod verify;

use rgenerals_compat::random::{Random, RandomStreams};

#[test]
fn yaw_rounding_is_independent_of_host_atan2f() {
    use rgenerals_compat::numeric::atan2;

    // sinf/cosf of a first 0.2 turn: Ubuntu 24.04 atan2f returns 0x3e4ccccd, so a
    // host libm would split replays between machines.
    let y = f32::from_bits(0x3e4b6ff9);
    let x = f32::from_bits(0x3f7ae5a5);
    assert_eq!(atan2(y, x).to_bits(), 0x3e4ccccc);
    assert_eq!(atan2(-y, x).to_bits(), 0xbe4ccccc);
    for (y, x, expected) in [
        (0.0, 1.0, 0x00000000),
        (-0.0, 1.0, 0x80000000),
        (0.0, -1.0, 0x40490fdb),
        (-0.0, -1.0, 0xc0490fdb),
        (1.0, 0.0, 0x3fc90fdb),
        (-1.0, 0.0, 0xbfc90fdb),
        (1.0, 1.0, 0x3f490fdb),
        (1.0, -1.0, 0x4016cbe4),
        (-1.0, -1.0, 0xc016cbe4),
    ] {
        assert_eq!(atan2(y, x).to_bits(), expected);
    }
}

/// Simulation trig is binary64 libm rounded once, so every host computes these bits.
#[test]
fn portable_trig_bits_are_pinned() {
    use rgenerals_compat::numeric::{acos, asin, cos, hypot, sin};
    let pinned: Vec<u32> = [0.2f32, 1.0, -2.4, std::f32::consts::PI, 100.0]
        .into_iter()
        .flat_map(|x| [sin(x), cos(x)])
        .chain([acos(0.3), asin(-0.7), hypot(3.0, 4.0), hypot(1e-3, 7.5)])
        .map(f32::to_bits)
        .collect();
    assert_eq!(pinned, PINNED_TRIG);
}

#[test]
fn pinned_primitive_values() {
    let report = verify::verify();
    assert!(report.checks > 1500);
    assert!(report.failures.is_empty(), "{:?}", report.failures);
}

#[test]
fn random_streams_do_not_interfere_and_full_state_resumes() {
    let mut streams = RandomStreams::new(42);
    let untouched = streams.logic.clone();
    for _ in 0..1000 {
        streams.client.next_u32();
        streams.audio.next_u32();
    }
    assert_eq!(streams.logic, untouched);
    for _ in 0..71 {
        streams.logic.next_u32();
    }
    let saved = serde_json::to_string(&streams).unwrap();
    let mut restored: RandomStreams = serde_json::from_str(&saved).unwrap();
    for _ in 0..100 {
        assert_eq!(streams.logic.next_u32(), restored.logic.next_u32());
    }
}

#[test]
fn original_empty_ranges_do_not_consume_random_state() {
    let mut rng = Random::new(7);
    let original = rng.clone();
    assert_eq!(rng.int(i32::MIN, i32::MAX), i32::MAX);
    assert_eq!(rng, original);
    assert_eq!(rng.real(3.0, -1.0), -1.0);
    assert_eq!(rng, original);
    assert_eq!(rng.real(1.0, 1.0), 1.0);
    assert_eq!(rng, original);
    rng.int(7, 7);
    assert_ne!(rng, original, "integer singleton does consume a draw");
}

const PINNED_TRIG: [u32; 14] = [
    0x3e4b6ff9, 0x3f7ae5a5, 0x3f576aa4, 0x3f0a5140, 0xbf2ceb27, 0xbf3cc5d7, 0xb3bbbd2e, 0xbf800000,
    0xbf01a12e, 0x3f5cc0ee, 0x3fa20faf, 0xbf468073, 0x40a00000, 0x40f00000,
];
