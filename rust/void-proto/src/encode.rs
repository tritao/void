use crate::{
    bits::BitWriter,
    client::{Client, PacketType},
    isaac::IsaacCipher,
    protocol,
    writer::PacketWriter,
};

const TEST_SEED: [u32; 4] = [0; 4];

const RANDOM_SEQUENCE: [[u8; 5]; 4] = [
    [0xC2, 0x2C, 0xFE, 0xAE, 0x50], // private chat from
    [0x97, 0xB3, 0x4E, 0x6B, 0x1E], // private quick chat from
    [0xF9, 0x24, 0xCC, 0x7B, 0xE7], // clan chat
    [0x7F, 0x53, 0x60, 0xE8, 0xEF], // clan quick chat
];

#[derive(Debug, Default)]
pub struct EncodeContext {
    random_calls: usize,
}

impl EncodeContext {
    pub fn new() -> Self {
        Self { random_calls: 0 }
    }

    fn write_random(&mut self, w: &mut PacketWriter) {
        let next = RANDOM_SEQUENCE
            .get(self.random_calls)
            .unwrap_or_else(|| panic!("write_random called too many times: {}", self.random_calls));
        self.random_calls += 1;
        w.write_bytes(next);
    }
}

fn with_cipher_client() -> Client {
    Client::new(Some(IsaacCipher::new(TEST_SEED)))
}

fn send_fixed(opcode: i32, build: impl FnOnce(&mut PacketWriter)) -> Vec<u8> {
    let mut payload = PacketWriter::new();
    build(&mut payload);
    let payload = payload.into_bytes();

    let mut client = with_cipher_client();
    client.send_payload(opcode, PacketType::Fixed, &payload);
    client.into_bytes()
}

fn send_byte(opcode: i32, build: impl FnOnce(&mut PacketWriter)) -> Vec<u8> {
    let mut payload = PacketWriter::new();
    build(&mut payload);
    let payload = payload.into_bytes();

    let mut client = with_cipher_client();
    client.send_payload(opcode, PacketType::Byte, &payload);
    client.into_bytes()
}

fn send_short(opcode: i32, build: impl FnOnce(&mut PacketWriter)) -> Vec<u8> {
    let mut payload = PacketWriter::new();
    build(&mut payload);
    let payload = payload.into_bytes();

    let mut client = with_cipher_client();
    client.send_payload(opcode, PacketType::Short, &payload);
    client.into_bytes()
}

fn smart_len(value: i32) -> usize {
    if value >= 128 {
        2
    } else {
        1
    }
}

fn string_len_bytes(value: &str) -> usize {
    value.len() + 1
}

fn interface_pack(id: i32, component: i32) -> i32 {
    (id << 16) | (component & 0xffff)
}

fn message_mask(name: Option<&str>, formatted: Option<&str>) -> i32 {
    let mut mask = 0;
    if let Some(name) = name {
        mask |= 0x1;
        if let Some(formatted) = formatted {
            if name != formatted {
                mask |= 0x2;
            }
        }
    }
    mask
}

fn message_length(
    type_id: i32,
    message: &str,
    name: Option<&str>,
    mask: i32,
    formatted: Option<&str>,
) -> usize {
    let mut len = smart_len(type_id) + 5 + string_len_bytes(message);
    if let Some(name) = name {
        len += string_len_bytes(name);
        if (mask & 0x2) == 0x2 {
            len +=
                string_len_bytes(formatted.expect("formatted required when mask bit 0x2 is set"));
        }
    }
    len
}

fn write_name(w: &mut PacketWriter, display_name: &str, response_name: &str) {
    let different = display_name != response_name;
    w.write_bool(different);
    w.write_text(Some(display_name));
    if different {
        w.write_text(Some(response_name));
    }
}

fn rs_long_from_string(input: &str) -> u64 {
    let mut value: u64 = 0;
    for c in input.chars().take(12) {
        value = value.saturating_mul(37);
        match c {
            'A'..='Z' => value = value.saturating_add((c as u8 - b'A' + 1) as u64),
            'a'..='z' => value = value.saturating_add((c as u8 - b'a' + 1) as u64),
            '0'..='9' => value = value.saturating_add((c as u8 - b'0' + 27) as u64),
            _ => {}
        }
    }
    while value != 0 && value.is_multiple_of(37) {
        value /= 37;
    }
    value
}

