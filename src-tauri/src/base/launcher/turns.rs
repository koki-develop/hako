//! Which screen the launcher's page shows, and when the window may show it. The
//! page has one screen for the items, one for the clipboard history, one for the emoji, one for
//! an app to uninstall, one for an extension and one for an extension to uninstall, in the
//! same window. macOS shows a window with what its page drew last, so a window
//! asked for with another screen shows only once the page has turned to that
//! screen, and has drawn it. The history is never left in a hidden window: hiding it turns
//! the page back to the items. From a screen the user chose in the items they go back to
//! them, with what they typed there. Pure, no Tauri types.

use serde::Serialize;

/// What the launcher's page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Screen {
    Items,
    Clipboard,
    Uninstall,
    Extension,
    UninstallExtension,
    Emoji,
}

/// A turn of the page to a screen. The page says the number back once it has
/// turned, so that an answer to an earlier turn is told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Turn {
    pub to: Screen,
    pub round: u64,
    /// Whether the user chose the screen in the items, and goes back to them from it.
    pub back: bool,
}

/// What to do with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    /// Show the window as it is.
    Show,
    /// Hide it, or drop the request to show it.
    Hide,
    /// Ask the page to turn. The window shows once it has, if it is to.
    Turn(Turn),
    /// The page is turning already, and the window shows once it has.
    Wait,
}

/// What the launcher does when another app was asked to the front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// It is out of sight, and stays there.
    Clear,
    /// Hide the window.
    Hide,
    /// The window was to show once the page had turned. It does not any more, and
    /// the page turns back.
    TurnBack(Turn),
}

#[derive(Debug)]
pub struct Turns {
    /// The screen the page shows, or is turning to.
    at: Screen,
    round: u64,
    turning: bool,
    /// Whether the user goes back to the items from it.
    back: bool,
    /// Whether the window is to show once the page has turned.
    wanted: bool,
}

impl Default for Turns {
    fn default() -> Turns {
        Turns {
            at: Screen::Items,
            round: 0,
            turning: false,
            back: false,
            wanted: false,
        }
    }
}

impl Turns {
    /// The hotkey of a screen was pressed, while the window is `visible` or
    /// not. Pressed again, it takes back what it asked for.
    pub fn toggle(&mut self, screen: Screen, visible: bool) -> Do {
        if self.shows(screen, visible) {
            return Do::Hide;
        }
        self.show(screen, visible)
    }

    /// Whether the window shows the screen, or will once the page has turned.
    pub fn shows(&self, screen: Screen, visible: bool) -> bool {
        self.at == screen && (visible || self.wanted)
    }

    /// The window was asked to show the screen, whatever it shows now.
    pub fn show(&mut self, screen: Screen, visible: bool) -> Do {
        self.ask(screen, false, visible)
    }

    /// The user chose the screen in the items: they go back to them from it.
    pub fn show_from_items(&mut self, screen: Screen, visible: bool) -> Do {
        self.ask(screen, true, visible)
    }

    /// The window was asked to show the screen in the place of what it shows now. From the
    /// items, or from a screen the user goes back to them from, they go back to them.
    pub fn show_in_place(&mut self, screen: Screen, visible: bool) -> Do {
        let back = visible && (self.at == Screen::Items || self.back);
        self.ask(screen, back, visible)
    }

    fn ask(&mut self, screen: Screen, back: bool, visible: bool) -> Do {
        if self.at != screen {
            self.wanted = true;
            return Do::Turn(self.turn(screen, back));
        }
        if self.turning && !visible {
            self.wanted = true;
            return Do::Wait;
        }
        Do::Show
    }

    /// Whether the page shows the screen, or is turning to it.
    pub fn is_at(&self, screen: Screen) -> bool {
        self.at == screen
    }

    /// Whether the page shows the screen, and is not turning.
    pub fn rests_at(&self, screen: Screen) -> bool {
        self.at == screen && !self.turning
    }

    /// A number for what the history is read for besides a turn, which no turn has. Taken
    /// while the page is not turning, or the turn would count as an earlier one.
    pub fn round_beside(&mut self) -> u64 {
        self.round += 1;
        self.round
    }

    /// The window was hidden, or is not to show any more. Gives the turn back to
    /// the items when the page does not show them.
    pub fn hide(&mut self) -> Option<Turn> {
        self.wanted = false;
        (self.at != Screen::Items).then(|| self.turn(Screen::Items, false))
    }

