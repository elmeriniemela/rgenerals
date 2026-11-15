use rsage_assets::ini;
mod verify;

use rsage_compat::random::{Random, RandomStreams};
use serde::Deserialize;

#[test]
fn yaw_rounding_is_independent_of_host_atan2f() {
    use rsage_compat::numeric::atan2;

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
    use rsage_compat::numeric::{acos, asin, cos, hypot, sin};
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

#[derive(Deserialize)]
struct IniVectors {
    ini_int: Vec<IntCase>,
    ini_real: Vec<RealCase>,
    ini_lines: Vec<LineCase>,
}
#[derive(Deserialize)]
struct IntCase {
    token: String,
    signed: i32,
    unsigned: u32,
}
#[derive(Deserialize)]
struct RealCase {
    token: String,
    bits: u32,
    percent_bits: u32,
}
#[derive(Deserialize)]
struct LineCase {
    input_hex: String,
    lines: Vec<ExpectedLine>,
}
#[derive(Deserialize)]
struct ExpectedLine {
    text_hex: String,
    tokens: Vec<String>,
}
fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn pinned_ini_scan_line_and_token_values() {
    let vectors: IniVectors = serde_json::from_str(verify::VECTORS_JSON).unwrap();
    for v in vectors.ini_int {
        assert_eq!(ini::scan_int(&v.token).unwrap(), v.signed, "{}", v.token);
        assert_eq!(
            ini::scan_unsigned_int(&v.token).unwrap(),
            v.unsigned,
            "{}",
            v.token
        );
    }
    for v in vectors.ini_real {
        assert_eq!(
            ini::scan_real(&v.token).unwrap().to_bits(),
            v.bits,
            "{}",
            v.token
        );
        assert_eq!(
            ini::scan_percent(&v.token).unwrap().to_bits(),
            v.percent_bits,
            "{}",
            v.token
        );
    }
    for v in vectors.ini_lines {
        let actual = ini::lines(&unhex(&v.input_hex), "fixture.ini").unwrap();
        assert_eq!(actual.len(), v.lines.len());
        for (line, expected) in actual.iter().zip(v.lines) {
            assert_eq!(line.text.as_bytes(), unhex(&expected.text_hex));
            assert_eq!(
                ini::Tokens::new(&line.text).collect::<Vec<_>>(),
                expected.tokens
            );
        }
    }
}

#[test]
fn ini_errors_locations_and_delimiter_switching() {
    assert!(ini::scan_int("words").is_err());
    assert!(ini::scan_int("2147483648").is_err());
    assert!(ini::scan_real("1e+").is_err());
    assert!(ini::scan_real("0x1p2").is_err());
    assert!(ini::scan_bool("true").is_err());
    assert!(ini::scan_bool("yEs").unwrap());
    assert!(!ini::scan_bool("NO").unwrap());
    let error = ini::lines(&vec![b'x'; ini::MAX_LINE_BYTES], "long.ini").unwrap_err();
    assert!(error.to_string().contains("long.ini:1"));
    let mut cursor = ini::Tokens::new("Color = R:255 G:128 B:0");
    assert_eq!(cursor.next(), Some("Color"));
    assert_eq!(cursor.next_with(ini::COLON_SEPARATORS), Some("R"));
    assert_eq!(cursor.next_with(ini::COLON_SEPARATORS), Some("255"));
    let line = ini::lines(b"\xff\t= 1\r\n", "latin.ini").unwrap();
    assert_eq!(line[0].text, "ÿ = 1 ");
    assert_eq!(line[0].checksum_bytes, b"\xff = 1 ");
}

const PINNED_TRIG: [u32; 14] = [
    0x3e4b6ff9, 0x3f7ae5a5, 0x3f576aa4, 0x3f0a5140, 0xbf2ceb27, 0xbf3cc5d7, 0xb3bbbd2e, 0xbf800000,
    0xbf01a12e, 0x3f5cc0ee, 0x3fa20faf, 0xbf468073, 0x40a00000, 0x40f00000,
];