fn write_rs_long(w: &mut PacketWriter, input: &str) {
    w.write_long(rs_long_from_string(input));
}

pub fn move_camera(
    seed: [u32; 4],
    local_x: i32,
    local_y: i32,
    z: i32,
    constant_speed: i32,
    variable_speed: i32,
) -> Vec<u8> {
    let mut client = Client::new(Some(IsaacCipher::new(seed)));
    client.send(protocol::CAMERA_MOVE, -1, PacketType::Fixed, |w| {
        w.write_byte_subtract(local_y);
        w.write_byte_subtract(constant_speed);
        w.write_byte_inverse(local_x);
        w.write_byte_inverse(variable_speed);
        w.write_short_add(z);
    });
    client.into_bytes()
}

pub fn turn_camera(
    seed: [u32; 4],
    local_x: i32,
    local_y: i32,
    z: i32,
    constant_speed: i32,
    variable_speed: i32,
) -> Vec<u8> {
    let mut client = Client::new(Some(IsaacCipher::new(seed)));
    client.send(protocol::CAMERA_TURN, -1, PacketType::Fixed, |w| {
        w.write_byte(local_x);
        w.write_byte_subtract(local_y);
        w.write_byte(constant_speed);
        w.write_short_little(z);
        w.write_byte_inverse(variable_speed);
    });
    client.into_bytes()
}

pub fn shake_camera(
    seed: [u32; 4],
    intensity: i32,
    type_id: i32,
    cycle: i32,
    movement: i32,
    speed: i32,
) -> Vec<u8> {
    let mut client = Client::new(Some(IsaacCipher::new(seed)));
    client.send(protocol::CAMERA_SHAKE, -1, PacketType::Fixed, |w| {
        w.write_byte_add(intensity);
        w.write_byte_inverse(type_id);
        w.write_short_add(cycle);
        w.write_byte_subtract(movement);
        w.write_byte_inverse(speed);
    });
    client.into_bytes()
}

pub fn clear_camera(seed: [u32; 4]) -> Vec<u8> {
    let mut client = Client::new(Some(IsaacCipher::new(seed)));
    client.send(protocol::CAMERA_RESET, -1, PacketType::Fixed, |_w| {});
    client.into_bytes()
}

pub fn game_message(
    seed: [u32; 4],
    text: &str,
    type_id: i32,
    tile: i32,
    name: Option<&str>,
    formatted: Option<&str>,
) -> Vec<u8> {
    let mask = message_mask(name, formatted);
    let mut message = text.to_string();
    let mut client = Client::new(Some(IsaacCipher::new(seed)));
    let length = loop {
        let length = message_length(type_id, &message, name, mask, formatted);
        if length <= 255 {
            break length;
        }
        let drop = length - 255;
        let keep = message.chars().count().saturating_sub(drop);
        message = message.chars().take(keep).collect();
    };

    client.send(
        protocol::GAME_MESSAGE,
        length as i32,
        PacketType::Byte,
        |w| {
            w.write_smart(type_id);
            w.write_int(tile);
            w.write_byte(mask);
            if let Some(name) = name {
                w.write_text(Some(name));
                if (mask & 0x2) == 0x2 {
                    w.write_text(formatted);
                }
            }
            w.write_text(Some(&message));
        },
    );
    client.into_bytes()
}

fn public_chat() -> Vec<u8> {
    let message = b"message";
    send_byte(protocol::PUBLIC_CHAT, |w| {
        w.write_short(1234);
        w.write_short(4321);
        w.write_byte(123);
        w.write_bytes(message);
    })
}

fn public_quick_chat() -> Vec<u8> {
    let data = [12u8, 21u8, 23u8];
    send_byte(protocol::PUBLIC_CHAT, |w| {
        w.write_short(1234);
        w.write_short(4321);
        w.write_byte(123);
        w.write_short(12_345);
        w.write_bytes(&data);
    })
}

