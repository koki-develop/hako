//! Translates with Claude Code: what is written in a window, and what is selected in another
//! app, on a card beside it. Nothing of what is translated is written to the disk or to the
//! record. Only `screen.rs`, `desk.rs` and what is for the card have Tauri types.

pub mod card;
pub mod desk;
mod languages;
pub mod model;
mod pad;
mod run;
pub mod screen;
