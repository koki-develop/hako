//! What this macOS can draw of the emoji: an older one does not know the newest.

#[cfg(target_os = "macos")]
mod imp {
    use std::ptr::null_mut;

    use objc2_core_foundation::{
        CFAttributedString, CFDictionary, CFRange, CFRetained, CFString, CFType,
    };
    use objc2_core_text::{CTFont, CTLine, kCTFontAttributeName};

    const FONT: &str = "Apple Color Emoji";
    /// The same font, as macOS names the one it takes for a text.
    const DRAWS: &str = "AppleColorEmoji";
    /// Any size does, as the widths are compared.
    const SIZE: f64 = 32.0;
    /// Every macOS has it.
    const KNOWN: &str = "😀";

    pub struct Drawing {
        font: CFRetained<CTFont>,
        width: f64,
    }

    impl Drawing {
        pub fn new() -> Drawing {
            // SAFETY: no matrix is the one that changes nothing.
            let font =
                unsafe { CTFont::with_name(&CFString::from_str(FONT), SIZE, std::ptr::null()) };
            let width = width(&font, KNOWN);
            Drawing { font, width }
        }

        /// Whether it is drawn as one emoji. One that macOS does not know is drawn with
        /// another font, and one made of several that it does not know together is drawn as
        /// those, next to each other.
        pub fn draws(&self, emoji: &str) -> bool {
            let text = CFString::from_str(emoji);
            let whole = CFRange::new(0, text.length());
            // SAFETY: the range is that of the text.
            let drawn_with = unsafe { self.font.for_string(&text, whole) };
            // SAFETY: the font is a valid one.
            let name = unsafe { drawn_with.post_script_name() }.to_string();
            name.trim_start_matches('.').starts_with(DRAWS)
                && width(&self.font, emoji) < self.width * 1.5
        }
    }

    fn width(font: &CTFont, text: &str) -> f64 {
        // SAFETY: the key is a constant of Core Text.
        let key = unsafe { kCTFontAttributeName };
        let attributes = CFDictionary::<CFString, CFType>::from_slices(&[key], &[font.as_ref()]);
        // SAFETY: a font is what the attribute takes.
        let text = unsafe {
            CFAttributedString::new(
                None,
                Some(&CFString::from_str(text)),
                Some(attributes.as_ref()),
            )
        };
        let Some(text) = text else { return 0.0 };
        // SAFETY: the text is a valid one, and nothing else is asked for than the width.
        unsafe {
            CTLine::with_attributed_string(&text).typographic_bounds(
                null_mut(),
                null_mut(),
                null_mut(),
            )
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    pub struct Drawing;

    impl Drawing {
        pub fn new() -> Drawing {
            Drawing
        }

        pub fn draws(&self, _emoji: &str) -> bool {
            true
        }
    }
}

pub use imp::Drawing;

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::features::emoji::data::{Emoji, Newer, tests::all};
    use crate::features::emoji::tone::Tone;

    #[test]
    fn draws_those_it_has_had_for_years() {
        let drawing = Drawing::new();
        for emoji in [
            "😀",
            "❤️",
            "👍🏽",
            "🇯🇵",
            "1️⃣",
            "👨‍👩‍👧‍👦",
            "🏴‍☠️",
            "🏳️‍🌈",
            "👩🏽‍💻",
            "🏴󠁧󠁢󠁥󠁮󠁧󠁿",
            "🫠",
        ] {
            assert!(drawing.draws(emoji), "{emoji}");
        }
    }

    #[test]
    fn does_not_draw_what_there_is_none_of() {
        let drawing = Drawing::new();
        // A cat and a dog that are joined, a country there is none of, a letter.
        for emoji in ["🐱\u{200d}🐶", "🇽🇽", "あ", "\u{1fbff}"] {
            assert!(!drawing.draws(emoji), "{emoji}");
        }
    }

    /// The newest macOS may miss those of a Unicode that came out since.
    #[test]
    fn draws_nearly_all_that_come_with_hako() {
        let drawing = Drawing::new();
        let all = all();
        let emoji: Vec<_> = all.iter().filter(|emoji| !emoji.is_symbol()).collect();
        let missing: Vec<_> = emoji
            .iter()
            .filter(|emoji| !drawing.draws(&emoji.text))
            .map(|emoji| &emoji.name)
            .collect();
        assert!(missing.len() * 20 < emoji.len(), "{missing:?}");
        let toned = |emoji: &&&Emoji| !drawing.draws(emoji.with(Tone::Medium));
        let untoned: Vec<_> = emoji.iter().filter(toned).map(|one| &one.name).collect();
        assert!(untoned.len() * 20 < emoji.len(), "{untoned:?}");
    }

    /// They show without a look at whether they are drawn.
    #[test]
    fn draws_each_that_is_not_marked_as_newer() {
        let drawing = Drawing::new();
        let all = all();
        for emoji in all.iter().filter(|emoji| !emoji.is_symbol()) {
            if emoji.newer != Some(Newer::Itself) {
                assert!(drawing.draws(&emoji.text), "{}", emoji.name);
            }
            if emoji.newer.is_none() {
                assert!(drawing.draws(emoji.with(Tone::Medium)), "{}", emoji.name);
            }
        }
    }

    /// None of them is looked at before it shows.
    #[test]
    fn each_symbol_is_in_some_font() {
        use objc2_core_foundation::{CFRange, CFString};
        use objc2_core_text::CTFont;

        let name = CFString::from_str("Helvetica");
        // SAFETY: no matrix is the one that changes nothing.
        let font = unsafe { CTFont::with_name(&name, 32.0, std::ptr::null()) };
        for symbol in all().iter().filter(|emoji| emoji.is_symbol()) {
            let text = CFString::from_str(&symbol.text);
            // SAFETY: the range is that of the text, and the font a valid one.
            let drawn_with = unsafe {
                font.for_string(&text, CFRange::new(0, text.length()))
                    .post_script_name()
            };
            let drawn_with = drawn_with.to_string();
            assert!(!drawn_with.contains("LastResort"), "{}", symbol.name);
        }
    }
}
