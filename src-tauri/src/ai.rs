//! What the features that work in Claude Code have in common: Claude Code itself, and
//! signing in to Claude. Such a feature knows of this, and nothing in here of any feature.
//! A build has it only with the feature `bots` (`Cargo.toml`), as nothing else needs it yet.

pub mod claude_code;
pub mod sign_in;
