//! Settings files.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use aide_core::{
    HierarchicalId, MemorySettings, Settings,
    protocol::{SettingsChanges, SettingsScope},
};
use serde_json::Value;

/// A JSON file with a copy in memory.
struct Store {
    path: PathBuf,
    values: MemorySettings,
}

impl Store {
    fn load(path: PathBuf) -> Self {
        let values = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|error| {
                log::error!(
                    "Ignoring the unreadable settings in {}: {error}",
                    path.display()
                );
                // Keep them for the user instead of overwriting them.
                let backup = path.with_extension("json.unreadable");
                if let Err(error) = fs::rename(&path, backup) {
                    log::error!("Could not set {} aside: {error}", path.display());
                }
                BTreeMap::new()
            }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => BTreeMap::new(),
            Err(error) => {
                log::error!("Could not read {}: {error}", path.display());
                BTreeMap::new()
            }
        };
        Self {
            path,
            values: MemorySettings(values),
        }
    }

    fn change(&mut self, changes: SettingsChanges) -> io::Result<()> {
        for (key, value) in changes {
            match value {
                Some(value) => self.values.0.insert(key, value),
                None => self.values.0.remove(&key),
            };
        }
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        // Never leaves a half-written file behind.
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(&self.values.0)?)?;
        fs::rename(temporary, &self.path)
    }
}

pub struct Stores {
    versionable: Mutex<Store>,
    unversionable: Mutex<Store>,
}

impl Stores {
    pub fn load(directory: &Path, application: &str) -> Self {
        let store = |name: String| Mutex::new(Store::load(directory.join(name)));
        Self {
            versionable: store(format!("{application}.json")),
            unversionable: store(format!("{application}_unversionable.json")),
        }
    }

    fn with<T>(&self, scope: SettingsScope, run: impl FnOnce(&mut Store) -> T) -> T {
        let store = match scope {
            SettingsScope::Versionable => &self.versionable,
            SettingsScope::Unversionable => &self.unversionable,
        };
        run(&mut store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    pub fn values(&self, scope: SettingsScope) -> BTreeMap<String, Value> {
        self.with(scope, |store| store.values.0.clone())
    }

    pub fn value(&self, scope: SettingsScope, key: &HierarchicalId) -> Option<Value> {
        self.with(scope, |store| store.values.value(key))
    }

    pub fn change(&self, scope: SettingsScope, changes: SettingsChanges) -> io::Result<()> {
        self.with(scope, |store| store.change(changes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SCOPE: SettingsScope = SettingsScope::Versionable;

    #[test]
    fn changes_survive_a_restart() {
        let directory = tempfile::tempdir().unwrap();
        let nested = directory.path().join("organization");
        let stores = Stores::load(&nested, "app");
        let changes = [
            ("A/B".to_owned(), Some(json!(1))),
            ("C".to_owned(), Some(json!([2]))),
        ];
        stores.change(SCOPE, changes.into()).unwrap();
        stores
            .change(SCOPE, [("C".to_owned(), None)].into())
            .unwrap();

        let reloaded = Stores::load(&nested, "app");
        assert_eq!(
            reloaded.values(SCOPE),
            [("A/B".to_owned(), json!(1))].into()
        );
        assert_eq!(reloaded.value(SCOPE, &["A", "B"].into()), Some(json!(1)));
        assert!(reloaded.values(SettingsScope::Unversionable).is_empty());
    }

    #[test]
    fn an_unreadable_file_is_set_aside() {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("app.json"), "{broken").unwrap();
        let stores = Stores::load(directory.path(), "app");
        assert!(stores.values(SCOPE).is_empty());
        let backup = fs::read_to_string(directory.path().join("app.json.unreadable")).unwrap();
        assert_eq!(backup, "{broken");
    }
}
