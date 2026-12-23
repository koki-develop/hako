//! What several parts of Hako ask of macOS itself: which version it is, and to
//! open an address.

mod platform;

pub use platform::{open_address, version};

/// A version of macOS, without the number of what only fixes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
}

impl Version {
    pub const fn new(major: u64, minor: u64) -> Self {
        Self { major, minor }
    }
}
