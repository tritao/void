use std::io;
use std::sync::Arc;

use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use void_core::settings::Settings;

use crate::js5_cache::{build_version_table, resolve_cache_path, Js5Cache, VersionTable};
use crate::login::{
    RESPONSE_BAD_SESSION_ID, RESPONSE_DATA_CHANGE, RESPONSE_GAME_UPDATE,
    RESPONSE_LOGIN_SERVER_OFFLINE, RESPONSE_LOGIN_SERVER_REJECTED_SESSION,
};
use crate::wire::{read_i32_be, read_u24_be, read_u8};

pub const CONNECT_LOGIN: u8 = 14;
pub const CONNECT_JS5: u8 = 15;

const ACKNOWLEDGE: u8 = 6;
const ACKNOWLEDGE_ID: u32 = 3;

const PREFETCH_REQUEST: u32 = 0;
const PRIORITY_REQUEST: u8 = 1;
const STATUS_LOGGED_IN: u8 = 2;
const STATUS_LOGGED_OUT: u8 = 3;
const ENCRYPTION_KEY_UPDATE: u8 = 4;

const SEPARATOR: u8 = 255;
const SPLIT: usize = 512;
const HEADER: usize = 4;
const LARGEST_BLOCK: usize = SPLIT - HEADER;
const OFFSET: usize = 1;

#[derive(Clone)]
pub struct Js5Context {
    revision: i32,
    prefetch_keys: Vec<i32>,
    cache: Arc<Js5Cache>,
    version_table: Arc<VersionTable>,
}

impl Js5Context {
    pub fn load(settings: &Settings, repo_root: &std::path::Path) -> anyhow::Result<Option<Self>> {
        let storage_type = settings.get_string("storage.cache.server", "internal");
        if storage_type == "external" {
            return Ok(None);
        }

        let revision = settings.get_i64("server.revision", 0) as i32;
        let cache_path = settings.get_string("storage.cache.path", "./data/cache/");
        let cache_path = resolve_cache_path(repo_root, &cache_path);
        let cache = match Js5Cache::open(&cache_path) {
            Ok(c) => Arc::new(c),
            Err(e) => {
                eprintln!("js5: cache open failed at {}: {e}", cache_path.display());
                return Ok(None);
            }
        };

        let prefetch_keys = settings
            .get_or_none("prefetch.keys")
            .map(parse_prefetch_keys)
            .unwrap_or_default();

        let modulus = settings
            .get_or_none("security.file.modulus")
            .ok_or_else(|| anyhow::anyhow!("missing security.file.modulus"))?;
        let private = settings
            .get_or_none("security.file.private")
            .ok_or_else(|| anyhow::anyhow!("missing security.file.private"))?;
        let version_table = build_version_table(&cache, modulus, private)
            .map_err(|e| anyhow::anyhow!("build version table: {e}"))?;

        Ok(Some(Self {
            revision,
            prefetch_keys,
            cache,
            version_table: Arc::new(version_table),
        }))
    }

    pub async fn connect(
        &self,
        mut read: impl AsyncRead + Unpin,
        mut write: impl AsyncWrite + Unpin,
    ) -> anyhow::Result<()> {
        if !self.synchronise(&mut read, &mut write).await? {
            return Ok(());
        }
        if !self.acknowledge(&mut read, &mut write).await? {
            return Ok(());
        }
        self.read_requests(&mut read, &mut write).await?;
        Ok(())
    }

    async fn synchronise(
        &self,
        read: &mut (impl AsyncRead + Unpin),
        write: &mut (impl AsyncWrite + Unpin),
    ) -> anyhow::Result<bool> {
        let revision = read_i32_be(read).await?;
        if revision != self.revision {
            write.write_all(&[RESPONSE_GAME_UPDATE]).await?;
            write.flush().await?;
            write.shutdown().await?;
            return Ok(false);
        }

        write.write_all(&[RESPONSE_DATA_CHANGE]).await?;
        for key in &self.prefetch_keys {
            write.write_all(&(*key as u32).to_be_bytes()).await?;
        }
        write.flush().await?;
        Ok(true)
    }

    async fn acknowledge(
        &self,
        read: &mut (impl AsyncRead + Unpin),
        write: &mut (impl AsyncWrite + Unpin),
    ) -> anyhow::Result<bool> {
        let opcode = read_u8(read).await?;
        if opcode != ACKNOWLEDGE {
            write
                .write_all(&[RESPONSE_LOGIN_SERVER_REJECTED_SESSION])
                .await?;
            write.flush().await?;
            write.shutdown().await?;
            return Ok(false);
        }
        let id = read_u24_be(read).await?;
        if id != ACKNOWLEDGE_ID {
            write.write_all(&[RESPONSE_BAD_SESSION_ID]).await?;
            write.flush().await?;
            write.shutdown().await?;
            return Ok(false);
        }
        Ok(true)
    }

