use crate::{
    huffman::Huffman,
    instruction::{component_id, interface_id, Instruction},
    reader::Reader,
};

pub const BYTE: i32 = -1;
pub const SHORT: i32 = -2;

pub fn decoder_length(id: u8) -> Option<i32> {
    Some(match id {
        10 | 14 | 50 | 64 | 74 | 53 | 6 | 73 | 1 | 20 | 19 | 41 | 3 | 43 | 66 => BYTE,
        70 | 4 => 0,
        2 => 6,
        37 | 68 | 46 | 28 => 2,
        22 | 16 | 45 | 24 | 26 => 7,
        31 => 1,
        32 => 4,
        34 => 15,
        72 | 78 => 16,
        61 | 48 => 11,
        54 => 15,
        23 | 59 | 9 | 15 | 17 | 39 | 33 | 60 | 11 | 42 => 8,
        63 | 29 | 5 | 62 | 65 => 3,
        27 | 36 | 80 | 56 | 38 => 7,
        25 | 12 | 79 | 44 | 81 | 51 | 57 | 18 => 3,
        7 => 6,
        35 => 5,
        82 => 18,
        52 | 58 => 4,
        // decoders that return None in test
        13 | 40 | 67 | 69 | 75 | 30 | 55 | 0 | 77 | 47 | 76 | 84 | 71 | 49 | 8 => BYTE,
        _ => return None,
    })
}

