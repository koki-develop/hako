//! What the user says, which is in parts, as not all of it is text. Claude Code gets the
//! images apart from the text, and keeps nothing else that it is given with them. So the
//! text has a name for each, in the place where the user put it: Claude knows it from
//! that also when Claude Code moves the images behind the text, as it does with what it
//! reads between two steps, and the parts are made of it again. No Tauri types.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Part {
    Text(String),
    /// A command or skill by its name, such as `/context`.
    Command(String),
    Image(Image),
    File(File),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Image {
    /// What `picture.rs` knows it by.
    pub id: String,
    /// The file that it is from, if it is from one.
    pub path: Option<String>,
    /// In pixels.
    pub width: u32,
    pub height: u32,
}

/// A file that is no image, or a folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct File {
    /// The one of a folder ends with a slash.
    pub path: String,
}

impl From<&str> for Part {
    fn from(text: &str) -> Part {
        Part::Text(text.into())
    }
}

/// An image in what Claude Code is given.
enum Piece<'a> {
    Text(String),
    Image(&'a Image),
}

/// What Claude Code is given. `read` gives the form and the data in base64 of the image
/// with an ID.
pub fn content(parts: &[Part], read: impl Fn(&str) -> Option<(&'static str, String)>) -> Value {
    let pieces = pieces(parts);
    if let [Piece::Text(text)] = &pieces[..] {
        return json!(text);
    }
    let blocks = pieces.into_iter().filter_map(|piece| match piece {
        Piece::Text(text) => Some(json!({"type": "text", "text": text})),
        Piece::Image(Image { id, .. }) => {
            let (form, data) = read(id)?;
            let source = json!({"type": "base64", "media_type": form, "data": data});
            Some(json!({"type": "image", "source": source}))
        }
    });
    blocks.collect()
}

/// The text of it, with a name for each image.
pub fn text(parts: &[Part]) -> String {
    let pieces = pieces(parts).into_iter().filter_map(|piece| match piece {
        Piece::Text(text) => Some(text),
        Piece::Image(_) => None,
    });
    pieces.collect()
}

fn pieces(parts: &[Part]) -> Vec<Piece<'_>> {
    // Claude Code takes the last text for a command when it starts with a slash. So one
    // that is a command is in one piece, behind the images.
    let is_command = matches!(parts.first(), Some(Part::Text(text)) if text.starts_with('/'));
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut unnamed = 0;
    for part in parts {
        match part {
            Part::Text(more) | Part::Command(more) => {
                // It would be one here too, in the middle of what the user says.
                if more.starts_with('/') && text.is_empty() && !pieces.is_empty() {
                    text.push(' ');
                }
                text.push_str(more);
            }
            Part::File(File { path }) => {
                // Claude Code finds no file right after a letter.
                if text.ends_with(|before: char| !before.is_whitespace()) {
                    text.push(' ');
                }
                // It finds none with one of these in its path either.
                if path.contains(['"', '#']) {
                    text.push_str(&format!("[ファイル: {}]", json!(path)));
                } else {
                    text.push_str(&format!("@\"{path}\""));
                }
            }
            Part::Image(image) => {
                // The name would be a part of that of the command.
                if is_command && !text.contains(char::is_whitespace) {
                    text.push(' ');
                }
                if let Some(path) = &image.path {
                    text.push_str(&format!("[画像: {}]", json!(path)));
                } else {
                    unnamed += 1;
                    text.push_str(&format!("[画像{unnamed}]"));
                }
                if !is_command {
                    pieces.push(Piece::Text(std::mem::take(&mut text)));
                }
                pieces.push(Piece::Image(image));
            }
        }
    }
    if !text.is_empty() {
        pieces.push(Piece::Text(text));
    }
    pieces
}

/// The parts of a text of the user, which has a name for each of the images.
pub fn parts(text: &str, images: Vec<Image>) -> Vec<Part> {
    let mut images = images.into_iter();
    let mut parts = Vec::new();
    let mut plain = 0;
    let mut at = 0;
    while let Some(next) = text[at..].find(['[', '@']) {
        let start = at + next;
        let Some((part, length)) = named(&text[start..], &mut images) else {
            at = start + 1;
            continue;
        };
        if plain < start {
            parts.push(text[plain..start].into());
        }
        parts.push(part);
        at = start + length;
        plain = at;
    }
    if plain < text.len() {
        parts.push(text[plain..].into());
    }
    parts.extend(images.map(Part::Image));
    parts
}

