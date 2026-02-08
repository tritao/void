use std::path::Path;

use anyhow::Context;
use void_proto::huffman::Huffman;

pub fn load_huffman_csv(path: &Path) -> anyhow::Result<Huffman> {
    let bytes = std::fs::read_to_string(path)
        .with_context(|| format!("read huffman csv {}", path.display()))?
        .split(", ")
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<i16>().context("parse byte"))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|v| (v as i8) as u8)
        .collect::<Vec<_>>();

    let mut h = Huffman::default();
    h.load(&bytes);
    Ok(h)
}
