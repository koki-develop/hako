//! The images that are copied: which forms are kept, and what is done with one.
//! No Tauri types.
//!
//! An image is kept as it was copied. A smaller one is made of each for the
//! list and the preview, and a PNG in the place of a TIFF, which many apps copy
//! and which takes 80 times the room of a PNG for a screenshot. What is in an
//! image can be from anywhere, so it is looked at only in a process of its own:
//! the one that reads the clipboard (`read.rs`), or that converts (`convert.rs`).

mod platform;

use std::fmt;

pub use platform::Mac;

pub const PNG: &str = "public.png";
pub const TIFF: &str = "public.tiff";

/// The forms that are kept, by the names macOS has for them.
const FORMS: [&str; 5] = [
    PNG,
    "public.jpeg",
    "public.heic",
    "com.compuserve.gif",
    TIFF,
];

/// What a file that holds an image in one of them is named, the last part of
/// it.
const EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "heic", "gif", "tif", "tiff"];

/// The longer side of the smaller image, in pixels: twice that of the preview.
pub const SMALL: u32 = 900;

/// An image as it was copied.
#[derive(Clone, PartialEq)]
pub struct Image {
    pub about: About,
    pub data: Vec<u8>,
}

/// Without the data, so that what was copied never gets into the record.
impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} ({} bytes)", self.about, self.data.len())
    }
}

/// What the data of an image says about it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct About {
    /// One of [`FORMS`], whatever the app called it.
    pub form: String,
    /// In pixels, as it is shown: a photo can be stored on its side.
    pub width: u32,
    pub height: u32,
}

/// What macOS does with images.
pub trait Images {
    /// None when it is no image macOS can read, or not all of one.
    fn about(&self, data: &[u8]) -> Option<About>;
    /// The image as a PNG whose longer side is `side` at most.
    fn small(&self, data: &[u8], side: u32) -> Option<Vec<u8>>;
    /// The TIFF as a PNG that shows the same, or None when a PNG cannot.
    fn png(&self, tiff: &[u8]) -> Option<Vec<u8>>;
}

/// The form to read an image in, of those an app gave, the best first. macOS
/// and many apps add a TIFF, which holds nothing the others do not.
pub fn best(forms: &[String]) -> Option<&String> {
    let is_image = |form: &&String| FORMS.contains(&form.as_str());
    forms
        .iter()
        .filter(is_image)
        .find(|form| *form != TIFF)
        .or_else(|| forms.iter().find(is_image))
}

/// Reads the image in the data, when it is one that is kept.
pub fn read(images: &impl Images, data: Vec<u8>) -> Option<Image> {
    let about = images.about(&data)?;
    FORMS
        .contains(&about.form.as_str())
        .then_some(Image { about, data })
}

/// Whether a file with that name is to be looked into for an image.
pub fn is_named_as_one(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// Knows images that are written as "public.png 100x50 what it shows".
    pub struct Fake;

    pub fn image(form: &str, width: u32, height: u32, shows: &str) -> Image {
        Image {
            about: About {
                form: form.to_owned(),
                width,
                height,
            },
            data: format!("{form} {width}x{height} {shows}").into_bytes(),
        }
    }

    /// What a TIFF shows that cannot be a PNG.
    pub const CMYK: &str = "cmyk";

    fn parts(data: &[u8]) -> Option<(&str, u32, u32, &str)> {
        let mut parts = std::str::from_utf8(data).ok()?.splitn(3, ' ');
        let form = parts.next()?;
        let (width, height) = parts.next()?.split_once('x')?;
        Some((
            form,
            width.parse().ok()?,
            height.parse().ok()?,
            parts.next()?,
        ))
    }

    impl Images for Fake {
        fn about(&self, data: &[u8]) -> Option<About> {
            let (form, width, height, _) = parts(data)?;
            Some(About {
                form: form.to_owned(),
                width,
                height,
            })
        }

        fn small(&self, data: &[u8], side: u32) -> Option<Vec<u8>> {
            let (_, width, height, shows) = parts(data)?;
            let longer = width.max(height).max(side);
            Some(image(PNG, width * side / longer, height * side / longer, shows).data)
        }

        fn png(&self, tiff: &[u8]) -> Option<Vec<u8>> {
            let (_, width, height, shows) = parts(tiff)?;
            (shows != CMYK).then(|| image(PNG, width, height, shows).data)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{Fake, image};
    use super::*;

    #[test]
    fn keeps_an_image_in_a_form_that_is_kept_as_it_is() {
        for form in FORMS {
            let image = image(form, 3, 2, "a cat");
            assert_eq!(read(&Fake, image.data.clone()), Some(image));
        }
        for data in ["org.webmproject.webp 3x2 a cat", "public.png", ""] {
            assert_eq!(read(&Fake, data.into()), None, "{data}");
        }
    }

    #[test]
    fn looks_only_into_files_that_are_named_as_images() {
        for name in ["IMG_0001.HEIC", "a.jpg", "a.b.png"] {
            assert!(is_named_as_one(name.as_ref()), "{name}");
        }
        for name in ["a.pdf", "png", "a.png.zip", ".png"] {
            assert!(!is_named_as_one(name.as_ref()), "{name}");
        }
    }

    #[test]
    fn says_nothing_of_what_an_image_shows_when_it_is_recorded() {
        let image = format!("{:?}", image(PNG, 3, 2, "a secret"));
        assert!(!image.contains("secret"), "{image}");
        assert!(image.contains("3") && image.contains("23 bytes"), "{image}");
    }
}
