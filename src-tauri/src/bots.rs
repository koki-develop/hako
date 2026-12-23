//! The Bots of Hako, which work in Claude Code. A build has them only with the
//! feature `bots` (`Cargo.toml`), so all that is for them alone is in here. No
//! Tauri types.
//!
//! What runs Claude Code is a package of its own, `runner/`, which Hako does not
//! use yet (DEV-515).

pub mod claude_code;
pub mod login_shell;
