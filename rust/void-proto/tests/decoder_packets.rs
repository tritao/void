use std::path::PathBuf;

use void_proto::{
    decode::{decode_packet, decoder_length, BYTE, SHORT},
    huffman::Huffman,
    instruction::Instruction,
};

fn decoder_csv_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../network/src/test/resources/decoder-packets.csv")
}

fn huffman_csv_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../network/src/test/resources/huffman.csv")
}

fn parse_decoder_csv() -> Vec<(u8, Vec<u8>)> {
    std::fs::read_to_string(decoder_csv_path())
        .expect("read decoder-packets.csv")
        .lines()
        .map(|line| {
            let parts = line.split(", ").collect::<Vec<_>>();
            let id = parts[0].parse::<u8>().expect("id");
            let data = parts[1..]
                .iter()
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<i16>().expect("byte"))
                .map(|v| (v as i8) as u8)
                .collect::<Vec<_>>();
            (id, data)
        })
        .collect()
}

fn load_huffman() -> Huffman {
    let bytes = std::fs::read_to_string(huffman_csv_path())
        .expect("read huffman.csv")
        .split(", ")
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<i16>().expect("byte"))
        .map(|v| (v as i8) as u8)
        .collect::<Vec<_>>();

    let mut h = Huffman::default();
    h.load(&bytes);
    h
}

