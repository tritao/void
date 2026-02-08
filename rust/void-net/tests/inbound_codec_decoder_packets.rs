use std::path::PathBuf;

use bytes::BytesMut;
use tokio_util::codec::Decoder;
use void_net::codec::{CipherIn, ClientInboundCodec, InboundFrame};
use void_proto::{
    decode::{decoder_length, BYTE, SHORT},
    isaac::IsaacCipher,
};

fn decoder_csv_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../network/src/test/resources/decoder-packets.csv")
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

fn frame_bytes(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + 2 + payload.len());
    out.push(opcode);
    let len = decoder_length(opcode).expect("opcode in decoder map");
    if len == BYTE {
        out.push(payload.len() as u8);
    } else if len == SHORT {
        out.extend_from_slice(&(payload.len() as u16).to_be_bytes());
    } else {
        assert_eq!(len as usize, payload.len(), "fixed length mismatch");
    }
    out.extend_from_slice(payload);
    out
}

fn decode_all(codec: &mut ClientInboundCodec, bytes: &[u8], chunk: usize) -> Vec<InboundFrame> {
    let mut out = Vec::new();
    let mut buf = BytesMut::new();

    for part in bytes.chunks(chunk) {
        buf.extend_from_slice(part);
        while let Some(frame) = codec.decode(&mut buf).expect("decode") {
            out.push(frame);
        }
    }

    // No more bytes forthcoming; codec should not produce extra frames.
    while let Some(frame) = codec.decode(&mut buf).expect("decode") {
        out.push(frame);
    }

    assert!(buf.is_empty(), "leftover bytes after decode");
    out
}

#[test]
fn inbound_codec_frames_decoder_packets_csv() {
    let packets = parse_decoder_csv();
    let mut bytes = Vec::new();
    for (opcode, payload) in &packets {
        bytes.extend_from_slice(&frame_bytes(*opcode, payload));
    }

    for chunk in [1usize, 2, 3, 5, 8, 13, 64] {
        let mut codec = ClientInboundCodec::new(CipherIn::Plain);
        let frames = decode_all(&mut codec, &bytes, chunk);
        let expected = packets
            .iter()
            .map(|(opcode, payload)| InboundFrame {
                opcode: *opcode,
                payload: payload.clone().into(),
            })
            .collect::<Vec<_>>();

        assert_eq!(frames, expected, "chunk size {chunk}");
    }
}

#[test]
fn inbound_codec_decrypts_isaac_opcode() {
    let seed = [0u32, 0, 0, 0];
    let mut cipher_enc = IsaacCipher::new(seed);
    let cipher_byte = (cipher_enc.next_int() & 0xff) as u8;

    let opcode = 10u8;
    let payload = b"friends_name\0";
    let len = decoder_length(opcode).expect("decoder length");
    assert_eq!(len, BYTE);

    let raw_opcode = opcode.wrapping_add(cipher_byte);
    let mut bytes = Vec::new();
    bytes.push(raw_opcode);
    bytes.push(payload.len() as u8);
    bytes.extend_from_slice(payload);

    let mut codec = ClientInboundCodec::new(CipherIn::Isaac(Box::new(IsaacCipher::new(seed))));
    let frames = decode_all(&mut codec, &bytes, 2);

    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].opcode, opcode);
    assert_eq!(&frames[0].payload[..], payload);
}
