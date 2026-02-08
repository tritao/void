use bytes::Bytes;
use void_net::outbound::OutboundPacket;
use void_proto::{bits::BitWriter, client::PacketType, protocol, writer::PacketWriter, zone};

const MAX_PLAYERS: usize = 0x800; // 2048, index 0 unused (matches Kotlin MAX_PLAYERS)
const VIEW_RADIUS: i32 = 15; // Kotlin Viewport.VIEW_RADIUS

fn tile_id(x: i32, y: i32, level: i32) -> i32 {
    (y & 0x3fff) + ((x & 0x3fff) << 14) + ((level & 0x3) << 28)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub x: i32,
    pub y: i32,
    pub level: i32,
}

fn region_level_id(region_x: i32, region_y: i32, level: i32) -> i32 {
    (region_y & 0xff) + ((region_x & 0xff) << 8) + ((level & 0x3) << 16)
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

#[derive(Debug, Default)]
struct AlignedBitWriter {
    bits: BitWriter,
    written: usize,
}

impl AlignedBitWriter {
    fn new() -> Self {
        Self::default()
    }

    fn write_bits(&mut self, count: usize, value: u32) {
        self.bits.write_bits(count, value);
        self.written += count;
    }

    fn align_byte(&mut self) {
        let rem = self.written % 8;
        if rem == 0 {
            return;
        }
        let pad = 8 - rem;
        self.write_bits(pad, 0);
    }

    fn into_bytes(mut self) -> Vec<u8> {
        self.align_byte();
        self.bits.into_bytes()
    }
}

fn write_skip(sync: &mut AlignedBitWriter, skip: usize) {
    sync.write_bits(1, 0);
    if skip == 0 {
        sync.write_bits(2, 0);
    } else if skip < 32 {
        sync.write_bits(2, 1);
        sync.write_bits(5, skip as u32);
    } else if skip < 256 {
        sync.write_bits(2, 2);
        sync.write_bits(8, skip as u32);
    } else if skip < 2048 {
        sync.write_bits(2, 3);
        sync.write_bits(11, skip as u32);
    } else {
        // Kotlin doesn't encode skips >= 2048 for this protocol.
        sync.write_bits(2, 3);
        sync.write_bits(11, 2047);
    }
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

pub fn minimap_state(state: i32) -> OutboundPacket {
    let mut w = PacketWriter::new();
    w.write_byte(state);
    OutboundPacket::new(protocol::MINIMAP_STATE, PacketType::Fixed, w.into_bytes())
}

pub fn run_energy(energy: i32) -> OutboundPacket {
    let mut w = PacketWriter::new();
    w.write_byte(energy);
    OutboundPacket::new(protocol::RUN_ENERGY, PacketType::Fixed, w.into_bytes())
}

pub fn update_interface(id: i32, ty: i32) -> OutboundPacket {
    let mut w = PacketWriter::new();
    w.write_byte_inverse(ty);
    w.write_short_add(id);
    OutboundPacket::new(
        protocol::INTERFACE_WINDOW,
        PacketType::Fixed,
        w.into_bytes(),
    )
}

pub fn open_interface(permanent: bool, interface_component: i32, id: i32) -> OutboundPacket {
    let mut w = PacketWriter::new();
    w.write_short_little(id);
    w.write_int_little(interface_component);
    w.write_bool_add(permanent);
    OutboundPacket::new(protocol::INTERFACE_OPEN, PacketType::Fixed, w.into_bytes())
}

pub fn game_message(
    type_id: i32,
    tile: i32,
    name: Option<&str>,
    formatted: Option<&str>,
    text: &str,
) -> OutboundPacket {
    let mask = message_mask(name, formatted);

    // Kotlin truncates messages so the BYTE-length payload stays <= 255.
    let mut message = text.to_string();
    let mut len = message_length(type_id, &message, name, mask, formatted);
    if len > 255 {
        let drop = len - 255;
        let new_len = message.len().saturating_sub(drop);
        message.truncate(new_len);
        len = message_length(type_id, &message, name, mask, formatted);
        debug_assert!(len <= 255);
    }

    let mut w = PacketWriter::new();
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

    OutboundPacket::new(
        protocol::GAME_MESSAGE,
        PacketType::Byte,
        Bytes::from(w.into_bytes()),
    )
}

pub fn map_region_initial(tile_x: i32, tile_y: i32, tile_level: i32) -> OutboundPacket {
    // Kotlin: clientIndex = player.index - 1 (Players start at 1).
    let client_index = 0usize;

    let client_tile = tile_id(tile_x, tile_y, tile_level);
    let region_x = tile_x >> 6;
    let region_y = tile_y >> 6;
    let client_region = region_level_id(region_x, region_y, tile_level);

    // Kotlin RegionLoading.playerRegions is IntArray(MAX_PLAYERS - 1).
    let mut player_regions = vec![0i32; MAX_PLAYERS - 1];
    player_regions[client_index] = client_region;

    let init = map_init_payload(Some(client_tile), Some(&player_regions), Some(client_index));

    let zone_x = tile_x >> 3;
    let zone_y = tile_y >> 3;
    let map_size = 0; // Viewport size index; Kotlin default is 0 (104 tiles).
    let force_refresh = false;
    let zone_radius = 104 >> 4; // Viewport.zoneRadius for tileSize=104.

    let start_region_x = (zone_x - zone_radius) / 8;
    let end_region_x = (zone_x + zone_radius) / 8;
    let start_region_y = (zone_y - zone_radius) / 8;
    let end_region_y = (zone_y + zone_radius) / 8;
    let region_count =
        ((end_region_x - start_region_x) + 1).max(0) * ((end_region_y - start_region_y) + 1).max(0);
    let region_count = region_count as usize;

    let mut payload = Vec::new();
    payload.extend_from_slice(&init);

    let mut w = PacketWriter::new();
    w.write_byte_subtract(map_size);
    w.write_short_add_little(zone_y);
    w.write_short_little(zone_x);
    w.write_bool_inverse(force_refresh);
    for _ in 0..(region_count * 4) {
        w.write_int(0);
    }
    payload.extend_from_slice(w.as_bytes());

    OutboundPacket::new(protocol::REGION, PacketType::Short, payload)
}

pub fn map_region_update(
    tile_x: i32,
    tile_y: i32,
    _tile_level: i32,
    force_refresh: bool,
) -> OutboundPacket {
    let zone_x = tile_x >> 3;
    let zone_y = tile_y >> 3;
    let map_size = 0; // Viewport size index; Kotlin default is 0 (104 tiles).
    let zone_radius = 104 >> 4; // Viewport.zoneRadius for tileSize=104.

    let start_region_x = (zone_x - zone_radius) / 8;
    let end_region_x = (zone_x + zone_radius) / 8;
    let start_region_y = (zone_y - zone_radius) / 8;
    let end_region_y = (zone_y + zone_radius) / 8;
    let region_count =
        ((end_region_x - start_region_x) + 1).max(0) * ((end_region_y - start_region_y) + 1).max(0);
    let region_count = region_count as usize;

    let mut w = PacketWriter::new();
    w.write_byte_subtract(map_size);
    w.write_short_add_little(zone_y);
    w.write_short_little(zone_x);
    w.write_bool_inverse(force_refresh);
    for _ in 0..(region_count * 4) {
        w.write_int(0);
    }

    OutboundPacket::new(protocol::REGION, PacketType::Short, w.into_bytes())
}

pub fn clear_zone(zone_offset_x: i32, zone_offset_y: i32, zone_level: i32) -> OutboundPacket {
    let mut w = PacketWriter::new();
    w.write_byte_add(zone_level);
    w.write_byte_inverse(zone_offset_y);
    w.write_byte_inverse(zone_offset_x);
    OutboundPacket::new(protocol::CLEAR_ZONE, PacketType::Fixed, w.into_bytes())
}

pub fn batch_update_zone(
    zone_offset_x: i32,
    zone_offset_y: i32,
    zone_level: i32,
    messages: &[u8],
) -> OutboundPacket {
    let mut w = PacketWriter::new();
    w.write_byte_inverse(zone_offset_x);
    w.write_byte_subtract(zone_level);
    w.write_byte_subtract(zone_offset_y);
    w.write_bytes(messages);
    OutboundPacket::new(
        protocol::BATCH_UPDATE_ZONE,
        PacketType::Short,
        w.into_bytes(),
    )
}

pub fn floor_item_add_batch(
    zone_offset_x: i32,
    zone_offset_y: i32,
    zone_level: i32,
    tile: Tile,
    item_id: i32,
    amount: i32,
) -> OutboundPacket {
    // Kotlin batch index: Protocol.Batch.FLOOR_ITEM_ADD = 6
    const FLOOR_ITEM_ADD_INDEX: u8 = 6;

    let packed_tile = tile_id(tile.x, tile.y, tile.level);
    let mut messages = Vec::new();
    messages.push(FLOOR_ITEM_ADD_INDEX);
    messages.extend_from_slice(&zone::floor_item_addition(packed_tile, item_id, amount));
    batch_update_zone(zone_offset_x, zone_offset_y, zone_level, &messages)
}

fn default_body_parts_male() -> [i32; 12] {
    // Mirrors Kotlin `BodyParts.DEFAULT_LOOK_MALE` mapped into the 12 `BodyPart` slots.
    let looks = [0i32, 14, 18, 26, 34, 38, 42];
    let mut parts = [0i32; 12];
    parts[8] = looks[0] + 0x100; // Hair
    parts[11] = looks[1] + 0x100; // Beard
    parts[4] = looks[2] + 0x100; // Chest
    parts[6] = looks[3] + 0x100; // Arms
    parts[9] = looks[4] + 0x100; // Hands
    parts[7] = looks[5] + 0x100; // Legs
    parts[10] = looks[6] + 0x100; // Feet
    parts
}

fn write_string_little(w: &mut PacketWriter, value: &str) {
    // Kotlin: writeByte(0) then bytes in reverse order, no terminator.
    w.write_byte(0);
    for b in value.as_bytes().iter().rev().copied() {
        w.write_byte(b as i32);
    }
}

fn appearance_length(display_name: &str, transform: i32, body_parts: &[i32; 12]) -> usize {
    // Kotlin: 17 + displayName.length + if (transform != -1) 14 else sum(parts)
    let base = 17 + display_name.len();
    if transform != -1 {
        return base + 14;
    }
    let parts_len: usize = body_parts
        .iter()
        .copied()
        .map(|p| if p == 0 { 1 } else { 2 })
        .sum();
    base + parts_len
}

fn write_appearance_default(w: &mut PacketWriter, display_name: &str) {
    // Minimal, Kotlin-compatible appearance block (no transform, defaults).
    let transform = -1;
    let emote = 1426;
    let combat_level = 3;
    let summoning_combat_level = 0;
    let colours = [0i32; 5];
    let body_parts = default_body_parts_male();

    let len = appearance_length(display_name, transform, &body_parts);
    w.write_byte(len as i32);

    w.write_bool(false); // transform != -1
    w.write_byte(-1); // showSkillLevel=false => -1 marker
    w.write_byte(summoning_combat_level);
    w.write_byte(combat_level);
    write_string_little(w, display_name);
    w.write_short_little(emote);

    for i in (0..=4).rev() {
        w.write_byte(colours[i]);
    }

    for index in (0..=11).rev() {
        let part = body_parts[index];
        if part == 0 {
            w.write_byte(0);
        } else {
            w.write_short_little(part);
        }
    }

    w.write_bool(false); // hidden
    w.write_byte(-1); // headIcon
    w.write_byte(-1); // skull
    w.write_byte(-1); // title
    w.write_byte(0); // gender/title/skill flags
}

pub fn player_update_initial(display_name: &str) -> OutboundPacket {
    // Minimal first update: local player "Update" with Appearance, no other players.
    let changes = player_changes_local_update_with_visuals();

    let mut updates = PacketWriter::new();
    updates.write_byte(0x10); // VisualMask.APPEARANCE_MASK
    write_appearance_default(&mut updates, display_name);

    let mut payload = Vec::new();
    payload.extend_from_slice(&changes);
    payload.extend_from_slice(updates.as_bytes());

    OutboundPacket::new(protocol::PLAYER_UPDATING, PacketType::Short, payload)
}

fn player_changes_local_update_with_visuals() -> Vec<u8> {
    // Locals active=true: self Update (0) with visuals.
    let mut locals = AlignedBitWriter::new();
    locals.write_bits(1, 1);
    locals.write_bits(1, 1);
    locals.write_bits(2, 0);
    let mut changes = locals.into_bytes();

    // Globals active=false: skip all other indices.
    let mut globals = AlignedBitWriter::new();
    let global_count = MAX_PLAYERS - 2; // indices 1..MAX-1 excluding self=1
    let skip = global_count.saturating_sub(1);
    write_skip(&mut globals, skip);
    changes.extend_from_slice(&globals.into_bytes());
    changes
}

pub fn player_update_tick(last_seen: Tile, tile: Tile) -> OutboundPacket {
    let changes = player_changes_local_movement(last_seen, tile);
    OutboundPacket::new(protocol::PLAYER_UPDATING, PacketType::Short, changes)
}

fn player_changes_local_movement(last_seen: Tile, tile: Tile) -> Vec<u8> {
    // Locals active=true: either skip (no change) or Tele update with no visuals.
    let dx = tile.x.wrapping_sub(last_seen.x);
    let dy = tile.y.wrapping_sub(last_seen.y);
    let dl = tile.level.wrapping_sub(last_seen.level);

    let mut locals = AlignedBitWriter::new();
    if dx == 0 && dy == 0 && dl == 0 {
        write_skip(&mut locals, 0);
    } else {
        // has-update=1, has-visuals=0, updateType=Tele(3)
        locals.write_bits(1, 1);
        locals.write_bits(1, 0);
        locals.write_bits(2, 3);

        let local = dx.abs() <= VIEW_RADIUS && dy.abs() <= VIEW_RADIUS;
        locals.write_bits(1, if local { 0 } else { 1 });
        if local {
            let packed = (dy & 0x1f) | ((dx & 0x1f) << 5) | ((dl & 0x3) << 10);
            locals.write_bits(12, packed as u32);
        } else {
            let packed = (dy & 0x3fff) + ((dx & 0x3fff) << 14) + ((dl & 0x3) << 28);
            locals.write_bits(30, packed as u32);
        }
    }
    let mut changes = locals.into_bytes();

    // Globals active=false: skip all other indices.
    let mut globals = AlignedBitWriter::new();
    let global_count = MAX_PLAYERS - 2; // indices 1..MAX-1 excluding self=1
    let skip = global_count.saturating_sub(1);
    write_skip(&mut globals, skip);
    changes.extend_from_slice(&globals.into_bytes());
    changes
}

pub fn update_npcs() -> OutboundPacket {
    OutboundPacket::new(protocol::NPC_UPDATING, PacketType::Short, Vec::<u8>::new())
}
