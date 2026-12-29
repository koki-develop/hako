//! What Hako shows as it starts, besides a window that was open before it restarted
//! (`windows::reopen`). Pure, no Tauri types.

/// How this start came about.
#[derive(Clone, Copy, Debug)]
pub struct Start {
    /// By macOS, at login.
    pub at_login: bool,
    /// In the place of an older Hako that updated itself.
    pub after_update: bool,
    /// Never before on this Mac.
    pub first: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// The user is at work in another app.
    Nothing,
    /// The user who opens Hako wants it.
    Launcher,
    /// The user is new to Hako.
    Welcome,
}

impl Start {
    pub fn shows(self) -> Shown {
        if self.at_login || self.after_update {
            Shown::Nothing
        } else if self.first {
            Shown::Welcome
        } else {
            Shown::Launcher
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_welcome_to_the_user_who_opens_it_for_the_first_time_alone() {
        for (at_login, after_update, first, shown) in [
            (false, false, true, Shown::Welcome),
            (false, false, false, Shown::Launcher),
            (true, false, true, Shown::Nothing),
            (true, false, false, Shown::Nothing),
            (false, true, true, Shown::Nothing),
            (false, true, false, Shown::Nothing),
        ] {
            let start = Start {
                at_login,
                after_update,
                first,
            };
            assert_eq!(start.shows(), shown, "{start:?}");
        }
    }
}
