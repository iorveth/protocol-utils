//! Key management functionality for test environment.

use std::collections::BTreeMap;

const DEFAULT_KEYRING_BACKEND: &str = "test";

/// Key management operations
#[derive(Debug, Clone)]
pub struct KeyManager {
    /// Keyring backend type (e.g., "test")
    pub backend: String,
    /// Map of address aliases to mnemonics
    pub keys: BTreeMap<String, String>,
}

impl KeyManager {
    /// Creates a new KeyManager instance with default keyring backend
    pub fn new_with_default_keyring_backend(keys: Option<BTreeMap<String, String>>) -> Self {
        let keys = keys.unwrap_or_default();

        Self {
            backend: DEFAULT_KEYRING_BACKEND.to_string(),
            keys,
        }
    }

    /// Creates a new KeyManager instance with provided keys and keyring backend
    pub fn new(backend: String, keys: Option<BTreeMap<String, String>>) -> Self {
        let keys = keys.unwrap_or_default();

        Self { backend, keys }
    }

    /// Retrieves the last key alias from the key manager keys map.
    /// Works with BTreeMap to ensure deterministic order.
    pub fn last_key_alias(&self) -> Option<&String> {
        self.keys.keys().last()
    }

    /// Add a key to the key manager
    pub fn add_key(&mut self, alias: String, mnemonic: String) {
        self.keys.insert(alias, mnemonic);
    }

    /// Remove a key with a given alias from the key manager
    pub fn remove_key(&mut self, alias: &str) {
        self.keys.remove(alias);
    }

    /// Get a key with a given alias from the key manager
    pub fn get_key(&self, alias: &str) -> Option<&String> {
        self.keys.get(alias)
    }

    /// Generate commands to import keys
    pub fn import_keys_commands(&self) -> Vec<Vec<String>> {
        if self.keys.is_empty() {
            return vec![];
        }

        self.keys
            .iter()
            .map(|(alias, mnemonic)| {
                vec![
                    "sh".to_string(),
                    "-c".to_string(),
                    format!(
                        "echo '{}' | dchain keys add {} --keyring-backend {} --recover",
                        mnemonic, alias, self.backend
                    ),
                ]
            })
            .collect()
    }

    /// Get keyring backend type
    pub fn backend(&self) -> &str {
        &self.backend
    }
}
