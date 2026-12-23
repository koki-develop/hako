//! What only the system can do for the end of Hako.

/// Ends this process now, without what each library left to do at its end.
pub fn end_at_once(code: i32) -> ! {
    // SAFETY: it takes any code, and nothing of the process runs after it.
    unsafe { libc::_exit(code) }
}
