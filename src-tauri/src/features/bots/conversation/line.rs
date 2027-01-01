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

use serde::de::{DeserializeOwned, IgnoredAny, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;

pub type Raw = Option<Box<RawValue>>;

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

    /// Of the work of another agent, that Claude or a skill of the user started.
    #[serde(rename = "isSidechain", default)]
    pub sidechain: bool,
    pub parent_tool_use_id: Option<String>,
    /// Said by Claude Code itself, for Claude alone.
    #[serde(rename = "isMeta", alias = "isSynthetic", default)]
    pub meta: bool,
    /// It goes to Claude with the line before.
    #[serde(rename = "turnCompanion", default)]
    pub companion: bool,
    #[serde(rename = "isCompactSummary", default)]
    pub summary: bool,
    /// It has the form of a command, but notes down that a program changed the
    /// model. The user typed none.
    #[serde(rename = "noCommandRan", default)]
    pub no_command_ran: bool,
    pub origin: Option<Origin>,
    /// Of what is kept: what is said to Claude in one turn has the same.
    #[serde(rename = "promptId")]
    pub prompt: Option<String>,

    pub message: Option<Message>,
    /// What a command of Claude Code itself printed, as it is kept.
    pub content: Option<Content>,
    /// The command of Claude Code that this came of.
    #[serde(rename = "local_command_run", alias = "commandRun")]
    pub command: Option<Run>,
    /// How it ended when it did not go well. Alone when there is no such command here.
    #[serde(rename = "local_command_outcome", alias = "commandOutcome")]
    pub outcome: Option<IgnoredAny>,
    /// What came of a command as it is kept, when Claude Code says it. It is there for what a
    /// skill with an agent of its own answered too, which has neither of the above.
    #[serde(rename = "local_command_source")]
    pub source: Option<IgnoredAny>,
    /// The ID of what the user said, when it was such a command.
    #[serde(rename = "submitUuid")]
    pub submitted: Option<String>,
    pub event: Option<Event>,
    /// Whether the answer was stopped before its end.
    #[serde(alias = "isAbortedMidStream", default)]
    pub aborted: bool,
    /// The lines before that Claude Code took back, as Claude starts over. It says
    /// so with what Claude is told of it, and with what comes instead.
    #[serde(rename = "retracted_message_uuids", default)]
    pub retracted: Vec<String>,
    #[serde(default)]
    pub supersedes: Vec<String>,

    #[serde(alias = "isApiErrorMessage", default)]
    pub is_api_error_message: bool,
    pub error: Option<String>,
    #[serde(alias = "apiError")]
    pub api_error: Option<String>,
    #[serde(rename = "api_error_params", alias = "apiErrorParams")]
    pub error_params: Option<ErrorParams>,

    /// What a tool gave back, for programs.
    #[serde(alias = "toolUseResult")]
    pub tool_use_result: Raw,
    /// What an MCP server gave back for programs, as it is kept.
    #[serde(rename = "mcpMeta")]
    pub mcp_meta: Raw,
    #[serde(rename = "toolDenialKind")]
    pub denial: Option<String>,
    #[serde(rename = "toolCallEnded")]
    pub ended: Option<String>,
    #[serde(rename = "permissionDecision")]
    pub decision: Option<Decision>,
    /// The parts of the result that are there for Claude alone.
    #[serde(rename = "toolResultForClaude")]
    pub for_claude: Option<Vec<Text>>,
    pub tool_result_meta: Option<Vec<ResultMeta>>,

    /// The ones said just before that are in this one too.
    #[serde(rename = "mergedSendUuids", default)]
    pub merged: Vec<String>,
    pub operation: Option<String>,
    pub attachment: Option<Attachment>,
    /// Whether it is kept as why Claude did not go on.
    #[serde(rename = "preventContinuation", default)]
    pub prevents: bool,
}

impl Line {
    /// Whether it came of a command of Claude Code itself. What says that the user
    /// stopped one does not.
    pub fn is_of_command(&self) -> bool {
        self.command.is_some() || self.outcome.is_some()
    }
}

/// What Claude Code does besides the work of Claude.
#[derive(Debug, Deserialize)]
pub struct Status {
    pub status: Option<String>,
    /// The time of a line that is only said.
    pub written_at: Option<String>,
}

/// When a line was said, which one that is kept too has in another place.
#[derive(Debug, Deserialize)]
pub struct When {
    pub timestamp: Option<String>,
    pub written_at: Option<String>,
}

