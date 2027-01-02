//! The Bots of Hako, which work in Claude Code. A build has them only with the
//! feature `claude-code` (`Cargo.toml`), so all that is for them alone is in here. Only
//! `screen.rs` has Tauri types.
//!
//! They run in an app of their own, Hako Bots, which is a package of its own,
//! `runner/`.

mod asked;
pub mod attach;
pub mod bot;
mod commands;
pub mod conversation;
mod drafts;
pub mod hako_bots;
pub mod holdup;
mod instructions;
pub mod listing;
pub mod login_shell;
mod markdown;
mod news;
mod notes;
mod notices;
pub mod picture;
pub mod said;
mod schedules;
pub mod screen;
pub mod talks;
pub mod trouble;
mod waiting;
mod words;
