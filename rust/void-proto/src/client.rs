use crate::{isaac::IsaacCipher, writer::PacketWriter};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketType {
    Fixed,
    Byte,
    Short,
}

#[derive(Debug)]
pub struct Client {
    writer: PacketWriter,
    cipher_out: Option<IsaacCipher>,
}

impl Client {
    pub fn new(cipher_out: Option<IsaacCipher>) -> Self {
        Self {
            writer: PacketWriter::new(),
            cipher_out,
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.writer.into_bytes()
    }

    pub fn send(
        &mut self,
        opcode: i32,
        size: i32,
        ty: PacketType,
        f: impl FnOnce(&mut PacketWriter),
    ) {
        self.header(opcode, size, ty);
        f(&mut self.writer);
    }

    pub fn send_payload(&mut self, opcode: i32, ty: PacketType, payload: &[u8]) {
        let size = match ty {
            PacketType::Fixed => -1,
            PacketType::Byte | PacketType::Short => payload.len() as i32,
        };
        self.header(opcode, size, ty);
        self.writer.write_bytes(payload);
    }

    fn header(&mut self, opcode: i32, size: i32, ty: PacketType) {
        if opcode < 0 {
            return;
        }

        if let Some(cipher) = self.cipher_out.as_mut() {
            if opcode >= 128 {
                self.writer
                    .write_byte(((opcode >> 8) + 128) + (cipher.next_int() as i32));
                self.writer.write_byte(opcode + (cipher.next_int() as i32));
            } else {
                self.writer.write_byte(opcode + (cipher.next_int() as i32));
            }
        } else {
            self.writer.write_smart(opcode);
        }

        match ty {
            PacketType::Fixed => {}
            PacketType::Byte => self.writer.write_byte(size),
            PacketType::Short => self.writer.write_short(size),
        }
    }
}
