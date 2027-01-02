//! Finding an emoji or a symbol by its name, in Japanese or English, and taking it into the
//! app the user came from. What there is comes with Hako in a file (`emoji/AGENTS.md`),
//! without what this macOS cannot draw (`platform.rs`). `screen.rs` is what the page of the
//! launcher asks.

mod data;
mod listed;
mod platform;
pub mod screen;
mod search;
pub mod tone;
pub mod uses;
