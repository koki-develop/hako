//! Has one process at a time change what is in a folder.

use std::fs::File;
use std::io;
use std::path::Path;

/// Waits for the lock of `folder`, which is a file in it. It is let go of as it
/// is dropped, and by macOS when Hako ends before that.
pub fn lock(folder: &Path) -> io::Result<File> {
    // What is in it stays, in case it is a link to something else.
    let lock = File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(folder.join("lock"))?;
    lock.lock()?;
    Ok(lock)
}
