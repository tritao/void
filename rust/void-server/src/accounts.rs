use std::path::PathBuf;

use anyhow::Context;
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct FileAccountStore {
    dir: PathBuf,
}

impl FileAccountStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn account_path(&self, username: &str) -> PathBuf {
        self.dir.join(format!("{}.toml", username.to_lowercase()))
    }

    pub fn create_account_file(
        &self,
        username: &str,
        password_hash: &str,
        home: (i32, i32, i32),
        creation_ms: i64,
    ) -> anyhow::Result<PathBuf> {
        std::fs::create_dir_all(&self.dir)
            .with_context(|| format!("create {}", self.dir.display()))?;

        let path = self.account_path(username);
        if path.exists() {
            return Ok(path);
        }

        let (x, y, level) = home;
        let mut exp = [0i32; 25];
        exp[3] = 11_540; // Skill.Constitution ordinal = 3
        let mut levels = [1i32; 25];
        levels[3] = 100;
        let looks = [0, 14, 18, 26, 34, 38, 42];
        let colours = [0, 0, 0, 0, 0];

        let mut out = String::new();
        out.push_str(&format!("accountName = {username:?}\n"));
        out.push_str(&format!("passwordHash = {password_hash:?}\n"));
        out.push_str(&format!(
            "experience = [ {} ]\n",
            exp.iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        out.push_str("blocked_skills = [ ]\n");
        out.push_str(&format!(
            "levels = [ {} ]\n",
            levels
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        out.push_str("male = true\n");
        out.push_str(&format!(
            "looks = [ {} ]\n",
            looks
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        out.push_str(&format!(
            "colours = [ {} ]\n",
            colours
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ));
        out.push('\n');
        out.push_str("[tile]\n");
        out.push_str(&format!("x = {x}\n"));
        out.push_str(&format!("y = {y}\n"));
        if level > 0 {
            out.push_str(&format!("level = {level}\n"));
        }
        out.push('\n');
        out.push_str("[variables]\n");
        out.push_str(&format!("creation = {creation_ms}\n"));
        out.push_str("new_player = true\n");
        out.push_str(&format!("display_name = {username:?}\n"));
        out.push_str("name_history = [ ]\n");
        out.push('\n');
        out.push_str("[inventories]\n");
        out.push('\n');
        out.push_str("[social]\n");
        out.push_str("friends = { }\n");
        out.push_str("ignores = [ ]\n");
        out.push('\n');
        out.push_str("[exchange]\n");
        out.push_str("offers = [ { }, { }, { }, { }, { }, { } ]\n");
        out.push_str("history = [ ]\n");

        std::fs::write(&path, out).with_context(|| format!("write {}", path.display()))?;
        Ok(path)
    }
}

pub trait AccountLookup: Send + Sync {
    fn exists(&self, username: &str) -> bool;
    fn password_hash(&self, username: &str) -> anyhow::Result<Option<String>>;
}

#[derive(Debug, Deserialize)]
struct PlayerSaveHeader {
    #[serde(rename = "accountName")]
    _account_name: Option<String>,
    #[serde(rename = "passwordHash")]
    password_hash: Option<String>,
}

impl AccountLookup for FileAccountStore {
    fn exists(&self, username: &str) -> bool {
        self.account_path(username).exists()
    }

    fn password_hash(&self, username: &str) -> anyhow::Result<Option<String>> {
        let path = self.account_path(username);
        if !path.exists() {
            return Ok(None);
        }
        let raw =
            std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
        let header: PlayerSaveHeader =
            toml::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
        Ok(header.password_hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_account_store_finds_password_hash() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("alice.toml");
        std::fs::write(
            &path,
            r#"
accountName = "alice"
passwordHash = "$2a$10$xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
"#,
        )
        .unwrap();

        let store = FileAccountStore::new(dir.path().to_path_buf());
        assert!(store.exists("Alice"));
        assert_eq!(
            store.password_hash("ALICE").unwrap().as_deref(),
            Some("$2a$10$xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx")
        );
    }
}
