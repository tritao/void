use anyhow::{anyhow, Context};
use num_bigint::BigInt;
use num_traits::Num;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use void_core::settings::Settings;
use void_proto::{isaac::IsaacCipher, reader::Reader};

use crate::wire::{read_exact, read_i16_be, read_u8};

pub const REQUEST_LOGIN: u8 = 16;
pub const REQUEST_RECONNECT: u8 = 18;
pub const REQUEST_SESSION: u8 = 10;

pub const RESPONSE_DATA_CHANGE: u8 = 0;
pub const RESPONSE_GAME_UPDATE: u8 = 6;
pub const RESPONSE_BAD_SESSION_ID: u8 = 10;
pub const RESPONSE_LOGIN_SERVER_REJECTED_SESSION: u8 = 11;
pub const RESPONSE_LOGIN_SERVER_OFFLINE: u8 = 8;
pub const RESPONSE_COULD_NOT_COMPLETE_LOGIN: u8 = 13;
pub const RESPONSE_SUCCESS: u8 = 2;
pub const RESPONSE_INVALID_CREDENTIALS: u8 = 3;
pub const RESPONSE_ACCOUNT_DISABLED: u8 = 4;
pub const RESPONSE_ACCOUNT_ONLINE: u8 = 5;
pub const RESPONSE_WORLD_FULL: u8 = 7;

pub async fn finish(write: &mut (impl AsyncWrite + Unpin), response: u8) -> anyhow::Result<()> {
    write.write_all(&[response]).await?;
    write.flush().await?;
    write.shutdown().await?;
    Ok(())
}

#[derive(Debug, Clone)]
pub struct LoginRequest {
    pub request_id: u8,
    pub revision: i32,
    pub isaac_seed: [u32; 4],
    pub username: String,
    pub password: String,
    pub display_mode: u8,
}

#[derive(Debug)]
pub struct LoginSession {
    pub username: String,
    pub cipher_in: IsaacCipher,
    pub cipher_out: IsaacCipher,
}

pub fn default_huffman_csv_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../network/src/test/resources/huffman.csv")
}

fn parse_hex_bigint(s: &str) -> anyhow::Result<BigInt> {
    BigInt::from_str_radix(s.trim(), 16).map_err(|e| anyhow!("parse hex bigint: {e}"))
}

fn rsa_crypt_signed(data: &[u8], modulus: &BigInt, exponent: &BigInt) -> Vec<u8> {
    // Mirrors Kotlin: BigInteger(data).modPow(exponent, modulus).toByteArray()
    let base = BigInt::from_signed_bytes_be(data);
    base.modpow(exponent, modulus).to_signed_bytes_be()
}

fn xtea_decipher(buffer: &mut [u8], key: [u32; 4]) {
    const DELTA: u32 = 0x9e37_79b9;
    const ROUNDS: u32 = 32;

    let num_blocks = buffer.len() / 8;
    for i in 0..num_blocks {
        let off = i * 8;
        let mut v0 = u32::from_be_bytes([
            buffer[off],
            buffer[off + 1],
            buffer[off + 2],
            buffer[off + 3],
        ]);
        let mut v1 = u32::from_be_bytes([
            buffer[off + 4],
            buffer[off + 5],
            buffer[off + 6],
            buffer[off + 7],
        ]);

        let mut sum = DELTA.wrapping_mul(ROUNDS);
        for _ in 0..ROUNDS {
            let mx1 = ((v0 << 4) ^ (v0 >> 5)).wrapping_add(v0);
            v1 = v1.wrapping_sub(mx1 ^ (sum.wrapping_add(key[((sum >> 11) & 3) as usize])));
            sum = sum.wrapping_sub(DELTA);
            let mx0 = ((v1 << 4) ^ (v1 >> 5)).wrapping_add(v1);
            v0 = v0.wrapping_sub(mx0 ^ (sum.wrapping_add(key[(sum & 3) as usize])));
        }

        buffer[off..off + 4].copy_from_slice(&v0.to_be_bytes());
        buffer[off + 4..off + 8].copy_from_slice(&v1.to_be_bytes());
    }
}

