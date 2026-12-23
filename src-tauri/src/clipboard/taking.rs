//! Whether what the user takes out of the history is still wanted once it was
//! read, which can take seconds. Pure, no Tauri types.

/// One thing is taken at a time.
#[derive(Debug, Default)]
pub struct Taking {
    count: u64,
    going_on: bool,
}

/// Tells one that is taken from those before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

impl Taking {
    /// The user takes something, unless they are taking something already.
    pub fn begin(&mut self) -> Option<Ticket> {
        if self.going_on {
            return None;
        }
        self.count += 1;
        self.going_on = true;
        Some(Ticket(self.count))
    }

    /// The user did something else, or it is over.
    pub fn stop(&mut self) {
        self.going_on = false;
    }

    pub fn is_wanted(&self, ticket: Ticket) -> bool {
        self.going_on && ticket.0 == self.count
    }

    /// From here on it goes through, whatever the user does. Says whether it is
    /// wanted still.
    pub fn claim(&mut self, ticket: Ticket) -> bool {
        let wanted = self.is_wanted(ticket);
        if wanted {
            self.going_on = false;
        }
        wanted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_read_goes_through_once() {
        let mut taking = Taking::default();
        let ticket = taking.begin().unwrap();
        assert!(taking.is_wanted(ticket));
        assert!(taking.claim(ticket));
        assert!(!taking.claim(ticket));
    }

    #[test]
    fn a_second_press_changes_nothing_while_it_is_read() {
        let mut taking = Taking::default();
        let ticket = taking.begin().unwrap();
        assert_eq!(taking.begin(), None);
        assert!(taking.claim(ticket));
        assert!(taking.begin().is_some());
    }

    #[test]
    fn what_the_user_left_does_not_come_back_with_the_next() {
        let mut taking = Taking::default();
        let left = taking.begin().unwrap();
        taking.stop();
        assert!(!taking.is_wanted(left));
        let next = taking.begin().unwrap();
        assert!(!taking.claim(left));
        assert!(taking.claim(next));
    }
}