fn private_chat_to() -> Vec<u8> {
    let message = b"message";
    send_byte(protocol::PRIVATE_CHAT_TO, |w| {
        w.write_text(Some("display"));
        w.write_bytes(message);
    })
}

fn private_quick_chat_to() -> Vec<u8> {
    let message = b"message";
    send_byte(protocol::PRIVATE_QUICK_CHAT_TO, |w| {
        w.write_text(Some("display"));
        w.write_short(1234);
        w.write_bytes(message);
    })
}

fn public_status() -> Vec<u8> {
    send_fixed(protocol::PUBLIC_STATUS, |w| {
        w.write_byte_subtract(123);
        w.write_byte_add(134);
    })
}

fn private_status() -> Vec<u8> {
    send_fixed(protocol::PRIVATE_STATUS, |w| {
        w.write_byte(123);
    })
}

fn append_clan_chat() -> Vec<u8> {
    send_byte(protocol::APPEND_CLAN_CHAT, |w| {
        w.write_text(Some("display"));
        w.write_bool(true);
        w.write_text(Some("response"));
        w.write_short(1234);
        w.write_byte(123);
        w.write_text(Some("world"));
    })
}

fn update_clan_chat() -> Vec<u8> {
    send_short(protocol::UPDATE_CLAN_CHAT, |w| {
        w.write_text(Some("display"));
        w.write_bool(false);
        write_rs_long(w, "clan");
        w.write_byte(123);
        w.write_byte(1);
        w.write_text(Some("member"));
        w.write_bool(true);
        w.write_text(Some("response"));
        w.write_short(1234);
        w.write_byte(123);
        w.write_text(Some("world"));
    })
}

fn leave_clan_chat() -> Vec<u8> {
    send_short(protocol::UPDATE_CLAN_CHAT, |_w| {})
}

fn inventory_items() -> Vec<u8> {
    send_short(protocol::INTERFACE_ITEMS, |w| {
        w.write_short(1234);
        w.write_bool(true);
        w.write_short(2);
        // item 1, amount 3
        w.write_byte_add(3);
        w.write_short_add(2);
        // item 2, amount 4
        w.write_byte_add(4);
        w.write_short_add(3);
    })
}

fn context_menu_option() -> Vec<u8> {
    let option = "option";
    send_byte(protocol::PLAYER_OPTION, |w| {
        w.write_short_add_little(1234);
        w.write_text(Some(option));
        w.write_byte_subtract(123);
        w.write_bool_add(true);
    })
}

fn friends_list() -> Vec<u8> {
    send_short(protocol::UPDATE_FRIENDS, |w| {
        w.write_bool(true);
        w.write_text(Some("name"));
        w.write_text(Some("previous"));
        w.write_short(12);
        w.write_byte(123);
        w.write_text(Some("world"));
        w.write_bool(true);
    })
}

fn format_name(name: &str) -> String {
    name.to_ascii_lowercase().replace(' ', "_")
}

fn write_ignore_names(w: &mut PacketWriter, name: &str, previous: &str) {
    w.write_text(Some(name));
    let formatted = format_name(name);
    w.write_text(Some(if previous == formatted {
        ""
    } else {
        formatted.as_str()
    }));
    w.write_text(Some(previous));
    let formatted = format_name(previous);
    w.write_text(Some(if previous == formatted {
        ""
    } else {
        formatted.as_str()
    }));
}

fn ignores_list() -> Vec<u8> {
    send_short(protocol::UNLOCK_IGNORES, |w| {
        w.write_byte(1);
        write_ignore_names(w, "name", "previous");
    })
}

fn update_ignore_list() -> Vec<u8> {
    send_byte(protocol::UPDATE_IGNORE, |w| {
        w.write_bool(true);
        write_ignore_names(w, "name", "previous");
    })
}

fn animate_interface() -> Vec<u8> {
    let packed = interface_pack(123, 345);
    send_fixed(protocol::INTERFACE_ANIMATION, |w| {
        w.write_short(12_345);
        w.write_int_middle(packed);
    })
}

fn close_interface() -> Vec<u8> {
    let packed = interface_pack(123, 345);
    send_fixed(protocol::INTERFACE_CLOSE, |w| {
        w.write_int(packed);
    })
}