/// What `text` starts with, if that is the name of something, and how long the name is.
fn named(text: &str, images: &mut impl Iterator<Item = Image>) -> Option<(Part, usize)> {
    let length = |rest: &str| text.len() - rest.len();
    if let Some(rest) = text.strip_prefix("@\"/") {
        let end = rest.find('"')?;
        let path = format!("/{}", &rest[..end]);
        return Some((Part::File(File { path }), length(&rest[end + 1..])));
    }
    if let Some(rest) = text.strip_prefix("[ファイル: ") {
        let (path, rest) = path(rest)?;
        return Some((Part::File(File { path }), length(rest)));
    }
    let rest = text.strip_prefix("[画像")?;
    let (path, rest) = match rest.strip_prefix(": ") {
        Some(rest) => path(rest).map(|(path, rest)| (Some(path), rest))?,
        None => {
            let after = rest.trim_start_matches(|char: char| char.is_ascii_digit());
            (None, after.strip_prefix(']').filter(|_| after != rest)?)
        }
    };
    let image = images.next()?;
    Some((Part::Image(Image { path, ..image }), length(rest)))
}

/// A path that starts what is left of a name, and what comes after the name.
fn path(text: &str) -> Option<(String, &str)> {
    let mut read = serde_json::Deserializer::from_str(text).into_iter::<String>();
    let path = read.next()?.ok()?;
    let rest = text[read.byte_offset()..].strip_prefix(']')?;
    Some((path, rest))
}

/// The same as the user typed it, with a command as text again.
pub fn typed(parts: &[Part]) -> Vec<Part> {
    let [Part::Command(name), arguments @ ..] = parts else {
        return parts.to_vec();
    };
    match arguments {
        [] => vec![Part::Text(name.clone())],
        [Part::Text(text), more @ ..] => {
            [&[Part::Text(format!("{name} {text}"))][..], more].concat()
        }
        _ => [&[Part::Text(format!("{name} "))][..], arguments].concat(),
    }
}

/// All of them as one, each on a line of its own.
pub fn joined(all: Vec<Vec<Part>>) -> Vec<Part> {
    let mut joined: Vec<Part> = Vec::new();
    for (at, parts) in all.into_iter().enumerate() {
        let line_break = (at > 0).then(|| Part::Text("\n".into()));
        for part in line_break.into_iter().chain(parts) {
            match (joined.last_mut(), part) {
                (Some(Part::Text(text)), Part::Text(more)) => text.push_str(&more),
                (_, part) => joined.push(part),
            }
        }
    }
    joined
}

#[cfg(test)]
pub mod testing {
    use super::*;

    pub fn image(id: &str, path: Option<&str>) -> Part {
        Part::Image(Image {
            id: id.into(),
            path: path.map(String::from),
            width: 30,
            height: 20,
        })
    }

