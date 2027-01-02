//! Translates with Claude Code, in a window to write in. Nothing of what is translated is
//! written to the disk or to the record. Only `screen.rs`, `desk.rs`
//! and `card.rs` have Tauri types.

pub mod card;
pub mod desk;
mod languages;
pub mod model;
mod pad;
mod run;
pub mod screen;
