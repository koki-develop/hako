//! Not for merge: what the probes of the switcher record, and the files in /tmp they
//! are steered with.

use std::sync::OnceLock;
use std::time::Instant;

static START: OnceLock<Instant> = OnceLock::new();

/// Milliseconds since the first note.
fn ms() -> u128 {
    START.get_or_init(Instant::now).elapsed().as_micros()
}

/// Records a line, from whichever thread.
pub fn note(what: &str) {
    let at = ms();
    log::info!("probe {}.{:03} ms: {what}", at / 1000, at % 1000);
}

/// The number in the file /tmp/hako-probe-<name>, when it is there.
pub fn flag(name: &str) -> Option<u64> {
    let text = std::fs::read_to_string(format!("/tmp/hako-probe-{name}")).ok()?;
    Some(text.trim().parse().unwrap_or(0))
}
