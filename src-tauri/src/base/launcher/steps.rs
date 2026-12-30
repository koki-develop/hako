//! In which order the launcher hides and its page turns, and what the features with
//! something in the launcher do meanwhile. Pure, no Tauri types.

use super::turns::Turn;

/// What is done, a step at a time. In the launcher itself, and by all that registered.
pub trait Steps {
    /// Closes what is over the launcher alone, which gives the launcher the keyboard again.
    fn close_what_is_over(&self);
    /// Closes it for a launcher that hides.
    fn close_what_is_over_with_the_launcher(&self);
    fn hide_the_panel(&self) -> Result<(), String>;
    /// The launcher hears no more keys.
    fn stop_hearing(&self);
    /// What the user began on the screen is over.
    fn leave_the_screen(&self);
    /// Gives the turn back to the items, when the page does not show them.
    fn turn_back(&self) -> Option<Turn>;
    fn tell_the_page_it_is_hidden(&self);
    /// The features get what they show on the screen ready, or let go of it.
    fn ready_the_features(&self, turn: Turn);
    fn ask_the_page_to_turn(&self, turn: Turn);
    fn tell_the_features_it_is_hidden(&self);
}

/// Every way the launcher is hidden comes here, so the webview hears of each.
/// Hiding it takes its keyboard, which macOS tells of as when the user leaves
/// the launcher, so it can come here again: the webview then empties itself
/// twice, which changes nothing. The page turns back to the items, so that none
/// of the history is left in it, and what is over the launcher closes with it.
pub fn hide(steps: &impl Steps) -> Result<(), String> {
    steps.close_what_is_over_with_the_launcher();
    steps.hide_the_panel()?;
    steps.stop_hearing();
    steps.leave_the_screen();
    let back = steps.turn_back();
    steps.tell_the_page_it_is_hidden();
    if let Some(turn) = back {
        self::turn(steps, turn);
    }
    // After the page turned back, for which a feature lets go of what it has: one of them
    // puts there now what the launcher is to show next.
    steps.tell_the_features_it_is_hidden();
    Ok(())
}

/// Asks the page to turn to a screen. The features have what it shows by then: the page
/// asks them for it at once.
pub fn turn(steps: &impl Steps, turn: Turn) {
    steps.close_what_is_over();
    steps.leave_the_screen();
    steps.ready_the_features(turn);
    steps.ask_the_page_to_turn(turn);
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::super::turns::Screen;
    use super::*;

    const BACK: Turn = Turn {
        to: Screen::Items,
        round: 2,
        back: false,
    };

    /// Keeps the names of the steps that were taken.
    #[derive(Default)]
    struct Taken {
        steps: RefCell<Vec<&'static str>>,
        is_at_the_items: bool,
        stays: bool,
    }

    impl Taken {
        fn take(&self, step: &'static str) {
            self.steps.borrow_mut().push(step);
        }
    }

    impl Steps for Taken {
        fn close_what_is_over(&self) {
            self.take("close what is over");
        }

        fn close_what_is_over_with_the_launcher(&self) {
            self.take("close what is over with the launcher");
        }

        fn hide_the_panel(&self) -> Result<(), String> {
            self.take("hide the panel");
            if self.stays {
                return Err("it stays".to_owned());
            }
            Ok(())
        }

        fn stop_hearing(&self) {
            self.take("stop hearing");
        }

        fn leave_the_screen(&self) {
            self.take("leave the screen");
        }

        fn turn_back(&self) -> Option<Turn> {
            self.take("turn back");
            (!self.is_at_the_items).then_some(BACK)
        }

        fn tell_the_page_it_is_hidden(&self) {
            self.take("tell the page it is hidden");
        }

        fn ready_the_features(&self, turn: Turn) {
            assert_eq!(turn, BACK);
            self.take("ready the features");
        }

        fn ask_the_page_to_turn(&self, turn: Turn) {
            assert_eq!(turn, BACK);
            self.take("ask the page to turn");
        }

        fn tell_the_features_it_is_hidden(&self) {
            self.take("tell the features it is hidden");
        }
    }

    const TURNS: [&str; 4] = [
        "close what is over",
        "leave the screen",
        "ready the features",
        "ask the page to turn",
    ];

    #[test]
    fn the_features_are_ready_before_the_page_turns() {
        let taken = Taken::default();
        turn(&taken, BACK);
        assert_eq!(taken.steps.take(), TURNS);
    }

    #[test]
    fn hidden_the_page_is_told_and_turns_back_and_the_features_hear_last() {
        let hides = [
            "close what is over with the launcher",
            "hide the panel",
            "stop hearing",
            "leave the screen",
            "turn back",
            "tell the page it is hidden",
        ];
        for (is_at_the_items, turns) in [(false, &TURNS[..]), (true, &[])] {
            let taken = Taken {
                is_at_the_items,
                ..Taken::default()
            };
            hide(&taken).expect("hidden");
            let last = ["tell the features it is hidden"];
            assert_eq!(taken.steps.take(), [&hides[..], turns, &last].concat());
        }
    }

    #[test]
    fn nothing_more_is_done_when_the_panel_could_not_be_hidden() {
        let taken = Taken {
            stays: true,
            ..Taken::default()
        };
        assert!(hide(&taken).is_err());
        assert_eq!(
            taken.steps.take(),
            ["close what is over with the launcher", "hide the panel"]
        );
    }
}