pub fn decode_packet(
    id: u8,
    data: &[u8],
    huffman: &Huffman,
) -> Result<Option<Instruction>, String> {
    let mut r = Reader::new(data);
    let out = match id {
        10 => Some(Instruction::FriendAdd(r.read_string0()?)),
        14 => Some(Instruction::IgnoreAdd(r.read_string0()?)),
        31 => Some(Instruction::ChatTypeChange(r.read_u8()? as i32)),
        50 => Some(Instruction::ClanChatJoin(r.read_string0()?)),
        64 => Some(Instruction::ClanChatKick(r.read_string0()?)),
        1 => Some(Instruction::EnterString(r.read_string0()?)),
        74 => {
            let rank = r.read_byte_subtract()?;
            let name = r.read_string0()?;
            Some(Instruction::ClanChatRank(name, rank))
        }
        53 => {
            let automatic = r.read_u8()? == 1;
            let tab = r.read_u8()? == 1;
            let command = r.read_string0()?;
            Some(Instruction::ExecuteCommand {
                command,
                automatic,
                tab,
            })
        }
        6 => Some(Instruction::FriendDelete(r.read_string0()?)),
        73 => Some(Instruction::IgnoreDelete(r.read_string0()?)),
        2 => {
            let button = r.read_short_add()?;
            let packed = r.read_unsigned_int_middle()?;
            Some(Instruction::InteractDialogue {
                interface_id: interface_id(packed),
                component_id: component_id(packed),
                button,
            })
        }
        37 => Some(Instruction::ExamineItem(r.read_i16_be()? as i32)),
        22 => {
            let id = r.read_i16_be()? as i32;
            let x = r.read_i16_be()? as i32;
            let y = r.read_i16_be()? as i32;
            let _run = r.read_bool_subtract()?;
            Some(Instruction::InteractFloorItem {
                id,
                x,
                y,
                option: 0,
            })
        }
        16 => {
            let y = r.read_unsigned_short_add()?;
            let id = r.read_short_add()?;
            let x = r.read_i16_le()? as i32;
            let _run = r.read_bool_inverse()?;
            Some(Instruction::InteractFloorItem {
                id,
                x,
                y,
                option: 1,
            })
        }
        45 => {
            let id = r.read_i16_be()? as i32;
            let x = r.read_unsigned_short_add()?;
            let _run = r.read_bool()?;
            let y = r.read_unsigned_short_add_little()?;
            Some(Instruction::InteractFloorItem {
                id,
                x,
                y,
                option: 2,
            })
        }
        24 => {
            let _run = r.read_bool_subtract()?;
            let x = r.read_unsigned_short_add()?;
            let y = r.read_i16_le()? as i32;
            let id = r.read_i16_be()? as i32;
            Some(Instruction::InteractFloorItem {
                id,
                x,
                y,
                option: 3,
            })
        }
        26 => {
            let y = r.read_i16_be()? as i32;
            let x = r.read_short_add()?;
            let _run = r.read_bool_inverse()?;
            let id = r.read_short_add()?;
            Some(Instruction::InteractFloorItem {
                id,
                x,
                y,
                option: 4,
            })
        }
        32 => Some(Instruction::EnterInt(r.read_i32_be()?)),
        70 => Some(Instruction::InterfaceClosed),
        34 => {
            let x = r.read_i16_le()? as i32;
            let floor_item = r.read_unsigned_short_add()?;
            let item_slot = r.read_i16_le()? as i32;
            let y = r.read_i16_be()? as i32;
            let _run = r.read_bool()?;
            let item_id = r.read_unsigned_short_add()?;
            let packed = r.read_unsigned_int_middle()?;
            Some(Instruction::InteractInterfaceFloorItem {
                floor_item,
                x,
                y,
                interface_id: interface_id(packed),
                component_id: component_id(packed),
                item_id,
                item_slot,
            })
        }
        72 => {
            let to_packed = r.read_u32_be()?;
            let from_packed = r.read_unsigned_int_inverse_middle()?;
            let from_slot = r.read_short_add()?;
            let from_item = r.read_i16_be()? as i32;
            let to_slot = r.read_short_add()?;
            let to_item = r.read_i16_be()? as i32;
            Some(Instruction::InteractInterfaceItem {
                from_item,
                to_item,
                from_slot,
                to_slot,
                from_id: interface_id(from_packed),
                from_component_id: component_id(from_packed),
                to_id: interface_id(to_packed),
                to_component_id: component_id(to_packed),
            })
        }
        61 => {
            let slot = r.read_short_add_little()?;
            let packed = r.read_u32_be()?;
            let npc = r.read_i16_le()? as i32;
            let _run = r.read_bool_add()?;
            let item_id = r.read_unsigned_short_add()?;
            Some(Instruction::InteractInterfaceNpc {
                npc,
                interface_id: interface_id(packed),
                component_id: component_id(packed),
                item_id,
                slot,
            })
        }
        54 => {
            let item = r.read_i16_be()? as i32;
            let x = r.read_short_add_little()?;
            let packed = r.read_u32_le()?;
            let y = r.read_unsigned_short_add()?;
            let _run = r.read_bool_subtract()?;
            let index = r.read_i16_le()? as i32;
            let object_id = r.read_unsigned_short_little()?;
            Some(Instruction::InteractInterfaceObject {
                object_id,
                x,
                y,
                interface_id: interface_id(packed),
                component_id: component_id(packed),
                item,
                index,
            })
        }
        48 => {
            let slot = r.read_short_add_little()?;
            let index = r.read_i16_le()? as i32;
            let item_id = r.read_i16_le()? as i32;
            let packed = r.read_unsigned_int_inverse_middle()?;
            let _run = r.read_bool_inverse()?;
            Some(Instruction::InteractInterfacePlayer {
                index,
                interface_id: interface_id(packed),
                component_id: component_id(packed),
                item_id,
                slot,
            })
        }
        23 | 59 | 9 | 15 | 17 | 39 | 33 | 60 | 11 | 42 => {
            let option = match id {
                23 => 0,
                59 => 1,
                9 => 2,
                15 => 3,
                17 => 4,
                39 => 5,
                33 => 6,
                60 => 7,
                11 => 8,
                42 => 9,
                _ => unreachable!(),
            };
            let packed = r.read_u32_be()?;
            let item_id = r.read_i16_be()? as i32;
            let item_slot = r.read_i16_be()? as i32;
            Some(Instruction::InteractInterface {
                interface_id: interface_id(packed),
                component_id: component_id(packed),
                item_id,
                item_slot,
                option,
            })
        }
        78 => {
            let from_packed = r.read_u32_be()?;
            let to_slot = r.read_i16_le()? as i32;
            let to_packed = r.read_unsigned_int_middle()?;
            let to_item_id = r.read_i16_be()? as i32;
            let from_slot = r.read_short_add_little()?;
            let from_item_id = r.read_short_add_little()?;
            Some(Instruction::MoveInventoryItem {
                from_id: interface_id(from_packed),
                from_component_id: component_id(from_packed),
                from_item_id,
                from_slot,
                to_id: interface_id(to_packed),
                to_component_id: component_id(to_packed),
                to_item_id,
                to_slot,
            })
        }
        68 => Some(Instruction::ExamineNpc(r.read_i16_be()? as i32)),
        63 => {
            let _run = r.read_bool()?;
            let npc_index = r.read_i16_le()? as i32;
            Some(Instruction::InteractNpc {
                npc_index,
                option: 1,
            })
        }
        29 => {
            let npc_index = r.read_short_add_little()?;
            let _run = r.read_bool_add()?;
            Some(Instruction::InteractNpc {
                npc_index,
                option: 2,
            })
        }
        5 => {
            let npc_index = r.read_i16_be()? as i32;
            let _run = r.read_bool()?;
            Some(Instruction::InteractNpc {
                npc_index,
                option: 3,
            })
        }
        62 => {
            let npc_index = r.read_i16_le()? as i32;
            let _run = r.read_bool_add()?;
            Some(Instruction::InteractNpc {
                npc_index,
                option: 4,
            })
        }
        65 => {
            let npc_index = r.read_i16_be()? as i32;
            let _run = r.read_bool_inverse()?;
            Some(Instruction::InteractNpc {
                npc_index,
                option: 5,
            })
        }
        46 => Some(Instruction::ExamineObject(r.read_u16_be()? as i32)),
        27 => {
            let _run = r.read_bool_subtract()?;
            let x = r.read_short_add_little()?;
            let y = u16::from_be_bytes([r.read_u8()?, r.read_u8()?]).swap_bytes() as i32;
            let object_id = r.read_u16_be()? as i32;
            Some(Instruction::InteractObject {
                object_id,
                x,
                y,
                option: 1,
            })
        }
        36 => {
            let y = r.read_short_add_little()?;
            let x = r.read_unsigned_short_add()?;
            let _run = r.read_bool_subtract()?;
            let object_id = r.read_unsigned_short_add_little()?;
            Some(Instruction::InteractObject {
                object_id,
                x,
                y,
                option: 2,
            })
        }
        80 => {
            let y = r.read_unsigned_short_add()?;
            let object_id = r.read_unsigned_short_add_little()?;
            let x = r.read_i16_le()? as i32;
            let _run = r.read_bool_add()?;
            Some(Instruction::InteractObject {
                object_id,
                x,
                y,
                option: 3,
            })
        }
        56 => {
            let _run = r.read_bool_add()?;
            let object_id = r.read_unsigned_short_add()?;
            let x = r.read_unsigned_short_add()?;
            let y = r.read_i16_le()? as i32;
            Some(Instruction::InteractObject {
                object_id,
                x,
                y,
                option: 4,
            })
        }
        38 => {
            let y = r.read_i16_le()? as i32;
            let _run = r.read_bool_add()?;
            let x = r.read_short_add_little()?;
            let object_id = r.read_unsigned_short_add()? & 0xffff;
            Some(Instruction::InteractObject {
                object_id,
                x,
                y,
                option: 5,
            })
        }
        25 => {
            let index = r.read_unsigned_short_add_little()?;
            let _unused = r.read_byte_inverse()?;
            Some(Instruction::InteractPlayer { index, option: 1 })
        }
        12 => {
            let _unused = r.read_i8()?;
            let index = r.read_i16_be()? as i32;
            Some(Instruction::InteractPlayer { index, option: 2 })
        }
        79 => {
            let _unused = r.read_byte_subtract()?;
            let index = r.read_i16_le()? as i32;
            Some(Instruction::InteractPlayer { index, option: 3 })
        }
        44 => {
            let index = r.read_i16_be()? as i32;
            let _unused = r.read_byte_add()?;
            Some(Instruction::InteractPlayer { index, option: 4 })
        }
        81 => {
            let index = r.read_unsigned_short_add()?;
            let _unused = r.read_i8()?;
            Some(Instruction::InteractPlayer { index, option: 5 })
        }
        51 => {
            let _unused = r.read_i8()?;
            let index = r.read_unsigned_short_add()?;
            Some(Instruction::InteractPlayer { index, option: 6 })
        }
        57 => {
            let index = r.read_unsigned_short_add()?;
            let _unused = r.read_byte_add()?;
            Some(Instruction::InteractPlayer { index, option: 7 })
        }
        18 => {
            let _unused = r.read_i8()?;
            let index = r.read_unsigned_short_add()?;
            Some(Instruction::InteractPlayer { index, option: 8 })
        }
        20 => {
            let name = r.read_string0()?;
            let len = r.read_smart()? as usize;
            let compressed = r.read_remaining();
            let message = huffman.decompress(&compressed, len).unwrap_or_default();
            Some(Instruction::ChatPrivate { name, message })
        }
        19 => {
            let name = r.read_string0()?;
            let file = r.read_u16_be()? as i32;
            let data = r.read_remaining();
            Some(Instruction::QuickChatPrivate { name, file, data })
        }
        41 => {
            let effects = ((r.read_u8()? as i32) << 8) | (r.read_u8()? as i32);
            let len = r.read_smart()? as usize;
            let compressed = r.read_remaining();
            let message = huffman.decompress(&compressed, len).unwrap_or_default();
            Some(Instruction::ChatPublic { message, effects })
        }
        3 => {
            let script = r.read_i8()? as i32;
            let file = r.read_u16_be()? as i32;
            let data = r.read_remaining();
            Some(Instruction::QuickChatPublic { script, file, data })
        }
        4 => Some(Instruction::FinishRegionLoad),
        66 => {
            let name = r.read_string0()?;
            let kind = r.read_i8()? as i32;
            let integer = r.read_i8()? as i32;
            let message = r.read_string0()?;
            Some(Instruction::ReportAbuse {
                name,
                kind,
                integer,
                message,
            })
        }
        28 => Some(Instruction::InteractDialogueItem(r.read_i16_be()? as i32)),
        7 => {
            let display_mode = r.read_u8()? as i32;
            let width = r.read_u16_be()? as i32;
            let height = r.read_u16_be()? as i32;
            let antialias_level = r.read_u8()? as i32;
            Some(Instruction::ChangeDisplayMode {
                display_mode,
                width,
                height,
                antialias_level,
            })
        }
        43 => Some(Instruction::EnterName(r.read_string0()?)),
        35 => {
            let y = r.read_i16_le()? as i32;
            let _running = r.read_bool_add()?;
            let x = r.read_unsigned_short_add()?;
            Some(Instruction::Walk {
                x,
                y,
                minimap: false,
            })
        }
        82 => {
            let y = r.read_i16_le()? as i32;
            let _running = r.read_bool_add()?;
            let x = r.read_unsigned_short_add()?;
            let _ = r.read_i8()?;
            let _ = r.read_i8()?;
            let _ = r.read_i16_be()?;
            let _ = r.read_i8()?;
            let _ = r.read_i8()?;
            let _ = r.read_i8()?;
            let _ = r.read_i8()?;
            let _ = r.read_i16_be()?;
            let _ = r.read_i16_be()?;
            let _ = r.read_i8()?;
            Some(Instruction::Walk {
                x,
                y,
                minimap: true,
            })
        }
        52 => Some(Instruction::SongEnd(r.read_i32_be()?)),
        58 => Some(Instruction::WorldMapClick(r.read_i32_be()?)),
        // Null-expected decoders: keep behavior consistent with Kotlin tests (return None).
        13 | 40 | 67 | 69 | 75 | 30 | 55 | 0 | 77 | 47 | 76 | 84 | 71 | 49 | 8 => None,
        _ => return Err(format!("unsupported decoder id {id}")),
    };

    if out.is_some() && !r.is_empty() {
        return Err(format!(
            "decoder {id} did not consume all bytes (remaining={})",
            r.remaining()
        ));
    }

    Ok(out)
}
