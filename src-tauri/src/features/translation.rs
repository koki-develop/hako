//! Translates with Claude Code, in a window to write in. Nothing of what is translated is
//! written to the disk or to the record. Only `screen.rs` has Tauri types.

mod languages;
pub mod model;
mod pad;
mod run;
pub mod screen;