    pub fn file(path: &str) -> Part {
        Part::File(File { path: path.into() })
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{file, image};
    use super::*;

    /// What Claude Code gets, with each image as its ID.
    fn given(parts: &[Part]) -> Value {
        let content = content(parts, |id| Some(("image/png", id.into())));
        match content {
            Value::Array(blocks) => blocks
                .iter()
                .map(|block| match &block["source"]["data"] {
                    Value::Null => block["text"].clone(),
                    id => json!({ "image": id }),
                })
                .collect(),
            text => text,
        }
    }

    fn images(parts: &[Part]) -> Vec<Image> {
        let images = parts.iter().filter_map(|part| match part {
            Part::Image(image) => Some(Image {
                path: None,
                ..image.clone()
            }),
            _ => None,
        });
        images.collect()
    }

    #[test]
    fn claude_code_gets_each_thing_where_the_user_put_it() {
        let cases = [
            (vec!["a".into()], json!("a")),
            (
                vec![
                    "一覧、".into(),
                    image("1", None),
                    " は下が切れてる。".into(),
                    image("2", Some("/a b/ui [1].png")),
                    image("3", None),
                ],
                json!([
                    "一覧、[画像1]",
                    { "image": "1" },
                    " は下が切れてる。[画像: \"/a b/ui [1].png\"]",
                    { "image": "2" },
                    "[画像2]",
                    { "image": "3" },
                ]),
            ),
            (
                vec!["ログは ".into(), file("/a b/hako.log"), "にある".into()],
                json!("ログは @\"/a b/hako.log\"にある"),
            ),
            // Claude Code would not find these otherwise.
            (
                vec!["ログ".into(), file("/a/"), file("/b.log")],
                json!("ログ @\"/a/\" @\"/b.log\""),
            ),
            (
                vec![file("/a/C#.txt"), file("/a/\"b\".txt")],
                json!("[ファイル: \"/a/C#.txt\"] [ファイル: \"/a/\\\"b\\\".txt\"]"),
            ),
            (
                vec![image("1", None), file("/a.log")],
                json!(["[画像1]", { "image": "1" }, "@\"/a.log\""]),
            ),
        ];
        for (parts, expected) in cases {
            assert_eq!(given(&parts), expected);
        }
    }

    #[test]
    fn only_what_starts_with_a_slash_is_a_command() {
        let command = [
            "/release-note 0.6.0 ".into(),
            image("1", None),
            file("/a.log"),
            image("2", None),
        ];
        assert_eq!(
            given(&command),
            json!([
                { "image": "1" },
                { "image": "2" },
                "/release-note 0.6.0 [画像1] @\"/a.log\"[画像2]",
            ])
        );
        assert_eq!(
            given(&["/look".into(), image("1", None)]),
            json!([{ "image": "1" }, "/look [画像1]"])
        );
        assert_eq!(
            given(&[image("1", None), "/compact".into()]),
            json!(["[画像1]", { "image": "1" }, " /compact"])
        );
    }

    #[test]
    fn an_image_that_is_gone_leaves_its_name() {
        let parts = ["a ".into(), image("1", None)];
        assert_eq!(
            content(&parts, |_| None),
            json!([{ "type": "text", "text": "a [画像1]" }])
        );
    }

    #[test]
    fn the_text_gives_the_same_parts_again() {
        for parts in [
            vec!["a\n\n@b [c] [画像] [画像1 @\"d\"".into()],
            vec![
                image("1", Some("/a/\"b\" ]\\.png")),
                " と ".into(),
                image("2", None),
                " ".into(),
                file("/日本 語/"),
                " ".into(),
                file("/C#.txt"),
                "。".into(),
            ],
            vec!["/a ".into(), image("1", None), image("2", None)],
        ] {
            assert_eq!(super::parts(&text(&parts), images(&parts)), parts);
        }
        // The user typed it, and there is no such image.
        assert_eq!(super::parts("[画像1]", Vec::new()), ["[画像1]".into()]);
        // Claude Code has one that has no name.
        assert_eq!(
            super::parts("a", images(&[image("1", None)])),
            ["a".into(), image("1", None)]
        );
    }

    #[test]
    fn a_command_is_text_again_as_the_user_typed_it() {
        let command = Part::Command("/look".into());
        let (a, b) = (image("a", None), image("b", None));
        for (parts, expected) in [
            (vec![command.clone()], vec![Part::from("/look")]),
            (
                vec![command.clone(), "at".into(), a.clone(), "\n".into()],
                vec!["/look at".into(), a.clone(), "\n".into()],
            ),
            (vec![command, a.clone()], vec!["/look ".into(), a]),
            (vec![b.clone(), "/no".into()], vec![b, "/no".into()]),
        ] {
            assert_eq!(typed(&parts), expected);
        }
    }

    #[test]
    fn joins_what_goes_back_to_the_user() {
        let all = vec![
            vec!["a".into()],
            vec![image("1", None)],
            vec!["b".into(), file("/c")],
        ];
        assert_eq!(
            joined(all),
            ["a\n".into(), image("1", None), "\nb".into(), file("/c")]
        );
    }
}