fn colour_interface_rgb() -> Vec<u8> {
    let packed = interface_pack(123, 345);
    let colour = (123 << 10) + (234 << 5) + 255;
    send_fixed(protocol::INTERFACE_COLOUR, |w| {
        w.write_short_add(colour);
        w.write_int_little(packed);
    })
}

fn colour_interface() -> Vec<u8> {
    let packed = interface_pack(123, 345);
    send_fixed(protocol::INTERFACE_COLOUR, |w| {
        w.write_short_add(12_345);
        w.write_int_little(packed);
    })
}

fn npc_dialogue_head() -> Vec<u8> {
    let packed = interface_pack(123, 345);
    send_fixed(protocol::INTERFACE_NPC_HEAD, |w| {
        w.write_int_little(packed);
        w.write_short_add(12_345);
    })
}

fn player_dialogue_head() -> Vec<u8> {
    let packed = interface_pack(123, 345);
    send_fixed(protocol::INTERFACE_PLAYER_HEAD, |w| {
        w.write_int_middle(packed);
    })
}

fn interface_item() -> Vec<u8> {
    let packed = interface_pack(123, 345);
    send_fixed(protocol::INTERFACE_ITEM, |w| {
        w.write_short_little(12_345);
        w.write_int_inverse_middle(packed);
        w.write_int(23_456);
    })
}

fn interface_item_update() -> Vec<u8> {
    send_short(protocol::INTERFACE_ITEMS_UPDATE, |w| {
        w.write_short(123);
        w.write_bool(false);

        w.write_smart(1234);
        w.write_short(12_345 + 1);
        w.write_byte(255);
        w.write_int(23_456);

        w.write_smart(123);
        w.write_short(12_345 + 1);
        w.write_byte(234);
    })
}

fn open_interface() -> Vec<u8> {
    let packed = interface_pack(123, 345);
    send_fixed(protocol::INTERFACE_OPEN, |w| {
        w.write_short_little(12_345);
        w.write_int_little(packed);
        w.write_bool_add(true);
    })
}

fn interface_settings() -> Vec<u8> {
    let packed = interface_pack(1234, 456);
    send_fixed(protocol::INTERFACE_COMPONENT_SETTINGS, |w| {
        w.write_short_add(6789);
        w.write_short_little(2345);
        w.write_int(packed);
        w.write_int_inverse_middle(12_345);
    })
}

fn interface_scroll() -> Vec<u8> {
    let packed = interface_pack(123, 456);
    send_fixed(protocol::INTERFACE_SCROLL_VERTICAL, |w| {
        w.write_int_inverse_middle(packed);
        w.write_short_add(23_456);
    })
}

fn interface_sprite() -> Vec<u8> {
    let packed = interface_pack(123, 456);
    send_fixed(protocol::INTERFACE_SPRITE, |w| {
        w.write_short_add(12_345);
        w.write_int_inverse_middle(packed);
    })
}

fn interface_text() -> Vec<u8> {
    let packed = interface_pack(123, 456);
    let text = "text";
    send_short(protocol::INTERFACE_TEXT, |w| {
        w.write_int_little(packed);
        w.write_text(Some(text));
    })
}

fn update_interface() -> Vec<u8> {
    send_fixed(protocol::INTERFACE_WINDOW, |w| {
        w.write_byte_inverse(456);
        w.write_short_add(123);
    })
}

fn interface_visibility() -> Vec<u8> {
    let packed = interface_pack(123, 456);
    send_fixed(protocol::INTERFACE_COMPONENT_VISIBILITY, |w| {
        w.write_bool_add(true);
        w.write_int_little(packed);
    })
}

fn login() -> Vec<u8> {
    let mut client = Client::new(Some(IsaacCipher::new(TEST_SEED)));
    client.send(-1, -1, PacketType::Fixed, |w| {
        w.write_byte(2); // Response.SUCCESS
        w.write_byte((13 + string_len_bytes("name")) as i32);
        w.write_byte(123);
        w.write_byte(0);
        w.write_byte(0);
        w.write_byte(0);
        w.write_byte(0);
        w.write_byte(0);
        w.write_short(1234);
        w.write_bool(false);
        w.write_medium(0);
        w.write_bool(false);
        w.write_text(Some("name"));
    });
    client.into_bytes()
}

