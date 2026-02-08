use bytes::BytesMut;
use tokio_util::codec::Encoder;
use void_net::outbound::{CipherOut, OutboundPacket, ServerOutboundCodec};
use void_proto::{
    client::{Client, PacketType},
    isaac::IsaacCipher,
};

fn encode_with_codec(codec: &mut ServerOutboundCodec, packets: Vec<OutboundPacket>) -> Vec<u8> {
    let mut dst = BytesMut::new();
    for p in packets {
        codec.encode(p, &mut dst).expect("encode");
    }
    dst.to_vec()
}

#[test]
fn outbound_codec_matches_void_proto_client_plain() {
    let payload = b"hello\0".to_vec();
    let opcode = 10;

    let mut client = Client::new(None);
    client.send_payload(opcode, PacketType::Byte, &payload);
    let expected = client.into_bytes();

    let mut codec = ServerOutboundCodec::new(CipherOut::Plain);
    let actual = encode_with_codec(
        &mut codec,
        vec![OutboundPacket::new(opcode, PacketType::Byte, payload)],
    );

    assert_eq!(actual, expected);
}

#[test]
fn outbound_codec_matches_void_proto_client_isaac_stateful() {
    let seed = [0u32, 0, 0, 0];
    let payload1 = vec![1, 2, 3, 4];
    let payload2 = vec![5, 6, 7];

    let mut client = Client::new(Some(IsaacCipher::new(seed)));
    client.send_payload(5, PacketType::Fixed, &payload1);
    client.send_payload(200, PacketType::Short, &payload2);
    let expected = client.into_bytes();

    let mut codec = ServerOutboundCodec::new(CipherOut::Isaac(Box::new(IsaacCipher::new(seed))));
    let actual = encode_with_codec(
        &mut codec,
        vec![
            OutboundPacket::new(5, PacketType::Fixed, payload1),
            OutboundPacket::new(200, PacketType::Short, payload2),
        ],
    );

    assert_eq!(actual, expected);
}
