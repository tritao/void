#[derive(Debug, Default, Clone)]
pub struct PacketWriter {
    buf: Vec<u8>,
}

impl PacketWriter {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.buf
    }

    pub fn write_byte(&mut self, value: i32) {
        self.buf.push(value as i8 as u8);
    }

    pub fn write_bool(&mut self, value: bool) {
        self.write_byte(if value { 1 } else { 0 });
    }

    pub fn write_byte_add(&mut self, value: i32) {
        self.write_byte(value.wrapping_add(128));
    }

    pub fn write_bool_add(&mut self, value: bool) {
        self.write_byte_add(if value { 1 } else { 0 });
    }

    pub fn write_byte_inverse(&mut self, value: i32) {
        self.write_byte(value.wrapping_neg());
    }

    pub fn write_bool_inverse(&mut self, value: bool) {
        self.write_byte_inverse(if value { 1 } else { 0 });
    }

    pub fn write_byte_subtract(&mut self, value: i32) {
        self.write_byte(value.wrapping_neg().wrapping_add(128));
    }

    pub fn write_bool_subtract(&mut self, value: bool) {
        self.write_byte_subtract(if value { 1 } else { 0 });
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn write_short(&mut self, value: i32) {
        let raw = value as i16 as u16;
        self.buf.extend_from_slice(&raw.to_be_bytes());
    }

    pub fn write_short_little(&mut self, value: i32) {
        let raw = value as i16 as u16;
        self.buf.extend_from_slice(&raw.to_le_bytes());
    }

    pub fn write_short_add(&mut self, value: i32) {
        self.write_byte(value >> 8);
        self.write_byte_add(value);
    }

    pub fn write_short_add_little(&mut self, value: i32) {
        self.write_byte_add(value);
        self.write_byte(value >> 8);
    }

    pub fn write_int(&mut self, value: i32) {
        self.buf.extend_from_slice(&(value as u32).to_be_bytes());
    }

    pub fn write_int_little(&mut self, value: i32) {
        self.buf.extend_from_slice(&(value as u32).to_le_bytes());
    }

    pub fn write_int_middle(&mut self, value: i32) {
        self.write_byte(value >> 8);
        self.write_byte(value);
        self.write_byte(value >> 24);
        self.write_byte(value >> 16);
    }

    pub fn write_int_inverse(&mut self, value: i32) {
        self.write_byte(value >> 8);
        self.write_byte(value >> 24);
        self.write_byte(value >> 16);
        self.write_byte_inverse(value);
    }

    pub fn write_int_inverse_middle(&mut self, value: i32) {
        self.write_byte(value >> 16);
        self.write_byte(value >> 24);
        self.write_byte(value);
        self.write_byte(value >> 8);
    }

    pub fn write_medium(&mut self, value: i32) {
        self.write_byte(value >> 16);
        self.write_byte(value >> 8);
        self.write_byte(value);
    }

    pub fn write_long(&mut self, value: u64) {
        self.buf.extend_from_slice(&value.to_be_bytes());
    }

    pub fn write_smart(&mut self, value: i32) {
        if value >= 128 {
            self.write_short(value.wrapping_add(32_768));
        } else {
            self.write_byte(value);
        }
    }

    pub fn write_text(&mut self, value: Option<&str>) {
        if let Some(text) = value {
            self.write_bytes(text.as_bytes());
        }
        self.write_byte(0);
    }
}
