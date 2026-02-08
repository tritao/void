use std::path::PathBuf;

use void_proto::encode::{self, EncodeContext};

fn encoder_csv_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../network/src/test/resources/encoder-packets.csv")
}

fn parse_expected_bytes(rhs: &str) -> Vec<u8> {
    if rhs.trim().is_empty() {
        return Vec::new();
    }
    rhs.split(", ")
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<i16>().expect("byte"))
        .map(|v| (v as i8) as u8)
        .collect()
}

#[test]
fn matches_all_encoder_packets_csv() {
    let text = std::fs::read_to_string(encoder_csv_path()).expect("read encoder-packets.csv");
    let mut ctx = EncodeContext::new();
    for line in text.lines() {
        let (name, rhs) = line.split_once(", ").expect("csv line format");
        let expected = parse_expected_bytes(rhs);
        let actual = encode::encode_named_with(&mut ctx, name)
            .unwrap_or_else(|| panic!("no Rust encoder for '{name}'"));
        assert_eq!(expected, actual, "packet mismatch for '{name}'");
    }
}
