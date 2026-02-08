use bytes::Bytes;
use void_proto::{decode::decode_packet, huffman::Huffman, instruction::Instruction};

use crate::codec::InboundFrame;

#[derive(Debug)]
pub enum DispatchError<E> {
    Decode(String),
    Handler(E),
}

pub trait InstructionHandler {
    type Error;

    fn on_instruction(&mut self, instruction: Instruction) -> Result<(), Self::Error>;

    fn on_unknown(&mut self, _opcode: u8, _payload: Bytes) -> Result<(), Self::Error> {
        Ok(())
    }
}

pub fn dispatch_inbound_frame<H: InstructionHandler>(
    handler: &mut H,
    huffman: &Huffman,
    frame: InboundFrame,
) -> Result<(), DispatchError<H::Error>> {
    match decode_packet(frame.opcode, &frame.payload, huffman).map_err(DispatchError::Decode)? {
        Some(instruction) => handler
            .on_instruction(instruction)
            .map_err(DispatchError::Handler),
        None => handler
            .on_unknown(frame.opcode, frame.payload)
            .map_err(DispatchError::Handler),
    }
}
