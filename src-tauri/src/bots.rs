//! The Bots of Hako, which work in Claude Code. A build has them only with the
//! feature `bots` (`Cargo.toml`), so all that is for them alone is in here. No
//! Tauri types.
//!
//! They run in an app of their own, Hako Bot, which is a package of its own,
//! `runner/`.

pub mod claude_code;
pub mod hako_bot;
pub mod login_shell;
