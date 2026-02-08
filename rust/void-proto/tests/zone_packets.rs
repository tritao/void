use std::path::PathBuf;

use void_proto::zone;

fn encoder_zone_csv_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../network/src/test/resources/encoder-zone-packets.csv")
}

fn parse_expected_line(line: &str) -> Vec<u8> {
    if line.trim().is_empty() {
        return Vec::new();
    }
    line.split(", ")
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<i16>().expect("byte"))
        .map(|v| (v as i8) as u8)
        .collect()
}

#[test]
fn matches_all_encoder_zone_packets_csv() {
    let lines = std::fs::read_to_string(encoder_zone_csv_path())
        .expect("read encoder-zone-packets.csv")
        .lines()
        .map(parse_expected_line)
        .collect::<Vec<_>>();

    let actual = vec![
        zone::floor_item_addition(123_456, 12_345, 23_456),
        zone::floor_item_removal(123_456, 12_345),
        zone::floor_item_reveal(123_456, 12_345, 23_456, 1234),
        zone::floor_item_update(123_456, 12_345, 23_456, 1234),
        zone::graphic_addition(123_456, 12_345, 123, 1234, 12),
        zone::midi_addition(123_456, 12_345, 12, 21, 23, 32, 123),
        zone::object_addition(123_456, 12_345, 12, 21),
        zone::object_animation(123_456, 12_345, 12, 21),
        zone::object_removal(123_456, 12, 21),
        zone::projectile_addition(123_456, 12_345, 1234, 12, 21, 23, 32, 123, 321, 34, 321),
        zone::sound_addition(123_456, 12_345, 12, 21, 123, 23, 1234),
    ];

    assert_eq!(lines.len(), actual.len(), "zone packet count mismatch");
    for (i, (expected, actual)) in lines.iter().zip(actual.iter()).enumerate() {
        assert_eq!(expected, actual, "zone packet mismatch at index {i}");
    }
}
