use crate::writer::PacketWriter;

fn offset(tile: i32, bit: u32) -> i32 {
    let x = ((tile >> 14) & 0x3fff).rem_euclid(8);
    let y = (tile & 0x3fff).rem_euclid(8);
    (x << bit) | y
}

pub fn floor_item_addition(tile: i32, id: i32, amount: i32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_short_little(amount);
    w.write_short_little(id);
    w.write_byte(offset(tile, 4));
    w.into_bytes()
}

pub fn floor_item_removal(tile: i32, id: i32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_short_add_little(id);
    w.write_byte_subtract(offset(tile, 4));
    w.into_bytes()
}

pub fn floor_item_reveal(tile: i32, id: i32, amount: i32, owner_index: i32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_short_little(amount);
    w.write_byte(offset(tile, 4));
    w.write_short_add(id);
    w.write_short_add(owner_index);
    w.into_bytes()
}

pub fn floor_item_update(tile: i32, id: i32, stack: i32, combined: i32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_byte(offset(tile, 4));
    w.write_short(id);
    w.write_short(stack);
    w.write_short(combined);
    w.into_bytes()
}

pub fn graphic_addition(tile: i32, id: i32, height: i32, delay: i32, rotation: i32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_byte(offset(tile, 4));
    w.write_short(id);
    w.write_byte(height);
    w.write_short(delay);
    w.write_byte(rotation);
    w.into_bytes()
}

pub fn midi_addition(
    tile: i32,
    id: i32,
    radius: i32,
    repeat: i32,
    delay: i32,
    volume: i32,
    speed: i32,
) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_byte(offset(tile, 4));
    w.write_short(id);
    w.write_byte((radius << 4) | repeat);
    w.write_byte(delay);
    w.write_byte(volume);
    w.write_short(speed);
    w.into_bytes()
}

pub fn object_addition(tile: i32, id: i32, obj_type: i32, rotation: i32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_byte_subtract((obj_type << 2) | rotation);
    w.write_short(id);
    w.write_byte_add(offset(tile, 4));
    w.into_bytes()
}

pub fn object_animation(tile: i32, id: i32, obj_type: i32, rotation: i32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_short_little(id);
    w.write_byte_subtract(offset(tile, 4));
    w.write_byte_inverse((obj_type << 2) | rotation);
    w.into_bytes()
}

pub fn object_removal(tile: i32, obj_type: i32, rotation: i32) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_byte_add((obj_type << 2) | rotation);
    w.write_byte(offset(tile, 4));
    w.into_bytes()
}

#[allow(clippy::too_many_arguments)]
pub fn projectile_addition(
    tile: i32,
    id: i32,
    index: i32,
    direction_x: i32,
    direction_y: i32,
    start_height: i32,
    end_height: i32,
    delay: i32,
    flight_time: i32,
    curve: i32,
    start_offset: i32,
) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_byte(offset(tile, 3));
    w.write_byte(direction_x);
    w.write_byte(direction_y);
    w.write_short(index);
    w.write_short(id);
    w.write_byte(start_height);
    w.write_byte(end_height);
    w.write_short(delay);
    w.write_short(delay + flight_time);
    w.write_byte(curve);
    w.write_short(start_offset);
    w.into_bytes()
}

pub fn sound_addition(
    tile: i32,
    id: i32,
    radius: i32,
    repeat: i32,
    delay: i32,
    volume: i32,
    speed: i32,
) -> Vec<u8> {
    let mut w = PacketWriter::new();
    w.write_byte(offset(tile, 4));
    w.write_short(id);
    w.write_byte((radius << 4) | repeat);
    w.write_byte(delay);
    w.write_byte(volume);
    w.write_short(speed);
    w.into_bytes()
}
