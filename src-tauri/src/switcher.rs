//! Going from window to window with a hotkey, by the pictures of what is in
//! them.

mod layout;
mod order;
mod pictures;
#[expect(dead_code, reason = "nothing asks for them yet (DEV-502)")]
#[cfg_attr(target_os = "macos", expect(unused_imports, reason = "the same"))]
mod platform;
mod session;
mod windows;
