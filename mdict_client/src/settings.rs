use crate::{DEFAULT_FONT_SIZE, navigation::Lookup};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::PathBuf};

fn default_size(size: &i32) -> bool {
    *size == DEFAULT_FONT_SIZE
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub endpoint: String,
    pub dictionary: String,
    pub hover: bool,
    pub remember: bool,
    #[serde(skip_serializing_if = "default_size")]
    pub font_size: i32,
    // Only explicitly saved words persist. A different server, including a
    // different base path on the same host, has a separate collection.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    saved_words: BTreeMap<String, Vec<Lookup>>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            endpoint: "http://127.0.0.1:8080/".into(),
            dictionary: String::new(),
            hover: false,
            remember: false,
            font_size: DEFAULT_FONT_SIZE,
            saved_words: BTreeMap::new(),
        }
    }
}

impl Settings {
    fn path() -> Result<PathBuf> {
        Ok(dirs::config_dir()
            .context("No configuration directory")?
            .join("mdict_client")
            .join("settings.json"))
    }

    pub fn load() -> Self {
        let mut prefs: Self = Self::path()
            .ok()
            .and_then(|path| fs::read(path).ok())
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        prefs.font_size = prefs.font_size.clamp(12, 32);
        prefs
    }

    pub fn saved(&self) -> &[Lookup] {
        self.saved_words
            .get(&self.endpoint)
            .map_or(&[], Vec::as_slice)
    }

    pub fn saved_index(&self, word: &str) -> Option<usize> {
        self.saved()
            .iter()
            .position(|item| item.matches(&self.dictionary, word))
    }

    pub fn toggle_saved(&mut self, target: Lookup) {
        let items = self.saved_words.entry(self.endpoint.clone()).or_default();
        if let Some(index) = items.iter().position(|item| *item == target) {
            items.remove(index);
            if items.is_empty() {
                self.saved_words.remove(&self.endpoint);
            }
        } else {
            items.insert(0, target);
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        fs::create_dir_all(path.parent().unwrap())?;
        // A partial write must not erase the user's saved collection.
        let bytes = serde_json::to_vec_pretty(self)?;
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create_new(&temporary)?;
        let result = file.write_all(&bytes);
        drop(file);
        if let Err(error) = result.and_then(|_| fs::rename(&temporary, &path)) {
            let _ = fs::remove_file(&temporary);
            return Err(error.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_settings_keep_their_defaults_without_creating_a_word_list() {
        let json = r#"{"endpoint":"http://localhost:8080/","dictionary":"Book","hover":true,"remember":false}"#;
        let prefs: Settings = serde_json::from_str(json).unwrap();
        assert!(prefs.saved().is_empty());
        assert_eq!(prefs.font_size, DEFAULT_FONT_SIZE);
        assert_eq!(serde_json::to_string(&prefs).unwrap(), json);
    }

    #[test]
    fn saved_words_are_distinct_per_endpoint_and_dictionary() {
        let mut prefs = Settings::default();
        let all = Lookup {
            dictionary: String::new(),
            word: "café".into(),
        };
        let book = Lookup {
            dictionary: "Book".into(),
            ..all.clone()
        };
        prefs.toggle_saved(all.clone());
        prefs.toggle_saved(book.clone());
        assert_eq!(prefs.saved_index("café"), Some(1));
        let endpoint = prefs.endpoint.clone();
        prefs.endpoint.push_str("other/");
        assert!(prefs.saved().is_empty());
        prefs.toggle_saved(all.clone());
        prefs.font_size = 21;
        let json = serde_json::to_string(&prefs).unwrap();
        let mut restored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.font_size, 21);
        restored.toggle_saved(all.clone());
        assert!(restored.saved().is_empty());
        restored.endpoint = endpoint;
        assert_eq!(restored.saved(), [book.clone(), all.clone()]);
        restored.toggle_saved(book);
        restored.toggle_saved(all);
        assert!(
            !serde_json::to_string(&restored)
                .unwrap()
                .contains("saved_words")
        );
    }
}