    async fn verify_session(
        &self,
        read: &mut (impl AsyncRead + Unpin),
        write: &mut (impl AsyncWrite + Unpin),
        expected: u32,
    ) -> anyhow::Result<bool> {
        let id = read_u24_be(read).await?;
        if id != expected {
            write.write_all(&[RESPONSE_BAD_SESSION_ID]).await?;
            write.flush().await?;
            write.shutdown().await?;
            return Ok(false);
        }
        Ok(true)
    }

    async fn read_requests(
        &self,
        read: &mut (impl AsyncRead + Unpin),
        write: &mut (impl AsyncWrite + Unpin),
    ) -> anyhow::Result<()> {
        loop {
            let opcode = match read_u8(read).await {
                Ok(v) => v,
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
                Err(e) => return Err(anyhow::anyhow!(e)),
            };

            match opcode {
                STATUS_LOGGED_OUT | STATUS_LOGGED_IN => {
                    if !self.verify_session(read, write, PREFETCH_REQUEST).await? {
                        return Ok(());
                    }
                }
                PRIORITY_REQUEST | 0 => {
                    let value = read_u24_be(read).await?;
                    let prefetch = opcode == 0;
                    self.serve_request(write, value, prefetch).await?;
                }
                ENCRYPTION_KEY_UPDATE => {
                    let _ = read_u8(read).await?;
                }
                _ => {
                    // Unknown request.
                    write.shutdown().await?;
                    return Ok(());
                }
            }
        }
    }

    async fn serve_request(
        &self,
        write: &mut (impl AsyncWrite + Unpin),
        request: u32,
        prefetch: bool,
    ) -> anyhow::Result<()> {
        let index = (request >> 16) as u16;
        let archive = request & 0xffff;

        let data = if index == 255 && archive == 255 {
            Some(self.version_table.data.clone())
        } else {
            self.cache
                .sector(index, archive)
                .map_err(|e| anyhow::anyhow!("read sector {index} {archive}: {e}"))?
        };

        let Some(data) = data else {
            return Ok(());
        };
        if data.len() < 5 {
            return Ok(());
        }

        let compression = data[0];
        write.write_all(&[index as u8]).await?;
        write.write_all(&read_u16_be_bytes(archive as u16)).await?;
        let flag = if prefetch {
            compression | 0x80
        } else {
            compression
        };
        write.write_all(&[flag]).await?;

        encode_payload(write, &data, compression).await?;
        write.flush().await?;
        Ok(())
    }
}

fn read_u16_be_bytes(v: u16) -> [u8; 2] {
    v.to_be_bytes()
}

async fn encode_payload(
    write: &mut (impl AsyncWrite + Unpin),
    data: &[u8],
    compression: u8,
) -> anyhow::Result<()> {
    if data.len() < 5 {
        return Ok(());
    }
    let size = u32::from_be_bytes([data[1], data[2], data[3], data[4]]) as usize
        + if compression != 0 { 8 } else { 4 };

    let mut written = 0usize;
    let mut len = size.min(LARGEST_BLOCK);
    if OFFSET + len > data.len() {
        return Ok(());
    }
    write.write_all(&data[OFFSET..OFFSET + len]).await?;
    written += len;

    while written < size {
        write.write_all(&[SEPARATOR]).await?;
        len = if size - written < SPLIT {
            size - written
        } else {
            SPLIT - 1
        };
        if OFFSET + written + len > data.len() {
            break;
        }
        write
            .write_all(&data[OFFSET + written..OFFSET + written + len])
            .await?;
        written += len;
    }
    Ok(())
}

fn parse_prefetch_keys(value: &str) -> Vec<i32> {
    value
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<i32>().ok())
        .collect()
}

