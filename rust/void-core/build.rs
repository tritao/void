use std::{
    env,
    path::{Path, PathBuf},
};

fn find_repo_root(manifest_dir: &Path) -> anyhow::Result<PathBuf> {
    let rust_dir = manifest_dir
        .parent()
        .ok_or_else(|| anyhow::anyhow!("CARGO_MANIFEST_DIR has no parent"))?;
    let repo_root = rust_dir
        .parent()
        .ok_or_else(|| anyhow::anyhow!("workspace dir has no parent"))?;
    Ok(repo_root.to_path_buf())
}

fn main() -> anyhow::Result<()> {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR")?);
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);

    let repo_root = find_repo_root(&manifest_dir)?;
    let default_path = repo_root.join("game/src/main/resources/game.properties");

    println!("cargo:rerun-if-changed={}", default_path.display());

    let default_contents = std::fs::read_to_string(&default_path).map_err(|err| {
        anyhow::anyhow!(
            "failed to read default game.properties at {}: {err}",
            default_path.display()
        )
    })?;

    std::fs::write(out_dir.join("default_game.properties"), default_contents)?;
    Ok(())
}