pub async fn read_login_request(
    read: &mut (impl AsyncRead + Unpin),
    write: &mut (impl AsyncWrite + Unpin),
    settings: &Settings,
) -> anyhow::Result<LoginRequest> {
    write.write_all(&[RESPONSE_DATA_CHANGE]).await?;
    write.flush().await?;

    let request_id = read_u8(read).await?;
    if request_id != REQUEST_LOGIN && request_id != REQUEST_RECONNECT {
        write
            .write_all(&[RESPONSE_LOGIN_SERVER_REJECTED_SESSION])
            .await?;
        write.flush().await?;
        return Err(anyhow!("invalid request id {request_id}"));
    }

    let size = read_i16_be(read).await? as i32;
    if size <= 0 || size > 8192 {
        write
            .write_all(&[RESPONSE_COULD_NOT_COMPLETE_LOGIN])
            .await?;
        write.flush().await?;
        return Err(anyhow!("invalid login packet size {size}"));
    }

    let mut packet = vec![0u8; size as usize];
    read_exact(read, &mut packet).await?;

    let mut r = Reader::new(&packet);
    let revision = r
        .read_i32_be()
        .map_err(anyhow::Error::msg)
        .context("read revision")?;
    let expected_revision = settings
        .get_or_none("server.revision")
        .and_then(|s: &str| s.parse::<i32>().ok())
        .unwrap_or(revision);
    if revision != expected_revision {
        write.write_all(&[RESPONSE_GAME_UPDATE]).await?;
        write.flush().await?;
        return Err(anyhow!(
            "invalid client revision {revision} (expected {expected_revision})"
        ));
    }

    let rsa_block_size = r
        .read_u16_be()
        .map_err(anyhow::Error::msg)
        .context("read rsa block size")? as usize;
    if rsa_block_size == 0 || rsa_block_size > r.remaining() {
        write
            .write_all(&[RESPONSE_COULD_NOT_COMPLETE_LOGIN])
            .await?;
        write.flush().await?;
        return Err(anyhow!("invalid rsa block size {rsa_block_size}"));
    }
    let rsa_block = r
        .read_bytes(rsa_block_size)
        .map_err(anyhow::Error::msg)
        .context("read rsa block")?;

    let modulus = settings
        .get_or_none("security.game.modulus")
        .context("missing security.game.modulus")?;
    let private = settings
        .get_or_none("security.game.private")
        .context("missing security.game.private")?;
    let modulus = parse_hex_bigint(modulus).context("parse modulus")?;
    let private = parse_hex_bigint(private).context("parse private")?;

    let rsa_plain = rsa_crypt_signed(&rsa_block, &modulus, &private);
    let mut rsa = Reader::new(&rsa_plain);

    let session_id = rsa
        .read_u8()
        .map_err(anyhow::Error::msg)
        .context("read session id")?;
    if session_id != REQUEST_SESSION {
        write.write_all(&[RESPONSE_BAD_SESSION_ID]).await?;
        write.flush().await?;
        return Err(anyhow!("bad session id {session_id}"));
    }

    let mut isaac_seed = [0u32; 4];
    for slot in &mut isaac_seed {
        *slot = rsa
            .read_i32_be()
            .map_err(anyhow::Error::msg)
            .context("read isaac key")? as u32;
    }

    let password_marker = ((rsa
        .read_u32_be()
        .map_err(anyhow::Error::msg)
        .context("read password marker hi")? as u64)
        << 32)
        | (rsa
            .read_u32_be()
            .map_err(anyhow::Error::msg)
            .context("read password marker lo")? as u64);
    if password_marker != 0 {
        write.write_all(&[RESPONSE_BAD_SESSION_ID]).await?;
        write.flush().await?;
        return Err(anyhow!("incorrect password marker {password_marker}"));
    }
    let password = rsa
        .read_string0()
        .map_err(anyhow::Error::msg)
        .context("read password")?;

    // Remaining bytes of the login packet are XTEA enciphered using the ISAAC seed.
    let mut xtea = r.read_remaining();
    xtea_decipher(&mut xtea, isaac_seed);
    let mut xr = Reader::new(&xtea);
    let username = xr
        .read_string0()
        .map_err(anyhow::Error::msg)
        .context("read username")?;
    let _social_login = xr
        .read_u8()
        .map_err(anyhow::Error::msg)
        .context("read social login")?;
    let display_mode = xr
        .read_u8()
        .map_err(anyhow::Error::msg)
        .context("read display mode")?;

    Ok(LoginRequest {
        request_id,
        revision,
        isaac_seed,
        username,
        password,
        display_mode,
    })
}

pub fn create_login_session(req: &LoginRequest) -> LoginSession {
    let cipher_in = IsaacCipher::new(req.isaac_seed);
    let out_seed = req.isaac_seed.map(|v| v.wrapping_add(50));
    let cipher_out = IsaacCipher::new(out_seed);
    LoginSession {
        username: req.username.clone(),
        cipher_in,
        cipher_out,
    }
}

pub async fn write_login_success(
    write: &mut (impl AsyncWrite + Unpin),
    username: &str,
    index: u16,
    rights: u8,
    member: bool,
    members_world: bool,
) -> anyhow::Result<()> {
    // Mirrors Kotlin `Client.login(...)` which uses opcode -1 (no packet header).
    let mut out = Vec::new();
    out.push(RESPONSE_SUCCESS);
    let len = 13 + username.len() + 1; // Client.string(username)
    out.push(len as u8);
    out.push(rights);
    out.extend_from_slice(&[0, 0, 0, 0, 0]); // unknown / chat related
    out.extend_from_slice(&index.to_be_bytes());
    out.push(if member { 1 } else { 0 });
    out.extend_from_slice(&[0, 0, 0]); // medium(0)
    out.push(if members_world { 1 } else { 0 });
    out.extend_from_slice(username.as_bytes());
    out.push(0);

    write.write_all(&out).await?;
    write.flush().await?;
    Ok(())
}
