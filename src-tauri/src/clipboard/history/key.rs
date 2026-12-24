//! The key the clipboard history is encrypted with: 32 random bytes that Hako
//! makes once and keeps in the keychain of macOS. No Tauri types.

use std::fmt::Write;

/// The length of the key, in bytes, as SQLCipher takes it.
const LENGTH: usize = 32;

/// A key. It has no `Debug`, so that it cannot end up in the record.
#[derive(Clone, PartialEq)]
pub struct Key([u8; LENGTH]);

impl Key {
    fn random() -> Result<Key, String> {
        random_bytes().map(Key)
    }

    #[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
    pub fn from_bytes(bytes: &[u8]) -> Result<Key, String> {
        bytes
            .try_into()
            .map(Key)
            .map_err(|_| format!("the key in the keychain has {} bytes", bytes.len()))
    }

    /// Only macOS has a keychain to keep them in.
    #[cfg(target_os = "macos")]
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }

    /// The key as SQLCipher takes one that is used as it is. Any other text
    /// is a password for it, which it makes a key from.
    pub fn for_sqlcipher(&self) -> String {
        format!("x'{}'", hex(&self.0))
    }
}

pub fn random_bytes<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|error| format!("could not make a key: {error}"))?;
    Ok(bytes)
}

/// The bytes in hexadecimal digits.
pub fn hex(bytes: &[u8]) -> String {
    let mut text = String::new();
    for byte in bytes {
        // Writing to a String does not fail.
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// Where the key is kept.
pub trait Keychain {
    /// The key, or `None` when there is none yet.
    fn read(&self) -> Result<Option<Key>, String>;

    /// Keeps `key`, unless there is one already.
    fn add(&self, key: &Key) -> Result<Added, String>;
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
#[derive(Debug, PartialEq)]
pub enum Added {
    Kept,
    /// There is a key already, which stays as it is.
    AlreadyThere,
}

/// The key in `keychain`, made and kept there when there is none.
pub fn read_or_make(keychain: &impl Keychain) -> Result<Key, String> {
    if let Some(key) = keychain.read()? {
        return Ok(key);
    }
    let key = Key::random()?;
    match keychain.add(&key)? {
        Added::Kept => Ok(key),
        // Another Hako made one in between, and encrypts with it.
        Added::AlreadyThere => keychain
            .read()?
            .ok_or_else(|| "the key was removed from the keychain".to_owned()),
    }
}

#[cfg(test)]
pub mod testing {
    use std::cell::RefCell;

    use super::*;

    /// A keychain in memory.
    #[derive(Default)]
    pub struct Memory {
        pub key: RefCell<Option<Key>>,
        /// A key that another Hako keeps between the reading and the adding.
        pub made_meanwhile: Option<Key>,
        pub refuses_to_read: bool,
        pub refuses_to_add: bool,
    }

    impl Keychain for Memory {
        fn read(&self) -> Result<Option<Key>, String> {
            if self.refuses_to_read {
                return Err("refused to read".to_owned());
            }
            Ok(self.key.borrow().clone())
        }

        fn add(&self, key: &Key) -> Result<Added, String> {
            if self.refuses_to_add {
                return Err("refused to add".to_owned());
            }
            if let Some(other) = &self.made_meanwhile {
                self.key.replace(Some(other.clone()));
            }
            if self.key.borrow().is_some() {
                return Ok(Added::AlreadyThere);
            }
            self.key.replace(Some(key.clone()));
            Ok(Added::Kept)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::Memory;
    use super::*;

    #[test]
    fn makes_a_key_once_and_reads_it_from_then_on() {
        let keychain = Memory::default();

        let made = read_or_make(&keychain).ok().unwrap();

        assert!(keychain.key.borrow().as_ref() == Some(&made));
        assert!(read_or_make(&keychain).ok().unwrap() == made);
    }

    #[test]
    fn makes_another_key_each_time() {
        assert!(Key::random().ok().unwrap() != Key::random().ok().unwrap());
    }

    #[test]
    fn uses_the_key_another_hako_kept_first() {
        let first = Key::from_bytes(&[7; LENGTH]).ok().unwrap();
        let keychain = Memory {
            made_meanwhile: Some(first.clone()),
            ..Memory::default()
        };

        assert!(read_or_make(&keychain).ok().unwrap() == first);
        assert!(keychain.key.borrow().as_ref() == Some(&first));
    }

    #[test]
    fn has_no_key_when_the_keychain_refuses() {
        for keychain in [
            Memory {
                refuses_to_read: true,
                ..Memory::default()
            },
            Memory {
                refuses_to_add: true,
                ..Memory::default()
            },
        ] {
            assert!(read_or_make(&keychain).is_err());
        }
    }

    #[test]
    fn is_64_hexadecimal_digits_for_sqlcipher() {
        let mut bytes = [0xab; LENGTH];
        bytes[0] = 0x01;
        let key = Key::from_bytes(&bytes).ok().unwrap();

        assert_eq!(key.for_sqlcipher(), format!("x'01{}'", "ab".repeat(31)));
    }
}