fn logout() -> Vec<u8> {
    send_fixed(protocol::LOGOUT, |_w| {})
}

fn map_init_payload(
    client_tile: Option<i32>,
    player_regions: Option<&[i32]>,
    client_index: Option<usize>,
) -> Vec<u8> {
    match (client_tile, player_regions, client_index) {
        (Some(client_tile), Some(player_regions), Some(client_index)) => {
            let mut bits = BitWriter::new();
            bits.write_bits(30, client_tile as u32);
            for (index, region) in player_regions.iter().copied().enumerate() {
                if index != client_index {
                    bits.write_bits(18, region as u32);
                }
            }
            bits.into_bytes()
        }
        _ => Vec::new(),
    }
}

fn map_region() -> Vec<u8> {
    let client_tile = Some(123_456);
    let player_regions = [4321];
    let client_index = Some(1234usize);
    let init = map_init_payload(client_tile, Some(&player_regions), client_index);

    let mut payload = Vec::new();
    payload.extend_from_slice(&init);

    let mut w = PacketWriter::new();
    w.write_byte_subtract(12);
    w.write_short_add_little(456);
    w.write_short_little(123);
    w.write_bool_inverse(true);
    for _ in 0..4 {
        w.write_int(0);
    }
    payload.extend_from_slice(w.as_bytes());

    let mut client = with_cipher_client();
    client.send_payload(protocol::REGION, PacketType::Short, &payload);
    client.into_bytes()
}

fn dynamic_map_region() -> Vec<u8> {
    let client_tile = Some(123_456);
    let player_regions = [4321];
    let client_index = Some(1234usize);
    let init = map_init_payload(client_tile, Some(&player_regions), client_index);

    let zones: [Option<u32>; 2] = [Some(432), Some(1)];
    let mut zone_bits = BitWriter::new();
    for zone in zones {
        zone_bits.write_bit(zone.is_some());
        if let Some(zone) = zone {
            zone_bits.write_bits(26, zone);
        }
    }
    let zone_bits = zone_bits.into_bytes();

    let mut payload = Vec::new();
    payload.extend_from_slice(&init);

    let mut w = PacketWriter::new();
    w.write_byte(12);
    w.write_short_add_little(456);
    w.write_bool(true);
    w.write_short_add(123);
    w.write_byte_add(3); // DynamicRegionLoadType.LARGE
    payload.extend_from_slice(w.as_bytes());
    payload.extend_from_slice(&zone_bits);
    for _ in 0..4 {
        payload.extend_from_slice(&0i32.to_be_bytes());
    }

    let mut client = with_cipher_client();
    client.send_payload(protocol::DYNAMIC_REGION, PacketType::Short, &payload);
    client.into_bytes()
}

fn minimap_state() -> Vec<u8> {
    send_fixed(protocol::MINIMAP_STATE, |w| {
        w.write_byte(123);
    })
}

fn update_npcs() -> Vec<u8> {
    send_short(protocol::NPC_UPDATING, |_w| {})
}

fn animate_object() -> Vec<u8> {
    send_fixed(protocol::OBJECT_ANIMATION, |w| {
        w.write_short_add_little(12_345);
        w.write_byte_add((12 << 2) | 21);
        w.write_int_inverse_middle(123_456);
    })
}

fn preload_object() -> Vec<u8> {
    send_fixed(protocol::OBJECT_PRE_FETCH, |w| {
        w.write_short(12_345);
        w.write_byte(123);
    })
}

fn update_players() -> Vec<u8> {
    send_short(protocol::PLAYER_UPDATING, |_w| {})
}

fn add_projectile_half_tile() -> Vec<u8> {
    send_fixed(protocol::batch::PROJECTILE_DISPLACE, |w| {
        w.write_byte(123);
        w.write_byte(0);
        w.write_byte(12);
        w.write_byte(21);
        w.write_short(1234);
        w.write_short(4321);
        w.write_short(12_345);
        w.write_byte(23);
        w.write_byte(32);
        w.write_short(234);
        w.write_short(432);
        w.write_byte(45);
        w.write_short(5432);
    })
}

