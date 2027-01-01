use crate::{DEFAULT_FONT_SIZE, api::Dictionary, navigation::Lookup};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Write,
    path::PathBuf,
};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Choice {
    pub name: String,
    pub enabled: bool,
}

/// The empty name is the synthetic All tab. New dictionaries join a full
/// collection, but should not expand an explicitly selected subset.
pub fn choices(catalog: &[Dictionary], saved: &[Choice]) -> Vec<Choice> {
    let names = catalog.iter().map(|d| &d.name).filter(|n| !n.is_empty());
    let mut remaining: HashSet<_> = names.clone().collect();
    let mut choices: Vec<_> = saved
        .iter()
        .filter(|c| remaining.remove(&c.name))
        .cloned()
        .collect();
    if !choices.iter().any(|c| c.enabled) {
        return names
            .map(|name| Choice {
                name: name.clone(),
                enabled: true,
            })
            .collect();
    }
    let enabled = saved.iter().all(|c| c.enabled);
    choices.extend(
        names
            .filter(|name| remaining.remove(name))
            .map(|name| Choice {
                name: name.clone(),
                enabled,
            }),
    );
    choices
}

/// Default All needs neither a stored preference nor explicit query parameters.
pub fn lookup_order(catalog: &[Dictionary], choices: &[Choice]) -> Vec<String> {
    let selected = choices.iter().filter(|c| c.enabled).map(|c| &c.name);
    if selected
        .clone()
        .eq(catalog.iter().map(|d| &d.name).filter(|n| !n.is_empty()))
    {
        vec![]
    } else {
        selected.cloned().collect()
    }
}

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
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    dictionary_order: BTreeMap<String, Vec<Choice>>,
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
            dictionary_order: BTreeMap::new(),
        }
    }
}

impl Settings {
    pub fn choices(&self, catalog: &[Dictionary]) -> Vec<Choice> {
        let saved = self
            .dictionary_order
            .get(&self.endpoint)
            .map_or(&[][..], Vec::as_slice);
        choices(catalog, saved)
    }

    pub fn set_order(&mut self, order: Vec<Choice>) {
        if order.is_empty() {
            self.dictionary_order.remove(&self.endpoint);
        } else {
            self.dictionary_order.insert(self.endpoint.clone(), order);
        }
    }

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
    fn all_uses_stable_names_and_keeps_custom_choices_per_server() {
        let catalog = |names: &[&str]| {
            names
                .iter()
                .map(|name| Dictionary {
                    name: name.to_string(),
                    title: String::new(),
                    entries: 3,
                })
                .collect::<Vec<_>>()
        };
        let source = catalog(&["", "A", "B", "C & 中文"]);
        let mut prefs = Settings::default();
        let mut full = prefs.choices(&source);
        assert!(lookup_order(&source, &full).is_empty());
        full.reverse();
        assert_eq!(lookup_order(&source, &full), ["C & 中文", "B", "A"]);
        let changed = catalog(&["", "New", "B", "C & 中文"]);
        assert_eq!(
            lookup_order(&changed, &choices(&changed, &full)),
            ["C & 中文", "B", "New"]
        );
        full[1].enabled = false;
        prefs.set_order(full);
        let mut restored: Settings =
            serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
        assert_eq!(
            lookup_order(&source, &restored.choices(&source)),
            ["C & 中文", "A"]
        );
        assert_eq!(
            lookup_order(&changed, &restored.choices(&changed)),
            ["C & 中文"]
        );
        let missing = catalog(&["", "B"]);
        assert!(restored.choices(&missing)[0].enabled);
        restored.endpoint.push_str("another/");
        assert!(lookup_order(&source, &restored.choices(&source)).is_empty());
        prefs.set_order(vec![]);
        assert!(
            !serde_json::to_string(&prefs)
                .unwrap()
                .contains("dictionary_order")
        );
    }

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
