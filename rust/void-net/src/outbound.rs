use std::io;

use bytes::{BufMut, Bytes, BytesMut};
use tokio_util::codec::Encoder;
use void_proto::{client::PacketType, isaac::IsaacCipher};

#[derive(Debug, Clone)]
pub enum CipherOut {
    Plain,
    Isaac(Box<IsaacCipher>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutboundPacket {
    pub opcode: i32,
    pub ty: PacketType,
    pub payload: Bytes,
}

impl OutboundPacket {
    pub fn new(opcode: i32, ty: PacketType, payload: impl Into<Bytes>) -> Self {
        Self {
            opcode,
            ty,
            payload: payload.into(),
        }
    }
}

#[derive(Debug)]
pub struct ServerOutboundCodec {
    cipher_out: CipherOut,
}

impl ServerOutboundCodec {
    pub fn new(cipher_out: CipherOut) -> Self {
        Self { cipher_out }
    }

    fn invalid_data(msg: impl Into<String>) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, msg.into())
    }

    fn write_smart(dst: &mut BytesMut, value: i32) -> Result<(), io::Error> {
        if value < 0 {
            return Err(Self::invalid_data(format!("negative smart {value}")));
        }
        if value >= 128 {
            let raw = value
                .checked_add(32_768)
                .ok_or_else(|| Self::invalid_data("smart overflow"))?;
            if raw > u16::MAX as i32 {
                return Err(Self::invalid_data(format!("smart too large {value}")));
            }
            dst.put_u16(raw as u16);
        } else {
            dst.put_u8(value as u8);
        }
        Ok(())
    }

    fn write_header(
        cipher_out: &mut CipherOut,
        dst: &mut BytesMut,
        opcode: i32,
        ty: PacketType,
        size: usize,
    ) -> Result<(), io::Error> {
        if opcode < 0 {
            return Ok(());
        }

        match cipher_out {
            CipherOut::Plain => Self::write_smart(dst, opcode)?,
            CipherOut::Isaac(cipher) => {
                if opcode >= 128 {
                    let a = ((opcode >> 8) + 128) as u32;
                    let b = opcode as u32;
                    dst.put_u8(a.wrapping_add(cipher.next_int()) as u8);
                    dst.put_u8(b.wrapping_add(cipher.next_int()) as u8);
                } else {
                    dst.put_u8((opcode as u32).wrapping_add(cipher.next_int()) as u8);
                }
            }
        }

        match ty {
            PacketType::Fixed => {}
            PacketType::Byte => {
                if size > u8::MAX as usize {
                    return Err(Self::invalid_data(format!("byte size too large {size}")));
                }
                dst.put_u8(size as u8);
            }
            PacketType::Short => {
                if size > u16::MAX as usize {
                    return Err(Self::invalid_data(format!("short size too large {size}")));
                }
                dst.put_u16(size as u16);
            }
        }

        Ok(())
    }
}

impl Encoder<OutboundPacket> for ServerOutboundCodec {
    type Error = io::Error;

    fn encode(&mut self, item: OutboundPacket, dst: &mut BytesMut) -> Result<(), Self::Error> {
        let len = item.payload.len();
        Self::write_header(&mut self.cipher_out, dst, item.opcode, item.ty, len)?;
        dst.put_slice(&item.payload);
        Ok(())
    }
}