fn run_energy() -> Vec<u8> {
    send_fixed(protocol::RUN_ENERGY, |w| {
        w.write_byte(123);
    })
}

fn script() -> Vec<u8> {
    send_short(protocol::SCRIPT, |w| {
        w.write_text(Some("sis"));
        w.write_text(Some("string"));
        w.write_int(123);
        w.write_byte(0);
        w.write_int(12_345);
    })
}

fn skill_level() -> Vec<u8> {
    send_fixed(protocol::SKILL_LEVEL, |w| {
        w.write_byte_subtract(99);
        w.write_byte_inverse(123);
        w.write_int_middle(123_456);
    })
}

fn music_track() -> Vec<u8> {
    send_fixed(protocol::PLAY_MUSIC, |w| {
        w.write_byte_subtract(123);
        w.write_byte_subtract(255);
        w.write_short_add_little(12_345);
    })
}

fn sound_effect() -> Vec<u8> {
    send_fixed(protocol::SOUND_EFFECT, |w| {
        w.write_short(12_345);
        w.write_byte(123);
        w.write_short(23_456);
        w.write_byte(123);
        w.write_short(4567);
    })
}

fn midi() -> Vec<u8> {
    send_fixed(protocol::MIDI_SOUND, |w| {
        w.write_short(12_345);
        w.write_byte(234);
        w.write_short(23_456);
        w.write_byte(123);
        w.write_short(4321);
    })
}

fn jingle() -> Vec<u8> {
    send_fixed(protocol::JINGLE, |w| {
        w.write_medium(0);
        w.write_short_add_little(12_345);
        w.write_byte_inverse(123);
    })
}

fn tile_text() -> Vec<u8> {
    send_byte(protocol::TILE_TEXT, |w| {
        w.write_byte(0);
        w.write_byte(123_456);
        w.write_short(12_345);
        w.write_byte(123);
        w.write_medium(654_321);
        w.write_text(Some("message"));
    })
}

fn varbit_small() -> Vec<u8> {
    send_fixed(protocol::CLIENT_VARBIT, |w| {
        w.write_byte_add(123);
        w.write_short_little(12_345);
    })
}

fn varbit_large() -> Vec<u8> {
    send_fixed(protocol::CLIENT_VARBIT_LARGE, |w| {
        w.write_short_add(12_345);
        w.write_int_inverse_middle(1234);
    })
}

fn varc_small() -> Vec<u8> {
    send_fixed(protocol::CLIENT_VARC, |w| {
        w.write_byte(123);
        w.write_short_add_little(12_345);
    })
}

fn varc_large() -> Vec<u8> {
    send_fixed(protocol::CLIENT_VARC_LARGE, |w| {
        w.write_int_little(1234);
        w.write_short_little(12_345);
    })
}

fn varcstr() -> Vec<u8> {
    send_byte(protocol::CLIENT_VARC_STR, |w| {
        w.write_text(Some("message"));
        w.write_short_add(12_345);
    })
}

fn varp_small() -> Vec<u8> {
    send_fixed(protocol::CLIENT_VARP, |w| {
        w.write_short(12_345);
        w.write_byte(123);
    })
}

fn varp_large() -> Vec<u8> {
    send_fixed(protocol::CLIENT_VARP_LARGE, |w| {
        w.write_int_inverse_middle(1234);
        w.write_short_add(12_345);
    })
}

fn weight() -> Vec<u8> {
    send_fixed(protocol::PLAYER_WEIGHT, |w| {
        w.write_short(12_345);
    })
}

fn clear_zone() -> Vec<u8> {
    send_fixed(protocol::CLEAR_ZONE, |w| {
        w.write_byte_add(12);
        w.write_byte_inverse(234);
        w.write_byte_inverse(123);
    })
}

fn update_zone() -> Vec<u8> {
    send_fixed(protocol::UPDATE_ZONE, |w| {
        w.write_byte_inverse(123);
        w.write_byte_add(12);
        w.write_byte_add(234);
    })
}

