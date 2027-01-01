//! What a copy is kept as: text, images or files. An app gives what it copies
//! in several forms at once, such as an image with the place of its file, so
//! what is there says it only in the order it is asked for here. No Tauri types.

use super::read::{FILE, FROM_ANOTHER_DEVICE};
use crate::support::clipboard::TEXT;
use crate::support::clipboard::image;

/// The Finder marks the files it copies with this. It is listed for the
/// clipboard as a whole, and for none of its items. On some Macs, the Finder
/// gives the icon of the file as an image as well.
pub const OF_THE_FINDER: &str = "com.apple.finder.noderef";

/// What the forms of a copy say it is.
#[derive(Debug, PartialEq)]
pub enum LooksLike {
    /// Its images are left out, as those of cells that were copied.
    Text,
    /// What [`LooksLike::Text`] is when it says something, and else what is inside.
    TextUnlessBlank(Box<LooksLike>),
    /// The form each item is to be read in.
    Images(Vec<String>),
    /// Files on this Mac.
    Files,
    /// Files that came from another device. An iPhone copies an image as one, so
    /// what is in them says what they are.
    FilesOfAnotherDevice,
    /// Nothing Hako keeps, or things of different kinds: pasting only some of
    /// them would leave out the others silently.
    Other,
}

/// `items` has the forms of each item, the best first, and `all` those of the
/// clipboard as a whole.
pub fn of(items: &[Vec<String>], all: &[String]) -> LooksLike {
    let any = |form: &str| items.iter().flatten().any(|name| name == form);
    let has_a_file = |forms: &Vec<String>| forms.iter().any(|name| name == FILE);
    let all_are_files = items.iter().all(has_a_file);
    let files = |files| {
        if all_are_files {
            files
        } else {
            LooksLike::Other
        }
    };
    let from_another_device = any(FROM_ANOTHER_DEVICE);
    if !from_another_device && all.iter().any(|name| name == OF_THE_FINDER) {
        return files(LooksLike::Files);
    }
    if any(FILE) {
        return if from_another_device {
            files(LooksLike::FilesOfAnotherDevice)
        } else {
            images(items).unwrap_or_else(|| files(LooksLike::Files))
        };
    }
    match (any(TEXT), images(items)) {
        (true, None) => LooksLike::Text,
        (true, Some(images)) => LooksLike::TextUnlessBlank(Box::new(images)),
        (false, Some(images)) => images,
        (false, None) => LooksLike::Other,
    }
}

/// None when there is no image at all.
fn images(items: &[Vec<String>]) -> Option<LooksLike> {
    let forms: Vec<Option<&String>> = items.iter().map(|forms| image::best(forms)).collect();
    if forms.iter().all(Option::is_none) {
        return None;
    }
    let all: Option<Vec<String>> = forms.into_iter().map(Option::<&String>::cloned).collect();
    Some(all.map_or(LooksLike::Other, LooksLike::Images))
}

