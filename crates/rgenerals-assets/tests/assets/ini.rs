//! Pinned INI scanning, line and token values (vectors shared with rgenerals-compat's
//! primitive values).
use rgenerals_assets::ini;
use serde::Deserialize;

const VECTORS_JSON: &str = include_str!("../../../rgenerals-compat/tests/primitives.json");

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
    let vectors: IniVectors = serde_json::from_str(VECTORS_JSON).unwrap();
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
    // The CRT's scanf wraps an out-of-range number instead of failing.
    assert_eq!(ini::scan_int("2147483648").unwrap(), i32::MIN);
    assert_eq!(
        ini::scan_unsigned_int("9999999999999").unwrap(),
        1_316_134_911
    );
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