#[test]
fn matches_decoder_packets_csv() {
    let packets = parse_decoder_csv();
    let huffman = load_huffman();

    let expected: Vec<Option<Instruction>> = vec![
        Some(Instruction::FriendAdd("friends_name".into())), // 10
        Some(Instruction::IgnoreAdd("ignore_name".into())),  // 14
        None,                                                // 13
        None,                                                // 40
        Some(Instruction::ChatTypeChange(123)),              // 31
        Some(Instruction::ClanChatJoin("clan chat".into())), // 50
        Some(Instruction::ClanChatKick("clan chat".into())), // 64
        Some(Instruction::EnterString("a string".into())),   // 1
        Some(Instruction::ClanChatRank("friend name".into(), 123)), // 74
        Some(Instruction::ExecuteCommand {
            command: "item abyssal_whip 1".into(),
            automatic: false,
            tab: true,
        }), // 53
        Some(Instruction::FriendDelete("friends_name".into())), // 6
        Some(Instruction::IgnoreDelete("ignore_name".into())), // 73
        Some(Instruction::InteractDialogue {
            interface_id: 123,
            component_id: 456,
            button: 7,
        }), // 2
        Some(Instruction::ExamineItem(12_345)),              // 37
        Some(Instruction::InteractFloorItem {
            id: 12_345,
            x: 5432,
            y: 6789,
            option: 0,
        }), // 22
        Some(Instruction::InteractFloorItem {
            id: 12_345,
            x: 5432,
            y: 6789,
            option: 1,
        }), // 16
        Some(Instruction::InteractFloorItem {
            id: 12_345,
            x: 5432,
            y: 6789,
            option: 2,
        }), // 45
        Some(Instruction::InteractFloorItem {
            id: 12_345,
            x: 5432,
            y: 6789,
            option: 3,
        }), // 24
        Some(Instruction::InteractFloorItem {
            id: 12_345,
            x: 5432,
            y: 6789,
            option: 4,
        }), // 26
        None,                                                // 67
        Some(Instruction::EnterInt(12_345)),                 // 32
        Some(Instruction::InterfaceClosed),                  // 70
        Some(Instruction::InteractInterfaceFloorItem {
            floor_item: 12_345,
            x: 1234,
            y: 4321,
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
        }), // 34
        Some(Instruction::InteractInterfaceItem {
            from_item: 12_345,
            to_item: 23_456,
            from_slot: 12,
            to_slot: 21,
            from_id: 123,
            from_component_id: 456,
            to_id: 654,
            to_component_id: 321,
        }), // 72
        Some(Instruction::InteractInterfaceNpc {
            npc: 12_345,
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            slot: 12,
        }), // 61
        Some(Instruction::InteractInterfaceObject {
            object_id: 12_345,
            x: 1234,
            y: 4321,
            interface_id: 123,
            component_id: 456,
            item: 23_456,
            index: 12,
        }), // 54
        Some(Instruction::InteractInterfacePlayer {
            index: 1234,
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            slot: 12,
        }), // 48
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 0,
        }), // 23
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 1,
        }), // 59
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 2,
        }), // 9
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 3,
        }), // 15
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 4,
        }), // 17
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 5,
        }), // 39
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 6,
        }), // 33
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 7,
        }), // 60
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 8,
        }), // 11
        Some(Instruction::InteractInterface {
            interface_id: 123,
            component_id: 456,
            item_id: 23_456,
            item_slot: 12,
            option: 9,
        }), // 42
        Some(Instruction::MoveInventoryItem {
            from_id: 123,
            from_component_id: 456,
            from_item_id: 12_345,
            from_slot: 12,
            to_id: 654,
            to_component_id: 321,
            to_item_id: 23_456,
            to_slot: 21,
        }), // 78
        None,                                                // 69
        None,                                                // 75
        None,                                                // 30
        None,                                                // 55
        Some(Instruction::ExamineNpc(12_345)),               // 68
        Some(Instruction::InteractNpc {
            npc_index: 12_345,
            option: 1,
        }), // 63
        Some(Instruction::InteractNpc {
            npc_index: 12_345,
            option: 2,
        }), // 29
        Some(Instruction::InteractNpc {
            npc_index: 12_345,
            option: 3,
        }), // 5
        Some(Instruction::InteractNpc {
            npc_index: 12_345,
            option: 4,
        }), // 62
        Some(Instruction::InteractNpc {
            npc_index: 12_345,
            option: 5,
        }), // 65
        Some(Instruction::ExamineObject(12_345)),            // 46
        Some(Instruction::InteractObject {
            object_id: 12_345,
            x: 1234,
            y: 4567,
            option: 1,
        }), // 27
        Some(Instruction::InteractObject {
            object_id: 12_345,
            x: 1234,
            y: 4567,
            option: 2,
        }), // 36
        Some(Instruction::InteractObject {
            object_id: 12_345,
            x: 1234,
            y: 4567,
            option: 3,
        }), // 80
        Some(Instruction::InteractObject {
            object_id: 12_345,
            x: 1234,
            y: 4567,
            option: 4,
        }), // 56
        Some(Instruction::InteractObject {
            object_id: 12_345,
            x: 1234,
            y: 4567,
            option: 5,
        }), // 38
        None,                                                // 0
        Some(Instruction::InteractPlayer {
            index: 1234,
            option: 1,
        }), // 25
        Some(Instruction::InteractPlayer {
            index: 1234,
            option: 2,
        }), // 12
        Some(Instruction::InteractPlayer {
            index: 1234,
            option: 3,
        }), // 79
        Some(Instruction::InteractPlayer {
            index: 1234,
            option: 4,
        }), // 44
        Some(Instruction::InteractPlayer {
            index: 1234,
            option: 5,
        }), // 81
        Some(Instruction::InteractPlayer {
            index: 1234,
            option: 6,
        }), // 51
        Some(Instruction::InteractPlayer {
            index: 1234,
            option: 7,
        }), // 57
        Some(Instruction::InteractPlayer {
            index: 1234,
            option: 8,
        }), // 18
        Some(Instruction::ChatPrivate {
            name: "name".into(),
            message: "message".into(),
        }), // 20
        Some(Instruction::QuickChatPrivate {
            name: "name".into(),
            file: 1234,
            data: vec![123],
        }), // 19
        Some(Instruction::ChatPublic {
            message: "message".into(),
            effects: 31_500,
        }), // 41
        Some(Instruction::QuickChatPublic {
            script: 12,
            file: 1234,
            data: vec![123],
        }), // 3
        None,                                                // 77
        Some(Instruction::FinishRegionLoad),                 // 4
        None,                                                // 47
        Some(Instruction::ReportAbuse {
            name: "name".into(),
            kind: 12,
            integer: 123,
            message: "message".into(),
        }), // 66
        Some(Instruction::InteractDialogueItem(12_345)),     // 28
        Some(Instruction::ChangeDisplayMode {
            display_mode: 12,
            width: 345,
            height: 678,
            antialias_level: 9,
        }), // 7
        None,                                                // 76
        Some(Instruction::EnterName("a string".into())),     // 43
        None,                                                // 84
        None,                                                // 71
        Some(Instruction::Walk {
            x: 1234,
            y: 4321,
            minimap: false,
        }), // 35
        Some(Instruction::Walk {
            x: 1234,
            y: 4321,
            minimap: true,
        }), // 82
        None,                                                // 49
        None,                                                // 8
        Some(Instruction::SongEnd(12_345)),                  // 52
        Some(Instruction::WorldMapClick(12_345)),            // 58
    ];

    assert_eq!(packets.len(), expected.len(), "expected list out of sync");

    for (i, ((id, data), expected)) in packets.iter().zip(expected.iter()).enumerate() {
        let length =
            decoder_length(*id).unwrap_or_else(|| panic!("missing decoder length for id {id}"));
        match length {
            BYTE => assert!(data.len() <= i8::MAX as usize),
            SHORT => assert!(data.len() <= i16::MAX as usize),
            n => assert_eq!(data.len(), n as usize),
        }

        let actual = decode_packet(*id, data, &huffman)
            .unwrap_or_else(|e| panic!("decode failed at index {i} id {id}: {e}"));
        assert_eq!(
            expected, &actual,
            "instruction mismatch at index {i} id {id}"
        );
    }
}
