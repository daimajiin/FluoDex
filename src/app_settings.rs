//! Per-user preferences, deliberately independent of the active collection.
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const MAX_RECENT_COLLECTIONS: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub show_mountains: bool,
    pub active_collection: Option<PathBuf>,
    pub recent_collections: Vec<PathBuf>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self { show_mountains: true, active_collection: None, recent_collections: Vec::new() }
    }
}

pub fn settings_path() -> Result<PathBuf> {
    let dir = dirs::config_dir()
        .or_else(|| dirs::home_dir().map(|home| home.join(".config")))
        .ok_or_else(|| anyhow!("Cannot locate the user's settings folder"))?;
    Ok(dir.join("FluoDex").join("settings.json"))
}

pub fn same_location(first: &Path, second: &Path) -> bool {
    if first == second { return true; }
    match (first.canonicalize(), second.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

impl AppSettings {
    pub fn load(path: &Path) -> Result<Self> {
        match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes)
                .with_context(|| format!("Reading settings {}", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error).with_context(|| format!("Reading settings {}", path.display())),
        }
    }

    pub fn select_collection(&mut self, root: &Path) {
        self.active_collection = Some(root.to_path_buf());
        self.recent_collections.retain(|other| !same_location(other, root));
        self.recent_collections.insert(0, root.to_path_buf());
        self.recent_collections.truncate(MAX_RECENT_COLLECTIONS);
    }

    // Write a sibling temporary file first. If saving fails, the previous
    // preferences (and the active collection path) remain intact.
    pub fn save(&self, path: &Path) -> Result<()> {
        let parent = path.parent().ok_or_else(|| anyhow!("Invalid settings path"))?;
        let data = serde_json::to_vec_pretty(self)?;
        fs::create_dir_all(parent)
            .with_context(|| format!("Creating settings folder {}", parent.display()))?;
        let temporary = parent.join(format!(".settings-{}.tmp", Uuid::new_v4()));
        let result = (|| -> Result<()> {
            let mut file = OpenOptions::new().write(true).create_new(true).open(&temporary)?;
            file.write_all(&data)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temporary, path)?;
            Ok(())
        })();
        if result.is_err() { let _ = fs::remove_file(&temporary); }
        result.with_context(|| format!("Saving settings {}", path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_round_trip_and_recent_collections_are_independent() {
        let root = std::env::temp_dir().join(format!("fluodex-settings-{}", Uuid::new_v4()));
        let path = root.join("config/settings.json");
        let a = root.join("collection A");
        let b = root.join("collection B");
        let mut settings = AppSettings::load(&path).unwrap();
        assert!(settings.show_mountains);
        assert!(settings.active_collection.is_none());
        settings.show_mountains = false;
        settings.select_collection(&a);
        settings.save(&path).unwrap();
        assert_eq!(AppSettings::load(&path).unwrap(), settings);
        settings.select_collection(&b);
        settings.save(&path).unwrap();
        let saved = AppSettings::load(&path).unwrap();
        assert_eq!(saved.active_collection.as_ref(), Some(&b));
        assert_eq!(saved.recent_collections, vec![b.clone(),a.clone()]);
        assert!(!saved.show_mountains);
        settings.select_collection(&a);
        assert_eq!(settings.recent_collections, vec![a,b]);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_fields_default_and_corrupt_settings_are_not_silently_reset() {
        let root = std::env::temp_dir().join(format!("fluodex-settings-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let path = root.join("settings.json");
        fs::write(&path, "{}").unwrap();
        assert_eq!(AppSettings::load(&path).unwrap(), AppSettings::default());
        fs::write(&path, "not json").unwrap();
        assert!(AppSettings::load(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "not json");
        fs::remove_dir_all(root).unwrap();
    }
}
