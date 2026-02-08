use std::io;

use bytes::{Buf, Bytes, BytesMut};
use tokio_util::codec::Decoder;
use void_proto::{
    decode::{decoder_length, BYTE, SHORT},
    isaac::IsaacCipher,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboundFrame {
    pub opcode: u8,
    pub payload: Bytes,
}

#[derive(Debug, Clone)]
pub enum CipherIn {
    Plain,
    Isaac(Box<IsaacCipher>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VarLen {
    Byte,
    Short,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DecodeState {
    Opcode,
    Length { opcode: u8, ty: VarLen },
    Payload { opcode: u8, len: usize },
}

#[derive(Debug)]
pub struct ClientInboundCodec {
    state: DecodeState,
    cipher_in: CipherIn,
    max_payload_len: usize,
}

impl ClientInboundCodec {
    pub fn new(cipher_in: CipherIn) -> Self {
        Self {
            state: DecodeState::Opcode,
            cipher_in,
            max_payload_len: 64 * 1024,
        }
    }

    pub fn with_max_payload_len(mut self, max_payload_len: usize) -> Self {
        self.max_payload_len = max_payload_len;
        self
    }

    fn decode_opcode(&mut self, raw: u8) -> u8 {
        match &mut self.cipher_in {
            CipherIn::Plain => raw,
            CipherIn::Isaac(cipher) => raw.wrapping_sub((cipher.next_int() & 0xff) as u8),
        }
    }

    fn invalid_data(msg: impl Into<String>) -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, msg.into())
    }
}

impl Decoder for ClientInboundCodec {
    type Item = InboundFrame;
    type Error = io::Error;

    fn decode(&mut self, src: &mut BytesMut) -> Result<Option<Self::Item>, Self::Error> {
        loop {
            match self.state {
                DecodeState::Opcode => {
                    if src.is_empty() {
                        return Ok(None);
                    }
                    let raw = src.get_u8();
                    let opcode = self.decode_opcode(raw);
                    let len = decoder_length(opcode)
                        .ok_or_else(|| Self::invalid_data(format!("unknown opcode {opcode}")))?;

                    self.state = if len == BYTE {
                        DecodeState::Length {
                            opcode,
                            ty: VarLen::Byte,
                        }
                    } else if len == SHORT {
                        DecodeState::Length {
                            opcode,
                            ty: VarLen::Short,
                        }
                    } else if len >= 0 {
                        DecodeState::Payload {
                            opcode,
                            len: len as usize,
                        }
                    } else {
                        return Err(Self::invalid_data(format!(
                            "invalid length mapping for opcode {opcode}: {len}"
                        )));
                    };
                }
                DecodeState::Length { opcode, ty } => {
                    let len = match ty {
                        VarLen::Byte => {
                            if src.is_empty() {
                                return Ok(None);
                            }
                            src.get_u8() as usize
                        }
                        VarLen::Short => {
                            if src.len() < 2 {
                                return Ok(None);
                            }
                            src.get_u16() as usize
                        }
                    };

                    if len > self.max_payload_len {
                        return Err(Self::invalid_data(format!(
                            "payload too large for opcode {opcode}: {len} (max {})",
                            self.max_payload_len
                        )));
                    }

                    self.state = DecodeState::Payload { opcode, len };
                }
                DecodeState::Payload { opcode, len } => {
                    if src.len() < len {
                        return Ok(None);
                    }

                    let payload = src.split_to(len).freeze();
                    self.state = DecodeState::Opcode;
                    return Ok(Some(InboundFrame { opcode, payload }));
                }
            }
        }
    }
}
