//! User configuration persisted as `config.json`.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub username: String,
    pub ram_gb: u32,
    pub loader: String,
    pub version: String,
    pub only_installed: bool,
    pub java_path: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            username: "Player".to_string(),
            ram_gb: 4,
            loader: "Vanilla".to_string(),
            version: "1.21.4".to_string(),
            only_installed: false,
            java_path: String::new(),
        }
    }
}

impl Config {
    /// Load the config, falling back to defaults when the file is missing or broken.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<Config>(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip() {
        let dir = std::env::temp_dir().join(format!("rusty_config_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");

        let config = Config {
            username: "Steve".to_string(),
            ram_gb: 8,
            loader: "Fabric".to_string(),
            version: "1.20.4".to_string(),
            only_installed: true,
            java_path: String::new(),
        };
        config.save(&path).unwrap();

        let loaded = Config::load(&path);
        assert_eq!(loaded.username, "Steve");
        assert_eq!(loaded.ram_gb, 8);
        assert_eq!(loaded.loader, "Fabric");
        assert_eq!(loaded.version, "1.20.4");
        assert!(loaded.only_installed);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_gives_defaults() {
        let path = std::env::temp_dir().join("rusty_definitely_missing_config.json");
        let _ = std::fs::remove_file(&path);
        let config = Config::load(&path);
        assert_eq!(config.username, "Player");
        assert_eq!(config.ram_gb, 4);
        assert_eq!(config.loader, "Vanilla");
    }

    #[test]
    fn broken_file_gives_defaults() {
        let dir = std::env::temp_dir().join(format!("rusty_config_broken_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.json");
        std::fs::write(&path, "not json at all").unwrap();
        let config = Config::load(&path);
        assert_eq!(config.username, "Player");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
