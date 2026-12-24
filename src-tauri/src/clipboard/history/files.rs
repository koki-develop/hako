//! The files that hold the images of the clipboard history, beside
//! `history.db`: a large image in the database would be written again each time
//! that is made again. Each is encrypted with a key of its own, which is only in
//! the row it belongs to, so that no file can be read once its row is gone.
//! No Tauri types.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::PathBuf;

use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};

/// The key of one file.
pub type Key = [u8; 32];

/// An encrypted image that is not on the disk yet.
pub struct Sealed {
    pub name: String,
    pub key: Key,
    data: Vec<u8>,
}

impl Sealed {
    pub fn new(mut data: Vec<u8>) -> Result<Sealed, String> {
        let mut key = Key::default();
        random(&mut key)?;
        cipher(&key)?
            .seal_in_place_append_tag(nonce(), Aad::empty(), &mut data)
            .map_err(|_| "could not encrypt an image".to_owned())?;
        let mut bytes = [0; 16];
        random(&mut bytes)?;
        let mut name = String::new();
        for byte in bytes {
            // Writing to a String does not fail.
            let _ = write!(name, "{byte:02x}");
        }
        Ok(Sealed { name, key, data })
    }
}

fn random(bytes: &mut [u8]) -> Result<(), String> {
    getrandom::fill(bytes).map_err(|error| format!("could not make a key: {error}"))
}

fn cipher(key: &Key) -> Result<LessSafeKey, String> {
    UnboundKey::new(&AES_256_GCM, key)
        .map(LessSafeKey::new)
        .map_err(|_| "a key does not have the right length".to_owned())
}

/// The same each time, as no key encrypts more than one file.
fn nonce() -> Nonce {
    Nonce::assume_unique_for_key([0; NONCE_LEN])
}

/// Reads an encrypted image. One that was changed cannot be read.
pub fn unseal(mut file: File, key: &Key) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    file.read_to_end(&mut data)
        .map_err(|error| format!("could not read an image: {error}"))?;
    let length = cipher(key)?
        .open_in_place(nonce(), Aad::empty(), &mut data)
        .map_err(|_| "the file of an image is damaged".to_owned())?
        .len();
    data.truncate(length);
    Ok(data)
}

/// The folder they are in.
pub struct Files(PathBuf);

impl Files {
    pub fn new(folder: PathBuf) -> Files {
        Files(folder)
    }

    /// Writes the file, and waits until the disk has it.
    pub fn write(&self, sealed: &Sealed) -> io::Result<()> {
        fs::create_dir_all(&self.0)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(self.0.join(&sealed.name))?;
        file.write_all(&sealed.data)?;
        file.sync_all()
    }

    pub fn open(&self, name: &str) -> io::Result<File> {
        File::open(self.0.join(name))
    }

    /// Deletes every file but those with these names.
    pub fn keep_only(&self, names: &HashSet<String>) -> io::Result<()> {
        let entries = match fs::read_dir(&self.0) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            if !name.to_str().is_some_and(|name| names.contains(name)) {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn a_file_is_read_as_it_was_written() {
        let folder = Folder::new();
        let files = Files::new(folder.join("images"));
        for data in [vec![], vec![7], vec![7; 100_000]] {
            let sealed = Sealed::new(data.clone()).unwrap();
            files.write(&sealed).unwrap();
            let read = unseal(files.open(&sealed.name).unwrap(), &sealed.key).unwrap();
            assert!(read == data, "{} bytes", data.len());
        }
    }

    #[test]
    fn no_two_files_share_a_key_or_a_name() {
        let [one, other] = [(); 2].map(|()| Sealed::new(b"the same".to_vec()).unwrap());
        assert_ne!(one.key, other.key);
        assert_ne!(one.name, other.name);
        assert_ne!(one.data, other.data);
    }

    #[test]
    fn there_is_nothing_to_delete_before_the_first_image() {
        let folder = Folder::new();
        let files = Files::new(folder.join("images"));

        files.keep_only(&HashSet::new()).unwrap();
        assert!(!folder.join("images").exists());

        // A folder that cannot be read is another matter.
        fs::write(folder.join("images"), "").unwrap();
        assert!(files.keep_only(&HashSet::new()).is_err());
    }
}