/// How much of the plan of the user is left.
#[derive(Debug, Deserialize)]
pub struct Limit {
    #[serde(rename = "rate_limit_info")]
    pub is: LimitIs,
}

#[derive(Debug, Deserialize)]
pub struct LimitIs {
    /// It is used up, and what goes on costs more. It says so of an answer that it did
    /// not get either.
    #[serde(rename = "isUsingOverage", default)]
    pub pays: bool,
}

/// Claude knows only a summary of what is before it, which comes right after it.
#[derive(Debug, Deserialize)]
pub struct Boundary {
    #[serde(rename = "compact_metadata", alias = "compactMetadata")]
    pub compaction: Compaction,
}

#[derive(Debug, Deserialize)]
pub struct Compaction {
    /// `manual` when the user asked for it.
    pub trigger: String,
    #[serde(rename = "duration_ms", alias = "durationMs")]
    pub took: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct Run {
    /// Its name, without the slash.
    pub command: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ErrorParams {
    /// Why the conversation did not get shorter, which would have gone on then.
    pub compaction_error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Origin {
    pub kind: String,
    pub subkind: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Message {
    pub model: Option<String>,
    content: Box<RawValue>,
}

impl Message {
    pub fn content(&self) -> serde_json::Result<Content> {
        serde_json::from_str(self.content.get())
    }

    /// What makes up an answer, each to be read once it is known what it is: what Hako does
    /// not show can have any form.
    pub fn parts(&self) -> serde_json::Result<Vec<Box<RawValue>>> {
        serde_json::from_str(self.content.get())
    }
}

/// What is still known of an answer that cannot be read.
#[derive(Debug, Deserialize)]
pub struct Unreadable {
    pub uuid: Option<String>,
    pub timestamp: Option<String>,
    #[serde(rename = "isSidechain", default)]
    pub sidechain: bool,
    pub parent_tool_use_id: Option<String>,
    pub message: Raw,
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
    /// Why a hook stopped Claude, and what it was run for, such as `PostToolUse`.
    pub message: Option<Text>,
    #[serde(rename = "hookEvent")]
    pub event: Option<String>,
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
    pub for_claude: Option<Vec<Text>>,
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
    /// Of an image.
    pub source: Raw,
}

#[derive(Debug, Deserialize)]
pub struct Source {
    /// In base64.
    pub data: String,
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
            Content::Blocks(blocks) => texts(blocks.iter()),
        }
    }

    /// Without the first of what makes it up.
    pub fn rest(&self) -> String {
        match self {
            Content::Text(_) => String::new(),
            Content::Blocks(blocks) => texts(blocks.iter().skip(1)),
        }
    }

    /// The images in it, in base64.
    pub fn images(&self) -> impl Iterator<Item = String> {
        let blocks = match self {
            Content::Text(_) => &[][..],
            Content::Blocks(blocks) => blocks,
        };
        blocks.iter().filter_map(Block::image)
    }
}

fn texts<'a>(blocks: impl Iterator<Item = &'a Block>) -> String {
    let texts = blocks.filter_map(|block| block.text.as_ref());
    texts.map(|text| text.0.as_str()).collect()
}

impl Block {
    pub fn image(&self) -> Option<String> {
        let is_one = self.r#type == "image";
        let source = is_one.then(|| read::<Source>(&self.source)).flatten()?;
        Some(source.data)
    }
}

impl<'de> Deserialize<'de> for Content {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Content, D::Error> {
        one_or_list(from, |Text(text)| Content::Text(text), Content::Blocks)
    }
}

/// A text, or a list of them.
#[derive(Debug)]
pub struct Texts(pub Vec<String>);

impl<'de> Deserialize<'de> for Texts {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Texts, D::Error> {
        one_or_list(
            from,
            |Text(text)| Texts(vec![text]),
            |texts: Vec<Text>| Texts(texts.into_iter().map(|text| text.0).collect()),
        )
    }
}

// serde's own way to try either takes in all of it first, half an emoji too.
fn one_or_list<'de, D: Deserializer<'de>, L: DeserializeOwned, T>(
    from: D,
    one: impl FnOnce(Text) -> T,
    list: impl FnOnce(L) -> T,
) -> Result<T, D::Error> {
    let raw = Box::<RawValue>::deserialize(from)?;
    if raw.get().starts_with('"') {
        serde_json::from_str(raw.get()).map(one)
    } else {
        serde_json::from_str(raw.get()).map(list)
    }
    .map_err(serde::de::Error::custom)
}

/// A text that may have half an emoji.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize)]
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
