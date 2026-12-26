//! The images in the conversations with the Bots: what each is, where it is kept, and
//! the addresses that the page asks for them at. No Tauri types.
//!
//! One that the user attaches is copied into a folder of Hako's. Each time Hako starts,
//! those go that are in nothing the user wrote and Claude did not answer yet
//! (`drafts.rs`). Claude Code keeps all that were said in the lines of its conversations,
//! and after Hako was opened again they are read from there, each only when it is to be
//! shown.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use imagesize::ImageType;

/// The scheme of the addresses, which the content security policy allows.
pub const SCHEME: &str = "picture";

/// How much of an image in base64 is read at first to know its size. A photo can have
/// a lot before it.
const START: usize = 64 * 1024;

/// What is known of an image without looking at what is in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct About {
    /// As Claude Code calls it, such as `image/png`.
    pub form: &'static str,
    /// In pixels.
    pub width: u32,
    pub height: u32,
}

impl About {
    /// None when it is in no form that Claude takes.
    pub fn of(data: &[u8]) -> Option<About> {
        let form = match imagesize::image_type(data).ok()? {
            ImageType::Png => "image/png",
            ImageType::Jpeg => "image/jpeg",
            ImageType::Gif => "image/gif",
            ImageType::Webp => "image/webp",
            _ => return None,
        };
        let size = imagesize::blob_size(data).ok()?;
        Some(About {
            form,
            width: size.width.try_into().ok()?,
            height: size.height.try_into().ok()?,
        })
    }

    pub fn of_base64(data: &str) -> Option<About> {
        // Any number of bytes that makes up whole groups of four characters.
        let start = data.get(..START).unwrap_or(data);
        let of = |data: &str| About::of(&BASE64_STANDARD.decode(data).ok()?);
        of(start).or_else(|| of(data))
    }
}

/// Where an image is.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    Copy(PathBuf),
    /// In a line that Claude Code keeps.
    Line {
        line: Line,
        /// How many images are before it there.
        before: usize,
    },
}

/// Where a line is in a file of Claude Code, in bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub file: Arc<Path>,
    pub at: u64,
    pub length: usize,
}

impl Line {
    pub fn read(&self) -> io::Result<Vec<u8>> {
        let mut file = File::open(&self.file)?;
        file.seek(SeekFrom::Start(self.at))?;
        let mut line = vec![0; self.length];
        file.read_exact(&mut line)?;
        Ok(line)
    }
}

/// All images that there are, by their IDs.
pub struct Pictures {
    folder: PathBuf,
    places: Mutex<HashMap<String, Place>>,
    /// Held while a line is read, which has all images that were said at once and can be
    /// very long.
    reading: Mutex<()>,
}

impl Pictures {
    /// Removes all but the `used` ones from the folder, so there is to be one alone while
    /// Hako runs.
    pub fn new(folder: PathBuf, used: &HashSet<String>) -> Pictures {
        let places = clear(&folder, used).unwrap_or_else(|error| {
            log::error!("failed to clear the folder of what was attached: {error}");
            HashMap::new()
        });
        Pictures {
            folder,
            places: Mutex::new(places),
            reading: Mutex::default(),
        }
    }

    /// Keeps a copy of what the user attached under this ID. None when it is no image
    /// that Claude takes.
    pub fn attach(&self, id: &str, data: &[u8]) -> io::Result<Option<About>> {
        let Some(about) = About::of(data) else {
            return Ok(None);
        };
        fs::create_dir_all(&self.folder)?;
        let file = self.folder.join(id);
        fs::write(&file, data)?;
        self.lock().insert(id.into(), Place::Copy(file));
        Ok(Some(about))
    }

    pub fn add(&self, places: impl IntoIterator<Item = (String, Place)>) {
        self.lock().extend(places);
    }

    /// The image with its form, for Claude Code.
    pub fn in_base64(&self, id: &str) -> Option<(&'static str, String)> {
        let (form, data) = self.read(id)?;
        Some((form, BASE64_STANDARD.encode(data)))
    }

