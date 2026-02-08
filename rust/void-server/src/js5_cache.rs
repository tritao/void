use std::io;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};

use bzip2::read::BzDecoder;
use crc32fast::hash as crc32;
use flate2::read::GzDecoder;
use num_bigint::BigInt;
use num_traits::Num;
use whirlpool::{Digest, Whirlpool};

pub struct Js5Cache {
    main: std::fs::File,
    idx255: std::fs::File,
    idx: Vec<Option<std::fs::File>>,
    index_count: usize,
    main_len: u64,
    idx255_len: u64,
    idx_len: Vec<u64>,
}

impl Js5Cache {
    const INDEX_SIZE: u64 = 6;
    const SECTOR_SIZE: u64 = 520;

    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        let main_path = path.join("main_file_cache.dat2");
        let idx255_path = path.join("main_file_cache.idx255");

        let main = std::fs::File::open(&main_path)?;
        let idx255 = std::fs::File::open(&idx255_path)?;

        let main_len = main.metadata()?.len();
        let idx255_len = idx255.metadata()?.len();
        let index_count = (idx255_len / Self::INDEX_SIZE) as usize;

        let mut idx = Vec::with_capacity(index_count);
        let mut idx_len = Vec::with_capacity(index_count);
        for index_id in 0..index_count {
            let p = path.join(format!("main_file_cache.idx{index_id}"));
            match std::fs::File::open(&p) {
                Ok(f) => {
                    let len = f.metadata()?.len();
                    idx.push(Some(f));
                    idx_len.push(len);
                }
                Err(_) => {
                    idx.push(None);
                    idx_len.push(0);
                }
            }
        }

        Ok(Self {
            main,
            idx255,
            idx,
            index_count,
            main_len,
            idx255_len,
            idx_len,
        })
    }

    pub fn index_count(&self) -> usize {
        self.index_count
    }

    fn idx_file(&self, index: u16) -> Option<(&std::fs::File, u64)> {
        if index == 255 {
            return Some((&self.idx255, self.idx255_len));
        }
        let index_usize = index as usize;
        let file = self.idx.get(index_usize)?.as_ref()?;
        Some((file, *self.idx_len.get(index_usize).unwrap_or(&0)))
    }

    fn read_at_all(file: &std::fs::File, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        let mut read = 0usize;
        while read < buf.len() {
            let n = file.read_at(&mut buf[read..], offset + read as u64)?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "short read"));
            }
            read += n;
        }
        Ok(())
    }

    fn u16_be(b: &[u8]) -> u16 {
        u16::from_be_bytes([b[0], b[1]])
    }

    fn u24_be(b: &[u8]) -> u32 {
        ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32)
    }

    fn u32_be(b: &[u8]) -> u32 {
        u32::from_be_bytes([b[0], b[1], b[2], b[3]])
    }

    pub fn sector(&self, index: u16, archive: u32) -> io::Result<Option<Vec<u8>>> {
        let (idx_file, idx_len) = match self.idx_file(index) {
            Some(v) => v,
            None => return Ok(None),
        };

        let entry_off = (archive as u64)
            .checked_mul(Self::INDEX_SIZE)
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "archive offset overflow")
            })?;
        if entry_off + Self::INDEX_SIZE > idx_len {
            return Ok(None);
        }

        let mut entry = [0u8; 6];
        Self::read_at_all(idx_file, entry_off, &mut entry)?;
        let sector_size = Self::u24_be(&entry[0..3]) as usize;
        let mut sector_pos = Self::u24_be(&entry[3..6]) as u64;
        if sector_size == 0 || sector_pos == 0 {
            return Ok(None);
        }

        let max_sector = self.main_len / Self::SECTOR_SIZE;
        if sector_pos > max_sector {
            return Ok(None);
        }

        let big = archive > 65_535;
        let header_size = if big { 10usize } else { 8usize };
        let data_size = if big { 510usize } else { 512usize };

        let mut out = vec![0u8; sector_size];
        let mut read = 0usize;
        let mut chunk = 0u16;

        while read < sector_size {
            if sector_pos == 0 {
                return Ok(None);
            }
            if sector_pos > max_sector {
                return Ok(None);
            }

            let mut required = sector_size - read;
            if required > data_size {
                required = data_size;
            }

            let mut buf = vec![0u8; header_size + required];
            let off = sector_pos * Self::SECTOR_SIZE;
            Self::read_at_all(&self.main, off, &mut buf)?;

            let (id, chunk_id, next, sector_index) = if big {
                let id = Self::u32_be(&buf[0..4]);
                let chunk_id = Self::u16_be(&buf[4..6]);
                let next = Self::u24_be(&buf[6..9]) as u64;
                let sector_index = buf[9];
                (id, chunk_id, next, sector_index)
            } else {
                let id = Self::u16_be(&buf[0..2]) as u32;
                let chunk_id = Self::u16_be(&buf[2..4]);
                let next = Self::u24_be(&buf[4..7]) as u64;
                let sector_index = buf[7];
                (id, chunk_id, next, sector_index)
            };

            if sector_index != (index as u8) || id != archive || chunk_id != chunk {
                return Ok(None);
            }

            if next > max_sector {
                return Ok(None);
            }

            out[read..read + required].copy_from_slice(&buf[header_size..header_size + required]);
            read += required;
            sector_pos = next;
            chunk = chunk.wrapping_add(1);
        }

        Ok(Some(out))
    }
}