pub fn encode_named_with(ctx: &mut EncodeContext, name: &str) -> Option<Vec<u8>> {
    Some(match name {
        "move camera" => move_camera(TEST_SEED, 123, 234, 1234, 23, 32),
        "turn camera" => turn_camera(TEST_SEED, 123, 234, 1234, 23, 32),
        "shake camera" => shake_camera(TEST_SEED, 123, 234, 1234, 23, 32),
        "clear camera" => clear_camera(TEST_SEED),
        "message" => game_message(
            TEST_SEED,
            "message",
            123,
            123_456,
            Some("name"),
            Some("formatted"),
        ),
        "public chat" => public_chat(),
        "public quick chat" => public_quick_chat(),
        "private chat from" => {
            let message = b"message";
            send_byte(protocol::PRIVATE_CHAT_FROM, |w| {
                write_name(w, "display", "name");
                ctx.write_random(w);
                w.write_byte(123);
                w.write_bytes(message);
            })
        }
        "private quick chat from" => {
            let data = [12u8, 21u8, 23u8];
            send_byte(protocol::PRIVATE_QUICK_CHAT_FROM, |w| {
                write_name(w, "display", "display");
                ctx.write_random(w);
                w.write_byte(123);
                w.write_short(1234);
                w.write_bytes(&data);
            })
        }
        "private chat to" => private_chat_to(),
        "private quick chat to" => private_quick_chat_to(),
        "public status" => public_status(),
        "private status" => private_status(),
        "clan chat" => {
            let data = b"message";
            send_byte(protocol::CLAN_CHAT, |w| {
                write_name(w, "display", "response");
                write_rs_long(w, "clan");
                ctx.write_random(w);
                w.write_byte(123);
                w.write_bytes(data);
            })
        }
        "clan quick chat" => {
            let data = b"message";
            send_byte(protocol::CLAN_QUICK_CHAT, |w| {
                write_name(w, "display", "response");
                write_rs_long(w, "clan");
                ctx.write_random(w);
                w.write_byte(123);
                w.write_short(1234);
                w.write_bytes(data);
            })
        }
        "append clan chat" => append_clan_chat(),
        "update clan chat" => update_clan_chat(),
        "leave clan chat" => leave_clan_chat(),
        "inventory items" => inventory_items(),
        "context menu option" => context_menu_option(),
        "friends list" => friends_list(),
        "ignores list" => ignores_list(),
        "update ignore list" => update_ignore_list(),
        "animate interface" => animate_interface(),
        "close interface" => close_interface(),
        "colour interface rgb" => colour_interface_rgb(),
        "colour interface" => colour_interface(),
        "npc dialogue head" => npc_dialogue_head(),
        "player dialogue head" => player_dialogue_head(),
        "interface item" => interface_item(),
        "interface item update" => interface_item_update(),
        "open interface" => open_interface(),
        "interface settings" => interface_settings(),
        "interface scroll" => interface_scroll(),
        "interface sprite" => interface_sprite(),
        "interface text" => interface_text(),
        "update interface" => update_interface(),
        "interface visibility" => interface_visibility(),
        "login" => login(),
        "logout" => logout(),
        "map region" => map_region(),
        "dynamic map region" => dynamic_map_region(),
        "minimap state" => minimap_state(),
        "update npcs" => update_npcs(),
        "animate object" => animate_object(),
        "preload object" => preload_object(),
        "update players" => update_players(),
        "add projectile half tile" => add_projectile_half_tile(),
        "run energy" => run_energy(),
        "script" => script(),
        "skill level" => skill_level(),
        "music track" => music_track(),
        "sound effect" => sound_effect(),
        "midi" => midi(),
        "jingle" => jingle(),
        "tile text" => tile_text(),
        "varbit small" => varbit_small(),
        "varbit large" => varbit_large(),
        "varc small" => varc_small(),
        "varc large" => varc_large(),
        "varcstr" => varcstr(),
        "varp small" => varp_small(),
        "varp large" => varp_large(),
        "weight" => weight(),
        "clear zone" => clear_zone(),
        "update zone" => update_zone(),
        _ => return None,
    })
}

pub fn encode_named(name: &str) -> Option<Vec<u8>> {
    let mut ctx = EncodeContext::new();
    encode_named_with(&mut ctx, name)
}
