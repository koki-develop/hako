//! The lines of Claude Code, both the ones it says while it works and the ones
//! it keeps a conversation in. They have the same things under other names. The
//! documentation leaves the kept ones open to change with each version, and Hako
//! has one version alone (`claude_code.rs`).
//!
//! They are read into structs that name only what is looked at, and what differs
//! from tool to tool is read once the tool is known. A line can have half an
//! emoji anywhere, where Claude Code cut a text: read this way, one in what is
//! not looked at does no harm, and one in a [`Text`] becomes a U+FFFD.

use std::fmt;

use serde::de::{DeserializeOwned, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;

type Raw = Option<Box<RawValue>>;

#[derive(Debug, Deserialize)]
pub struct Kind {
    pub r#type: String,
    pub subtype: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Line {
    pub uuid: Option<String>,
    /// When it happened. What is said has none when Claude Code took it together
    /// with what was said next.
    pub timestamp: Option<String>,

    /// Of the work of another agent, that Claude started.
    #[serde(rename = "isSidechain", default)]
    pub sidechain: bool,
    pub parent_tool_use_id: Option<String>,
    /// Said by Claude Code itself, for Claude alone.
    #[serde(rename = "isMeta", alias = "isSynthetic", default)]
    pub meta: bool,
    #[serde(rename = "isCompactSummary", default)]
    pub summary: bool,
    pub origin: Option<Origin>,

    pub message: Option<Message>,
    /// What a command of Claude Code itself printed, as it is kept.
    pub content: Option<Content>,
    /// The command of Claude Code that this came of, as it is said.
    #[serde(rename = "local_command_run")]
    pub command: Option<serde::de::IgnoredAny>,
    pub event: Option<Event>,

    #[serde(alias = "isApiErrorMessage", default)]
    pub is_api_error_message: bool,
    pub error: Option<String>,
    #[serde(alias = "apiError")]
    pub api_error: Option<String>,

    /// What a tool gave back, for programs.
    #[serde(alias = "toolUseResult")]
    pub tool_use_result: Raw,
    #[serde(rename = "toolDenialKind")]
    pub denial: Option<String>,
    #[serde(rename = "toolCallEnded")]
    pub ended: Option<String>,
    #[serde(rename = "permissionDecision")]
    pub decision: Option<Decision>,
    pub tool_result_meta: Option<Vec<ResultMeta>>,

    /// The ones said just before that are in this one too.
    #[serde(rename = "mergedSendUuids", default)]
    pub merged: Vec<String>,
    pub operation: Option<String>,
    pub attachment: Option<Attachment>,
}

#[derive(Debug, Deserialize)]
pub struct Origin {
    pub kind: String,
}

#[derive(Debug, Deserialize)]
pub struct Message {
    pub model: Option<String>,
    pub content: Content,
}

/// What was said while Claude was in the middle of an answer, as it is kept.
#[derive(Debug, Deserialize)]
pub struct Attachment {
    pub r#type: String,
    pub prompt: Option<Content>,
    pub source_uuid: Option<String>,
    pub origin: Option<Origin>,
    #[serde(rename = "commandMode")]
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Decision {
    pub source: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ResultMeta {
    pub id: String,
    pub non_execution_kind: Option<String>,
    pub call_ended: Option<String>,
    pub permission_decision: Option<Decision>,
}

/// A piece of what Claude is writing.
#[derive(Debug, Deserialize)]
pub struct Event {
    pub r#type: String,
    pub delta: Option<Delta>,
}

#[derive(Debug, Deserialize)]
pub struct Delta {
    pub r#type: Option<String>,
    pub text: Option<Text>,
}

#[derive(Debug, Deserialize)]
pub struct Block {
    pub r#type: String,
    pub text: Option<Text>,
    pub id: Option<String>,
    pub name: Option<String>,
    pub input: Raw,
    pub tool_use_id: Option<String>,
    pub content: Option<Content>,
    #[serde(default)]
    pub is_error: bool,
}

/// A text, or what makes one up.
#[derive(Debug)]
pub enum Content {
    Text(String),
    Blocks(Vec<Block>),
}

impl Content {
    /// The text in it, without what is none.
    pub fn text(&self) -> String {
        match self {
            Content::Text(text) => text.clone(),
            Content::Blocks(blocks) => blocks
                .iter()
                .filter_map(|block| block.text.as_ref())
                .map(|text| text.0.as_str())
                .collect(),
        }
    }
}

// One that tries either would take in all of it first, half an emoji too.
impl<'de> Deserialize<'de> for Content {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Content, D::Error> {
        let raw = Box::<RawValue>::deserialize(from)?;
        if raw.get().starts_with('"') {
            serde_json::from_str(raw.get()).map(|Text(text)| Content::Text(text))
        } else {
            serde_json::from_str(raw.get()).map(Content::Blocks)
        }
        .map_err(serde::de::Error::custom)
    }
}

/// A text that may have half an emoji.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Text(pub String);

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Text, D::Error> {
        struct Bytes;

        impl Visitor<'_> for Bytes {
            type Value = Text;

            fn expecting(&self, to: &mut fmt::Formatter) -> fmt::Result {
                to.write_str("a text")
            }

            fn visit_bytes<E>(self, bytes: &[u8]) -> Result<Text, E> {
                // Half an emoji is three bytes that are none of UTF-8.
                let text = String::from_utf8_lossy(bytes);
                Ok(Text(text.replace("\u{fffd}\u{fffd}\u{fffd}", "\u{fffd}")))
            }
        }

        // serde_json refuses half an emoji in a string, and gives it as bytes.
        from.deserialize_bytes(Bytes)
    }
}

/// Reads what differs from tool to tool. Nothing, when it is not as expected.
pub fn read<T: DeserializeOwned>(raw: &Raw) -> Option<T> {
    serde_json::from_str(raw.as_ref()?.get()).ok()
}