    /// The image with its form. None when there is none that can be read any more.
    pub fn read(&self, id: &str) -> Option<(&'static str, Vec<u8>)> {
        let place = self.lock().get(id).cloned()?;
        let read = match place {
            Place::Copy(file) => fs::read(file).map(Some),
            Place::Line { line, before } => {
                let _one = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
                line.read().map(|line| {
                    let image = super::conversation::image_in(&line, before)?;
                    BASE64_STANDARD.decode(image).ok()
                })
            }
        };
        let data = read.unwrap_or_else(|error| {
            log::error!("failed to read an image of a Bot: {error}");
            None
        })?;
        Some((About::of(&data)?.form, data))
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<String, Place>> {
        self.places.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Removes all but the `used` ones from the folder, and itself when none is left. Where
/// those are, by their IDs.
fn clear(folder: &Path, used: &HashSet<String>) -> io::Result<HashMap<String, Place>> {
    let files = match fs::read_dir(folder) {
        Ok(files) => files,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(HashMap::new()),
        Err(error) => return Err(error),
    };
    let mut left = HashMap::new();
    for file in files {
        let file = file?.path();
        let id = file.file_name().unwrap_or_default().to_string_lossy();
        if used.contains(&*id) {
            left.insert(id.into_owned(), Place::Copy(file));
        } else if let Err(error) = fs::remove_file(&file) {
            log::error!("failed to remove what was attached: {error}");
        }
    }
    if left.is_empty() {
        fs::remove_dir(folder)?;
    }
    Ok(left)
}

/// The ID of the image at an address, given the part of it that follows the host.
pub fn asked_at(address_path: &str) -> Option<&str> {
    address_path.strip_prefix('/').filter(|id| !id.is_empty())
}

#[cfg(test)]
pub mod testing {
    /// An image that is as large as this and has nothing in it.
    pub fn png(width: u32, height: u32) -> Vec<u8> {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(width.to_be_bytes());
        png.extend(height.to_be_bytes());
        png.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
        png
    }
}

#[cfg(test)]
mod tests {
    use super::testing::png;
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn knows_the_forms_that_claude_takes_by_what_is_in_them() {
        let gif = b"GIF89a\x03\0\x02\0\0\0\0;".to_vec();
        assert_eq!(
            About::of(&gif),
            Some(About {
                form: "image/gif",
                width: 3,
                height: 2
            })
        );
        assert_eq!(About::of(&png(300, 200)).unwrap().form, "image/png");
        for other in [&b"II*\0\x08\0\0\0\0\0"[..], b"%PDF-1.7", b"plain", b""] {
            assert_eq!(About::of(other), None);
        }
    }

    #[test]
    fn finds_the_size_also_behind_what_a_photo_says_of_itself() {
        // Two segments, each as long as one can be, and then the size.
        let mut jpeg = b"\xff\xd8".to_vec();
        for _ in 0..2 {
            jpeg.extend(b"\xff\xe1\xff\xff");
            jpeg.extend([0; 0xffff - 2]);
        }
        jpeg.extend(b"\xff\xc0\0\x0b\x08\0\x02\0\x03\x01\x01\x11\0\xff\xd9");
        let about = About::of_base64(&BASE64_STANDARD.encode(jpeg)).unwrap();
        assert_eq!(
            (about.form, about.width, about.height),
            ("image/jpeg", 3, 2)
        );
    }

    #[test]
    fn keeps_what_the_user_attached_while_it_is_used_once_hako_starts_again() {
        let folder = Folder::new();
        let attached = folder.join("attached");
        let none = HashSet::new();
        let pictures = Pictures::new(attached.clone(), &none);
        assert_eq!(pictures.attach("text", b"plain").unwrap(), None);
        assert!(!attached.exists());

        let image = png(30, 20);
        assert_eq!(pictures.attach("a", &image).unwrap().unwrap().width, 30);
        assert_eq!(pictures.read("a"), Some(("image/png", image.clone())));
        assert_eq!(pictures.read("b"), None);

        fs::write(folder.join("beside"), "").unwrap();
        pictures.attach("b", &image).unwrap();
        let pictures = Pictures::new(attached.clone(), &["a".into(), "gone".into()].into());
        assert_eq!(pictures.read("a"), Some(("image/png", image)));
        assert_eq!(pictures.read("b"), None);
        assert!(!attached.join("b").exists());

        let pictures = Pictures::new(attached.clone(), &none);
        assert_eq!(pictures.read("a"), None);
        assert!(!attached.exists() && folder.join("beside").exists());
    }

    #[test]
    fn reads_the_id_in_an_address() {
        assert_eq!(asked_at("/a-0"), Some("a-0"));
        assert_eq!(asked_at("/"), None);
        assert_eq!(asked_at(""), None);
    }
}