    /// Another app was asked to the front, while the window is `visible` or not.
    pub fn give_way(&mut self, visible: bool) -> Way {
        if visible {
            return Way::Hide;
        }
        self.hide().map_or(Way::Clear, Way::TurnBack)
    }

    /// Whether the page is on this turn, which is the latest and not over yet.
    pub fn is_turning(&self, round: u64) -> bool {
        self.turning && round == self.round
    }

    /// The page has turned, and drawn. Gives whether to show the window now, or None when
    /// it was not the latest turn, which changes nothing.
    pub fn turned(&mut self, round: u64) -> Option<bool> {
        if !self.is_turning(round) {
            return None;
        }
        self.turning = false;
        Some(std::mem::take(&mut self.wanted))
    }

    fn turn(&mut self, to: Screen, back: bool) -> Turn {
        self.at = to;
        self.round += 1;
        self.turning = true;
        self.back = back;
        Turn {
            to,
            round: self.round,
            back,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Screen::{Clipboard, Emoji, Extension, Items, Uninstall};
    use super::*;

    const HIDDEN: bool = false;
    const VISIBLE: bool = true;

    fn turn(to: Screen, round: u64) -> Do {
        Do::Turn(Turn {
            to,
            round,
            back: false,
        })
    }

    /// The history is on the screen, after the first turn.
    fn showing_the_history() -> Turns {
        let mut turns = Turns::default();
        assert_eq!(turns.toggle(Clipboard, HIDDEN), turn(Clipboard, 1));
        assert_eq!(turns.turned(1), Some(true));
        turns
    }

    #[test]
    fn shows_the_items_at_once_as_the_page_has_them() {
        let mut turns = Turns::default();
        assert_eq!(turns.toggle(Items, HIDDEN), Do::Show);
        assert_eq!(turns.toggle(Items, VISIBLE), Do::Hide);
        assert_eq!(turns.hide(), None);
        assert_eq!(turns.toggle(Items, HIDDEN), Do::Show);
    }

    #[test]
    fn shows_the_history_once_the_page_has_turned_to_it() {
        let mut turns = Turns::default();
        assert_eq!(turns.toggle(Clipboard, HIDDEN), turn(Clipboard, 1));
        assert_eq!(turns.turned(1), Some(true));
        // Said again, it shows nothing again.
        assert_eq!(turns.turned(1), None);
    }

    /// The page has turned to what `asked` is for, and the window shows that. Gives whether
    /// the user goes back to the items from there.
    fn come_to(turns: &mut Turns, screen: Screen, asked: Do) -> bool {
        let Do::Turn(turn) = asked else {
            panic!("the page is not to turn: {asked:?}");
        };
        assert_eq!(turn.to, screen);
        assert_eq!(turns.turned(turn.round), Some(true));
        turn.back
    }

    #[test]
    fn a_screen_in_the_place_of_the_items_goes_back_to_them() {
        let mut turns = Turns::default();
        let asked = turns.show_in_place(Emoji, VISIBLE);
        assert!(come_to(&mut turns, Emoji, asked));
    }

    #[test]
    fn a_screen_over_another_app_goes_back_to_nothing() {
        let mut turns = Turns::default();
        let asked = turns.show_in_place(Emoji, HIDDEN);
        assert!(!come_to(&mut turns, Emoji, asked));
    }

    #[test]
    fn a_screen_goes_back_to_where_the_one_it_takes_the_place_of_does() {
        for first in [Extension, Uninstall, Clipboard] {
            let mut turns = Turns::default();
            let asked = turns.show_from_items(first, VISIBLE);
            assert!(come_to(&mut turns, first, asked));
            let asked = turns.show_in_place(Emoji, VISIBLE);
            assert!(come_to(&mut turns, Emoji, asked), "{first:?}");
            let asked = turns.show_in_place(Clipboard, VISIBLE);
            assert!(come_to(&mut turns, Clipboard, asked), "{first:?}");
        }

        let mut turns = showing_the_history();
        let asked = turns.show_in_place(Emoji, VISIBLE);
        assert!(!come_to(&mut turns, Emoji, asked));
    }

    #[test]
    fn where_a_screen_goes_back_to_is_forgotten_as_the_window_hides() {
        let mut turns = Turns::default();
        let asked = turns.show_in_place(Emoji, VISIBLE);
        assert!(come_to(&mut turns, Emoji, asked));
        turns.hide();
        // Pressed again before the page is back at the items.
        let asked = turns.show_in_place(Emoji, HIDDEN);
        assert!(!come_to(&mut turns, Emoji, asked));
    }

    #[test]
    fn hides_the_history_by_its_hotkey_and_turns_back() {
        let mut turns = showing_the_history();
        assert_eq!(turns.toggle(Clipboard, VISIBLE), Do::Hide);
        assert_eq!(
            turns.hide(),
            Some(Turn {
                to: Items,
                round: 2,
                back: false,
            })
        );
        // Hiding is heard of twice at times.
        assert_eq!(turns.hide(), None);
        assert_eq!(turns.turned(2), Some(false));
        assert_eq!(turns.toggle(Items, HIDDEN), Do::Show);
    }

    #[test]
    fn waits_for_the_history_to_be_gone_before_it_shows_the_items() {
        let mut turns = showing_the_history();
        turns.hide();
        assert_eq!(turns.toggle(Items, HIDDEN), Do::Wait);
        assert_eq!(turns.turned(2), Some(true));
    }

    #[test]
    fn turns_to_the_history_afresh_right_after_it_was_hidden() {
        let mut turns = showing_the_history();
        turns.hide();
        assert_eq!(turns.toggle(Clipboard, HIDDEN), turn(Clipboard, 3));
        // The page says it was back at the items only now.
        assert_eq!(turns.turned(2), None);
        assert_eq!(turns.turned(3), Some(true));
    }

    #[test]
    fn takes_back_a_request_pressed_again_before_the_page_has_turned() {
        let mut turns = Turns::default();
        turns.toggle(Clipboard, HIDDEN);
        assert_eq!(turns.toggle(Clipboard, HIDDEN), Do::Hide);
        assert_eq!(
            turns.hide(),
            Some(Turn {
                to: Items,
                round: 2,
                back: false,
            })
        );
        assert_eq!(turns.turned(1), None);
        assert_eq!(turns.turned(2), Some(false));

        let mut turns = showing_the_history();
        turns.hide();
        assert_eq!(turns.toggle(Items, HIDDEN), Do::Wait);
        assert_eq!(turns.toggle(Items, HIDDEN), Do::Hide);
        assert_eq!(turns.hide(), None);
        assert_eq!(turns.turned(2), Some(false));
    }

    #[test]
    fn shows_the_items_when_asked_before_the_page_has_turned_to_the_history() {
        let mut turns = Turns::default();
        turns.toggle(Clipboard, HIDDEN);
        assert_eq!(turns.toggle(Items, HIDDEN), turn(Items, 2));
        assert_eq!(turns.turned(1), None);
        assert_eq!(turns.turned(2), Some(true));
    }

    #[test]
    fn turns_in_place_while_the_window_shows() {
        let mut turns = Turns::default();
        assert_eq!(turns.toggle(Clipboard, VISIBLE), turn(Clipboard, 1));
        turns.turned(1);
        assert_eq!(turns.toggle(Items, VISIBLE), turn(Items, 2));
        turns.turned(2);
        assert_eq!(turns.toggle(Items, VISIBLE), Do::Hide);
    }

    #[test]
    fn stays_hidden_when_hidden_before_it_turned_in_place() {
        let mut turns = Turns::default();
        turns.toggle(Clipboard, VISIBLE);
        assert_eq!(
            turns.hide(),
            Some(Turn {
                to: Items,
                round: 2,
                back: false,
            })
        );
        assert_eq!(turns.turned(1), None);
        assert_eq!(turns.turned(2), Some(false));
    }

    #[test]
    fn hides_or_does_not_show_when_another_app_is_asked_to_the_front() {
        let mut out_of_sight = Turns::default();
        assert_eq!(out_of_sight.give_way(HIDDEN), Way::Clear);
        assert_eq!(out_of_sight.toggle(Items, HIDDEN), Do::Show);

        assert_eq!(Turns::default().give_way(VISIBLE), Way::Hide);
        assert_eq!(showing_the_history().give_way(VISIBLE), Way::Hide);

        let mut about_to_show = Turns::default();
        about_to_show.toggle(Clipboard, HIDDEN);
        let back = Turn {
            to: Items,
            round: 2,
            back: false,
        };
        assert_eq!(about_to_show.give_way(HIDDEN), Way::TurnBack(back));
        assert_eq!(about_to_show.turned(2), Some(false));

        let mut about_to_show = showing_the_history();
        about_to_show.hide();
        assert_eq!(about_to_show.toggle(Items, HIDDEN), Do::Wait);
        assert_eq!(about_to_show.give_way(HIDDEN), Way::Clear);
        assert_eq!(about_to_show.turned(2), Some(false));
    }

    #[test]
    fn hides_by_the_same_hotkey_pressed_twice_from_the_other_screen() {
        for (from, to) in [(Items, Clipboard), (Clipboard, Items)] {
            let mut turns = match from {
                Clipboard => showing_the_history(),
                _ => Turns::default(),
            };
            assert!(matches!(turns.toggle(to, VISIBLE), Do::Turn(_)));
            assert_eq!(turns.toggle(to, VISIBLE), Do::Hide);
        }
    }

    #[test]
    fn turns_to_the_items_when_hako_is_opened_while_the_history_shows() {
        let mut turns = showing_the_history();
        assert_eq!(turns.show(Items, VISIBLE), turn(Items, 2));
        assert_eq!(turns.turned(2), Some(true));
        assert_eq!(turns.show(Items, VISIBLE), Do::Show);
    }

    #[test]
    fn turns_to_an_app_to_uninstall_in_place_and_back_or_shows_it_by_itself() {
        let mut turns = Turns::default();
        let chosen = Turn {
            to: Uninstall,
            round: 1,
            back: true,
        };
        assert_eq!(turns.show_from_items(Uninstall, VISIBLE), Do::Turn(chosen));
        assert!(turns.is_at(Uninstall));
        turns.turned(1);
        assert_eq!(turns.toggle(Items, VISIBLE), turn(Items, 2));
        turns.turned(2);

        assert_eq!(turns.show(Uninstall, HIDDEN), turn(Uninstall, 3));
        assert_eq!(turns.turned(3), Some(true));
        assert!(turns.hide().is_some());
        assert!(turns.is_at(Items));
    }

    #[test]
    fn goes_back_to_the_items_from_a_screen_only_when_it_was_chosen_in_them() {
        let mut turns = Turns::default();
        let chosen = Turn {
            to: Clipboard,
            round: 1,
            back: true,
        };
        assert_eq!(turns.show_from_items(Clipboard, VISIBLE), Do::Turn(chosen));
        turns.turned(1);
        // Chosen twice at once, it stays.
        assert_eq!(turns.show_from_items(Clipboard, VISIBLE), Do::Show);
        // Going back is a turn like any other, and so is one a hotkey asks for.
        assert_eq!(turns.show(Items, VISIBLE), turn(Items, 2));
        assert_eq!(turns.toggle(Clipboard, VISIBLE), turn(Clipboard, 3));

        // The launcher hid before it showed the screen, as it does for a window that closes.
        let mut turns = Turns::default();
        let chosen = Turn { round: 1, ..chosen };
        assert_eq!(turns.show_from_items(Clipboard, HIDDEN), Do::Turn(chosen));
        assert_eq!(turns.turned(1), Some(true));
        assert_eq!(
            turns.hide(),
            Some(Turn {
                to: Items,
                round: 2,
                back: false
            })
        );
    }

    #[test]
    fn rests_at_a_screen_once_the_page_has_turned_to_it() {
        let mut turns = Turns::default();
        assert!(turns.rests_at(Items));
        assert_eq!(turns.toggle(Clipboard, VISIBLE), turn(Clipboard, 1));
        assert!(!turns.rests_at(Clipboard));
        assert!(!turns.rests_at(Items));
        assert_eq!(turns.turned(1), Some(true));
        assert!(turns.rests_at(Clipboard));
    }

    #[test]
    fn a_number_taken_beside_the_turns_is_that_of_no_turn() {
        let mut turns = Turns::default();
        assert_eq!(turns.round_beside(), 1);
        assert!(!turns.is_turning(1));
        assert!(turns.rests_at(Items));
        assert_eq!(turns.toggle(Clipboard, VISIBLE), turn(Clipboard, 2));
        assert_eq!(turns.turned(1), None);
        assert_eq!(turns.turned(2), Some(true));
    }
}
