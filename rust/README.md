# Rust Port (Experimental)

This directory contains an early Rust port of parts of Void. The first piece
ported is the `game.properties` loader (mirroring `engine/.../Settings.kt`) and a
small CLI for inspecting settings.

It also contains an early network/protocol port (`void-proto`) that byte-matches
the Kotlin golden vectors in `network/src/test/resources/` for:
- server -> client encoder packets
- zone update encoders (payloads)
- client -> server decoders (including Huffman chat decompression)

For wiring bytes-on-the-wire to `void-proto`, there is also `void-net`, which
provides a tokio codec for framing inbound client packets (opcode + fixed/BYTE/SHORT length)
and a small dispatch helper to decode into `Instruction`.

There is also an experimental `void-server` binary for decoding client packets
from a TCP stream (either directly, or after the login handshake).

## Build & Test

```bash
cd rust
cargo test
```

## CLI

Show a few common settings (defaults to `./game.properties` if present, else an
embedded copy of `game/src/main/resources/game.properties`):

```bash
cd rust
cargo run -p void-cli -- config show
```

Use a specific properties file:

```bash
cargo run -p void-cli -- --properties ../game/src/main/resources/game.properties config dump
```

## Server Harness

Sniff/decode post-login packets from a raw stream:

```bash
cd rust
cargo run -p void-server -- sniff --bind 127.0.0.1:43594
```

Perform the login handshake then start decoding packets:

```bash
cargo run -p void-server -- login --bind 127.0.0.1:43594
```
