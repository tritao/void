use std::{
    collections::BTreeMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

pub const DEFAULT_GAME_PROPERTIES: &str =
    include_str!(concat!(env!("OUT_DIR"), "/default_game.properties"));

#[derive(Debug, Clone)]
pub struct Settings {
    props: BTreeMap<String, String>,
}

impl Settings {
    pub fn from_map(props: BTreeMap<String, String>) -> Self {
        Self { props }
    }

    pub fn load_from_reader(mut reader: impl Read) -> anyhow::Result<Self> {
        let mut buf = String::new();
        reader.read_to_string(&mut buf)?;
        Self::load_from_str(&buf)
    }

    pub fn load_from_str(input: &str) -> anyhow::Result<Self> {
        let map: std::collections::HashMap<String, String> =
            java_properties::read(input.as_bytes())?;
        Ok(Self::from_map(map.into_iter().collect()))
    }

    pub fn load_game_properties(path: Option<&Path>) -> anyhow::Result<Self> {
        if let Some(path) = path {
            return Self::load_from_file(path);
        }

        let local = PathBuf::from("game.properties");
        if local.exists() {
            return Self::load_from_file(&local);
        }

        Self::load_from_str(DEFAULT_GAME_PROPERTIES)
    }

    pub fn load_from_file(path: &Path) -> anyhow::Result<Self> {
        let file = File::open(path)?;
        Self::load_from_reader(file)
    }

    pub fn get_or_none(&self, key: &str) -> Option<&str> {
        self.props.get(key).map(|s| s.as_str())
    }

    pub fn get_string(&self, key: &str, default: &str) -> String {
        self.get_or_none(key).unwrap_or(default).to_string()
    }

    pub fn get_i64(&self, key: &str, default: i64) -> i64 {
        self.get_or_none(key)
            .and_then(|s| s.parse::<i64>().ok())
            .unwrap_or(default)
    }

    pub fn get_f64(&self, key: &str, default: f64) -> f64 {
        self.get_or_none(key)
            .and_then(|s| s.parse::<f64>().ok())
            .unwrap_or(default)
    }

    pub fn get_bool_strict(&self, key: &str, default: bool) -> bool {
        match self.get_or_none(key) {
            Some("true") => true,
            Some("false") => false,
            _ => default,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.props.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }

    pub fn len(&self) -> usize {
        self.props.len()
    }

    pub fn is_empty(&self) -> bool {
        self.props.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_properties() {
        let settings = Settings::load_from_str("a=b\nc = d\n").unwrap();
        assert_eq!(settings.get_or_none("a"), Some("b"));
        assert_eq!(settings.get_or_none("c"), Some("d"));
    }

    #[test]
    fn strict_bool_parsing() {
        let settings = Settings::load_from_str("t=true\nf=false\nx=yes\n").unwrap();
        assert!(settings.get_bool_strict("t", false));
        assert!(!settings.get_bool_strict("f", true));
        assert!(settings.get_bool_strict("x", true));
    }
}
