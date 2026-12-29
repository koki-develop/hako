//! What makes two clips the same.

use ring::digest;

use super::Kind;
use crate::features::clipboard::image::Image;
use crate::features::clipboard::message::Content;
use crate::features::clipboard::read;

/// Tells whether two clips are the same: it is, when all that counts for that
/// is. What counts is for each kind to say, but what is not seen never does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Digest(pub(super) [u8; 32]);

impl Digest {
    pub fn of<'a>(kind: Kind, contents: impl IntoIterator<Item = &'a Content>) -> Digest {
        Digest::of_parts(
            kind,
            contents
                .into_iter()
                .filter(is_seen)
                .map(|content| (content.item, content.form.as_str(), content.data.as_slice())),
        )
    }

    /// Of images, before any is converted.
    pub fn of_images(images: &[Image]) -> Digest {
        Digest::of_parts(
            Kind::Image,
            images
                .iter()
                .enumerate()
                .map(|(item, image)| (item, image.about.form.as_str(), image.data.as_slice())),
        )
    }

    /// Of files that are where these say, whichever bookmarks they have.
    pub fn of_files(identity: &[String]) -> Digest {
        Digest::of_parts(
            Kind::Files,
            identity
                .iter()
                .enumerate()
                .map(|(item, place)| (item, read::FILE, place.as_bytes())),
        )
    }

    fn of_parts<'a>(
        kind: Kind,
        parts: impl IntoIterator<Item = (usize, &'a str, &'a [u8])>,
    ) -> Digest {
        let mut context = digest::Context::new(&digest::SHA256);
        // With the length of each part, or two could run into each other.
        let mut add = |part: &[u8]| {
            context.update(&(part.len() as u64).to_le_bytes());
            context.update(part);
        };
        add(kind.name().as_bytes());
        // The order they were read in differs from time to time.
        let mut parts: Vec<_> = parts.into_iter().collect();
        parts.sort_by_key(|(item, form, _)| (*item, *form));
        for (item, form, data) in parts {
            add(&item.to_le_bytes());
            add(form.as_bytes());
            add(data);
        }
        let mut digest = [0; 32];
        digest.copy_from_slice(context.finish().as_ref());
        Digest(digest)
    }
}

/// What a web app copies for itself is not: two copies that differ in nothing
/// else would look like the same one twice.
pub(super) fn is_seen(content: &&Content) -> bool {
    !read::OF_WEB_APPS.contains(&content.form.as_str())
}