/// Whether the text says nothing. An app puts U+FFFC in the place of an image
/// that is in its text.
pub fn is_blank(text: &[u8]) -> bool {
    String::from_utf8_lossy(text)
        .chars()
        .all(|character| character.is_whitespace() || character == '\u{fffc}')
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &str = "public.png";
    const JPEG: &str = "public.jpeg";
    const TIFF: &str = "public.tiff";
    const HTML: &str = "public.html";

    fn owned(forms: &[&str]) -> Vec<String> {
        forms.iter().map(|form| (*form).to_owned()).collect()
    }

    fn kind(items: &[&[&str]]) -> LooksLike {
        let items: Vec<_> = items.iter().map(|forms| owned(forms)).collect();
        of(&items, &items.concat())
    }

    fn images(forms: &[&str]) -> LooksLike {
        LooksLike::Images(owned(forms))
    }

    #[test]
    fn an_image_is_read_in_the_first_form_the_app_gave_but_tiff() {
        for (forms, best) in [
            (vec![PNG], PNG),
            (vec![PNG, TIFF], PNG),
            // Apps that hold a picture in memory give the TIFF first.
            (vec![TIFF, PNG], PNG),
            (vec![JPEG, PNG, TIFF], JPEG),
            (vec!["public.heic", TIFF], "public.heic"),
            (vec!["com.compuserve.gif", TIFF], "com.compuserve.gif"),
            (vec![TIFF], TIFF),
            // Chrome.
            (vec![PNG, HTML], PNG),
        ] {
            assert_eq!(kind(&[&forms]), images(&[best]), "{forms:?}");
        }
    }

    #[test]
    fn an_image_with_the_place_of_its_file_is_an_image() {
        assert_eq!(kind(&[&[FILE, PNG, TEXT]]), images(&[PNG]));
        assert_eq!(kind(&[&[JPEG, TIFF, FILE]]), images(&[JPEG]));
    }

    #[test]
    fn images_copied_at_once_are_each_read_in_a_form_of_their_own() {
        assert_eq!(
            kind(&[&[PNG, TIFF], &[TIFF], &[JPEG]]),
            images(&[PNG, TIFF, JPEG])
        );
    }

    #[test]
    fn what_the_finder_copied_is_a_file_even_with_an_icon() {
        for icon in [&[][..], &[TIFF, PNG]] {
            let forms = [&[FILE, TEXT], icon].concat();
            let items = [owned(&forms)];
            let all = [owned(&forms), owned(&[OF_THE_FINDER])].concat();
            assert_eq!(of(&items, &all), LooksLike::Files, "{forms:?}");
        }
    }

    #[test]
    fn a_file_without_an_image_is_a_file() {
        assert_eq!(kind(&[&[FILE]]), LooksLike::Files);
        assert_eq!(kind(&[&[FILE, TEXT], &[FILE, TEXT]]), LooksLike::Files);
    }

    #[test]
    fn what_is_in_a_file_of_another_device_tells_what_it_is() {
        // Another Mac's Finder sends its mark and the icon along.
        let forms = owned(&[FILE, TIFF, FROM_ANOTHER_DEVICE]);
        let all = [forms.clone(), owned(&[OF_THE_FINDER])].concat();
        assert_eq!(of(&[forms], &all), LooksLike::FilesOfAnotherDevice);
    }

    #[test]
    fn an_image_of_another_device_is_an_image() {
        assert_eq!(kind(&[&[PNG, FROM_ANOTHER_DEVICE]]), images(&[PNG]));
    }

    #[test]
    fn text_with_an_image_is_text_unless_it_is_blank() {
        // The cells of a table, with a picture of them.
        assert_eq!(
            kind(&[&[TEXT, HTML, PNG, TIFF]]),
            LooksLike::TextUnlessBlank(Box::new(images(&[PNG])))
        );
        assert_eq!(kind(&[&[TEXT, HTML]]), LooksLike::Text);
        for blank in ["", " \n\t", "\u{fffc}", "\u{fffc}\n", "　"] {
            assert!(is_blank(blank.as_bytes()), "{blank:?}");
        }
        for text in ["a", "\u{fffc}a", "0"] {
            assert!(!is_blank(text.as_bytes()), "{text:?}");
        }
    }

    #[test]
    fn things_of_different_kinds_are_not_kept() {
        assert_eq!(kind(&[&[PNG], &[FILE]]), LooksLike::Other);
        assert_eq!(kind(&[&[PNG], &[HTML]]), LooksLike::Other);
        assert_eq!(kind(&[&[HTML]]), LooksLike::Other);
        assert_eq!(kind(&[&["public.url"]]), LooksLike::Other);
        assert_eq!(kind(&[&[FILE], &[TEXT]]), LooksLike::Other);
        let other_device: &[&str] = &[FILE, FROM_ANOTHER_DEVICE];
        assert_eq!(kind(&[other_device, &[TEXT]]), LooksLike::Other);
        // The Finder's mark without a file.
        let all = owned(&[OF_THE_FINDER]);
        assert_eq!(of(std::slice::from_ref(&all), &all), LooksLike::Other);
    }
}