fn parse_hex_bigint(s: &str) -> io::Result<BigInt> {
    BigInt::from_str_radix(s.trim(), 16)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("parse hex bigint: {e}")))
}

fn rsa_crypt_signed(data: &[u8], modulus: &BigInt, exponent: &BigInt) -> Vec<u8> {
    let base = BigInt::from_signed_bytes_be(data);
    base.modpow(exponent, modulus).to_signed_bytes_be()
}

fn decompress_cache_payload(data: &[u8]) -> io::Result<Option<Vec<u8>>> {
    if data.len() < 5 {
        return Ok(None);
    }
    let ty = data[0];
    let compressed_size =
        (u32::from_be_bytes([data[1], data[2], data[3], data[4]]) & 0x00ff_ffff) as usize;
    let mut pos = 5usize;
    let mut decompressed_size = 0usize;
    if ty != 0 {
        if data.len() < 9 {
            return Ok(None);
        }
        decompressed_size =
            (u32::from_be_bytes([data[5], data[6], data[7], data[8]]) & 0x00ff_ffff) as usize;
        pos = 9;
    }
    if data.len() < pos + compressed_size {
        return Ok(None);
    }

    match ty {
        0 => Ok(Some(data[pos..pos + compressed_size].to_vec())),
        1 => {
            let mut src = data[pos..pos + compressed_size].to_vec();
            if !src.starts_with(b"BZh") {
                let mut prefixed = b"BZh1".to_vec();
                prefixed.extend_from_slice(&src);
                src = prefixed;
            }
            let mut dec = BzDecoder::new(&src[..]);
            let mut out = Vec::with_capacity(decompressed_size.max(1));
            std::io::Read::read_to_end(&mut dec, &mut out)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("bzip2: {e}")))?;
            Ok(Some(out))
        }
        2 => {
            let src = &data[pos..pos + compressed_size];
            let mut dec = GzDecoder::new(src);
            let mut out = Vec::with_capacity(decompressed_size.max(1));
            std::io::Read::read_to_end(&mut dec, &mut out)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("gzip: {e}")))?;
            Ok(Some(out))
        }
        3 => Ok(None), // LZMA not supported yet
        _ => Ok(None),
    }
}

pub struct VersionTable {
    pub data: Vec<u8>,
}

pub fn build_version_table(
    cache: &Js5Cache,
    modulus_hex: &str,
    private_hex: &str,
) -> io::Result<VersionTable> {
    let modulus = parse_hex_bigint(modulus_hex)?;
    let private = parse_hex_bigint(private_hex)?;

    let index_count = cache.index_count();
    let table_index_offset = 64usize + 8;
    let pos_for = |index: usize| 6usize + index * table_index_offset;

    let mut version_table = vec![0u8; pos_for(index_count) + 256];
    version_table[5] = index_count as u8;

    for index_id in 0..index_count {
        let pos = pos_for(index_id);
        let sector = match cache.sector(255, index_id as u32)? {
            Some(v) => v,
            None => {
                for b in &mut version_table[pos..pos + table_index_offset] {
                    *b = 0;
                }
                continue;
            }
        };

        let crc = crc32(&sector);
        version_table[pos..pos + 4].copy_from_slice(&crc.to_be_bytes());

        let mut hasher = Whirlpool::new();
        hasher.update(&sector);
        let digest = hasher.finalize();
        version_table[pos + 8..pos + 8 + 64].copy_from_slice(digest.as_slice());

        let revision = if let Some(decompressed) = decompress_cache_payload(&sector)? {
            if decompressed.len() >= 5 {
                let version = decompressed[0];
                if version >= 6 {
                    i32::from_be_bytes([
                        decompressed[1],
                        decompressed[2],
                        decompressed[3],
                        decompressed[4],
                    ])
                } else {
                    0
                }
            } else {
                0
            }
        } else {
            0
        };
        version_table[pos + 4..pos + 8].copy_from_slice(&(revision as u32).to_be_bytes());
    }

    let end_pos = pos_for(index_count);
    let mut table_whirlpool = Whirlpool::new();
    table_whirlpool.update(&version_table[5..end_pos]);
    let digest = table_whirlpool.finalize();

    let mut output = [0u8; 65];
    output[0] = 1;
    output[1..].copy_from_slice(digest.as_slice());
    let rsa = rsa_crypt_signed(&output, &modulus, &private);

    version_table[end_pos..end_pos + rsa.len()].copy_from_slice(&rsa);
    let end = end_pos + rsa.len();

    version_table[0] = 0;
    let value = (end - 5) as u32;
    version_table[1..5].copy_from_slice(&value.to_be_bytes());
    version_table.truncate(end);

    Ok(VersionTable {
        data: version_table,
    })
}

pub fn resolve_cache_path(repo_root: &Path, value: &str) -> PathBuf {
    let p = PathBuf::from(value);
    if p.is_absolute() {
        return p;
    }
    repo_root.join(p)
}
