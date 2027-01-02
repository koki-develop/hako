//! How long what Hako shows and hides itself takes, as a panel. The pages have their own
//! (`src/shared/style/values.css`), and these are the same.

use std::time::Duration;

/// How long something takes to appear, and to fade away: `--comes` and `--goes` of the pages.
pub const COMES_IN: Duration = Duration::from_millis(200);
pub const GOES_IN: Duration = Duration::from_millis(120);

/// How long something takes that moves: nothing when this Mac is set to reduce motion (System
/// Settings, Accessibility). On the main thread.
pub fn time(time: Duration) -> Duration {
    taken(time, is_reduced())
}

fn taken(time: Duration, is_reduced: bool) -> Duration {
    if is_reduced { Duration::ZERO } else { time }
}

#[cfg(target_os = "macos")]
pub fn is_reduced() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

#[cfg(not(target_os = "macos"))]
pub fn is_reduced() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALUES: &str = include_str!("../../../src/shared/style/values.css");

    #[test]
    fn it_comes_and_goes_as_fast_as_what_is_in_a_page() {
        for (name, time) in [("--comes", COMES_IN), ("--goes", GOES_IN)] {
            assert!(
                VALUES.contains(&format!("{name}: {}ms;", time.as_millis())),
                "{name}"
            );
        }
    }

    #[test]
    fn it_comes_and_goes_at_once_with_reduced_motion() {
        assert_eq!(taken(COMES_IN, true), Duration::ZERO);
        assert_eq!(taken(COMES_IN, false), COMES_IN);
    }
}