pub async fn respond_offline(mut write: impl AsyncWrite + Unpin) -> anyhow::Result<()> {
    write.write_all(&[RESPONSE_LOGIN_SERVER_OFFLINE]).await?;
    write.flush().await?;
    write.shutdown().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::Js5Context;

    fn write_u24(buf: &mut Vec<u8>, value: u32) {
        buf.push(((value >> 16) & 0xff) as u8);
        buf.push(((value >> 8) & 0xff) as u8);
        buf.push((value & 0xff) as u8);
    }

    fn build_min_cache(tmp: &std::path::Path) {
        // Create a minimal cache with idx255 containing entry 0 that points to sector 1 in dat2.
        // The archive data is an index reference table container:
        // type=0, compressedSize=8, payload = [version=6][revision=0][flags=0][archiveCount=0].
        let mut payload = Vec::new();
        payload.push(6u8); // version
        payload.extend_from_slice(&0u32.to_be_bytes()); // revision
        payload.push(0u8); // flags
        payload.extend_from_slice(&0u16.to_be_bytes()); // archiveCount (smart for version 6 = u16)

        let mut container = Vec::new();
        container.push(0u8); // compression type NONE
        container.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        container.extend_from_slice(&payload);

        let size = container.len() as u32;
        let sector_pos = 1u32;

        // idx255: single 6-byte entry.
        let mut idx255 = Vec::new();
        write_u24(&mut idx255, size);
        write_u24(&mut idx255, sector_pos);
        std::fs::write(tmp.join("main_file_cache.idx255"), idx255).unwrap();

        // dat2: sector 0 unused, sector 1 stores archive 0 for index 255, chunk 0, next 0.
        let mut dat2 = vec![0u8; 520 * 2];
        let off = 520usize; // sector 1
        dat2[off..off + 2].copy_from_slice(&(0u16).to_be_bytes()); // archive id
        dat2[off + 2..off + 4].copy_from_slice(&(0u16).to_be_bytes()); // chunk
        dat2[off + 4..off + 7].copy_from_slice(&[0u8, 0u8, 0u8]); // next sector
        dat2[off + 7] = 255u8; // index id
        dat2[off + 8..off + 8 + container.len()].copy_from_slice(&container);
        std::fs::write(tmp.join("main_file_cache.dat2"), dat2).unwrap();
    }

    fn load_file_rsa_keys() -> (String, String) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let props = root.join("game/src/main/resources/game.properties");
        let settings = void_core::settings::Settings::load_from_file(&props).unwrap();
        let modulus = settings
            .get_or_none("security.file.modulus")
            .unwrap()
            .to_string();
        let private = settings
            .get_or_none("security.file.private")
            .unwrap()
            .to_string();
        (modulus, private)
    }

    #[tokio::test]
    async fn handshake_and_version_table_request() {
        let tmp = tempfile::tempdir().unwrap();
        build_min_cache(tmp.path());

        let (modulus, private) = load_file_rsa_keys();

        let mut props = BTreeMap::new();
        props.insert("server.revision".to_string(), "634".to_string());
        props.insert("storage.cache.server".to_string(), "internal".to_string());
        props.insert(
            "storage.cache.path".to_string(),
            tmp.path().to_string_lossy().to_string(),
        );
        props.insert("prefetch.keys".to_string(), "1,2,3".to_string());
        props.insert("security.file.modulus".to_string(), modulus);
        props.insert("security.file.private".to_string(), private);
        let settings = void_core::settings::Settings::from_map(props);

        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let ctx = Js5Context::load(&settings, &repo_root)
            .unwrap()
            .expect("js5 context");

        let (client, server) = tokio::io::duplex(1 << 20);
        let (mut client_r, mut client_w) = tokio::io::split(client);
        let (server_r, server_w) = tokio::io::split(server);

        let server_task =
            tokio::spawn(async move { ctx.connect(server_r, server_w).await.unwrap() });

        // synchronise: send revision
        client_w.write_all(&634i32.to_be_bytes()).await.unwrap();

        // read DATA_CHANGE then 3 ints
        let mut b = [0u8; 1];
        client_r.read_exact(&mut b).await.unwrap();
        assert_eq!(b[0], 0);
        let mut keys = [0u8; 12];
        client_r.read_exact(&mut keys).await.unwrap();
        assert_eq!(u32::from_be_bytes(keys[0..4].try_into().unwrap()), 1);
        assert_eq!(u32::from_be_bytes(keys[4..8].try_into().unwrap()), 2);
        assert_eq!(u32::from_be_bytes(keys[8..12].try_into().unwrap()), 3);

        // acknowledge
        client_w.write_all(&[6u8, 0, 0, 3]).await.unwrap();

        // status logged out + medium 0
        client_w.write_all(&[3u8, 0, 0, 0]).await.unwrap();

        // prefetch request for version table (255,255) => 0xFF00FF
        client_w.write_all(&[0u8, 0xff, 0x00, 0xff]).await.unwrap();

        // read response header: index, archive, compression flag
        let mut hdr = [0u8; 4];
        client_r.read_exact(&mut hdr).await.unwrap();
        assert_eq!(hdr[0], 255);
        assert_eq!(u16::from_be_bytes([hdr[1], hdr[2]]), 255);
        assert_eq!(hdr[3], 0x80); // type=0 + prefetch flag

        // read some payload bytes (starts with length int)
        let mut len_buf = [0u8; 4];
        client_r.read_exact(&mut len_buf).await.unwrap();
        let len = u32::from_be_bytes(len_buf);
        assert!(len > 0);

        client_w.shutdown().await.unwrap();
        drop(client_w);
        drop(client_r);
        let _ = server_task.await;
    }
}
