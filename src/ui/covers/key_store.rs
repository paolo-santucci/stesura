//! The key of the author for OpenAI (COV-04): in the keyring of the system, and never in
//! the library, the settings, a backup or a message.
//!
//! In the Flatpak libsecret keeps it in an encrypted file of the application whose key
//! comes from the portal for secrets, so it needs no permission. Where there is no
//! keyring the key lives in memory until Stesura closes.

use std::cell::RefCell;
use std::collections::HashMap;

use gettextrs::gettext;
use gtk::glib;
use libsecret::{Schema, SchemaAttributeType, SchemaFlags, COLLECTION_DEFAULT};

use crate::ui::APP_ID;

/// The attribute that names the service of a key.
const SERVICE: &str = "service";
const OPEN_AI: &str = "openai";

/// Where keys are kept.
pub(in crate::ui) enum Keyring {
    /// The keyring of the system.
    System,
    /// One of a scenario, in memory.
    Memory(RefCell<Option<String>>),
    /// None, as on a computer without one.
    Missing,
}

/// The keyring did not answer, or refused.
#[derive(Debug)]
struct Unavailable;

/// Where a key went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    InKeyring,
    /// In memory, until Stesura closes.
    UntilTheEnd,
}

pub(super) struct KeyStore {
    keyring: Keyring,
    /// The key that no keyring took.
    in_memory: RefCell<Option<String>>,
}

impl KeyStore {
    pub(super) fn new(keyring: Keyring) -> Self {
        Self {
            keyring,
            in_memory: RefCell::new(None),
        }
    }

    /// The key, when there is one. The system can ask the author to open the keyring.
    pub(super) async fn key(&self) -> Option<String> {
        let in_memory = self.in_memory.borrow().clone();
        match in_memory {
            Some(key) => Some(key),
            None => self.keyring.look_up().await.unwrap_or_default(),
        }
    }

    /// Keeps `key` in the place of any other.
    pub(super) async fn keep(&self, key: String) -> Kept {
        if self.keyring.store(&key).await.is_ok() {
            self.in_memory.replace(None);
            return Kept::InKeyring;
        }
        self.in_memory.replace(Some(key));
        Kept::UntilTheEnd
    }

    /// Removes the key from everywhere; whether it is gone.
    pub(super) async fn forget(&self) -> bool {
        self.in_memory.replace(None);
        self.keyring.clear().await.is_ok()
    }
}

impl Keyring {
    async fn look_up(&self) -> Result<Option<String>, Unavailable> {
        match self {
            Self::System => {
                let found = libsecret::password_lookup_future(Some(&schema()), attributes()).await;
                let found = found.map_err(unavailable)?;
                Ok(found.map(String::from))
            }
            Self::Memory(kept) => Ok(kept.borrow().clone()),
            Self::Missing => Err(Unavailable),
        }
    }

    async fn store(&self, key: &str) -> Result<(), Unavailable> {
        match self {
            Self::System => {
                // The name of the entry in the application for passwords.
                let label = gettext("OpenAI key of Stesura");
                libsecret::password_store_future(
                    Some(&schema()),
                    attributes(),
                    Some(COLLECTION_DEFAULT.as_str()),
                    &label,
                    key,
                )
                .await
                .map_err(unavailable)
            }
            Self::Memory(kept) => {
                kept.replace(Some(key.to_owned()));
                Ok(())
            }
            Self::Missing => Err(Unavailable),
        }
    }

    async fn clear(&self) -> Result<(), Unavailable> {
        match self {
            Self::System => {
                let cleared = libsecret::password_clear_future(Some(&schema()), attributes()).await;
                cleared.map_err(unavailable)
            }
            Self::Memory(kept) => {
                kept.replace(None);
                Ok(())
            }
            Self::Missing => Err(Unavailable),
        }
    }
}

fn schema() -> Schema {
    let attributes = HashMap::from([(SERVICE, SchemaAttributeType::String)]);
    Schema::new(APP_ID, SchemaFlags::NONE, attributes)
}

fn attributes() -> HashMap<&'static str, &'static str> {
    HashMap::from([(SERVICE, OPEN_AI)])
}

/// Logs what the keyring says, which never has the key in it.
#[allow(clippy::needless_pass_by_value, reason = "the shape of map_err")]
fn unavailable(error: glib::Error) -> Unavailable {
    glib::g_warning!("stesura", "the keyring did not answer: {}", error.message());
    Unavailable
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run<T>(future: impl std::future::Future<Output = T>) -> T {
        glib::MainContext::new().block_on(future)
    }

    #[test]
    fn a_key_is_kept_found_and_forgotten() {
        let keys = KeyStore::new(Keyring::Memory(RefCell::default()));
        assert_eq!(run(keys.key()), None);
        assert_eq!(run(keys.keep("sk-one".to_owned())), Kept::InKeyring);
        assert!(keys.in_memory.borrow().is_none());
        assert_eq!(run(keys.key()).as_deref(), Some("sk-one"));
        assert!(run(keys.forget()));
        assert_eq!(run(keys.key()), None);
    }

    #[test]
    fn without_a_keyring_the_key_lives_in_memory() {
        let keys = KeyStore::new(Keyring::Missing);
        assert_eq!(run(keys.keep("sk-one".to_owned())), Kept::UntilTheEnd);
        assert_eq!(run(keys.key()).as_deref(), Some("sk-one"));
        run(keys.forget());
        assert_eq!(run(keys.key()), None);
    }
}
