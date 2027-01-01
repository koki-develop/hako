//! Whether what the user takes from the launcher is still wanted once it is ready,
//! which can take seconds. Pure, no Tauri types.

/// One thing is taken at a time.
#[derive(Debug, Default)]
pub struct Tickets {
    count: u64,
    going_on: bool,
}

/// Tells one that is taken from those before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

impl Tickets {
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
        let mut tickets = Tickets::default();
        let ticket = tickets.begin().unwrap();
        assert!(tickets.is_wanted(ticket));
        assert!(tickets.claim(ticket));
        assert!(!tickets.claim(ticket));
    }

    #[test]
    fn a_second_press_changes_nothing_while_it_is_read() {
        let mut tickets = Tickets::default();
        let ticket = tickets.begin().unwrap();
        assert_eq!(tickets.begin(), None);
        assert!(tickets.claim(ticket));
        assert!(tickets.begin().is_some());
    }

    #[test]
    fn what_the_user_left_does_not_come_back_with_the_next() {
        let mut tickets = Tickets::default();
        let left = tickets.begin().unwrap();
        tickets.stop();
        assert!(!tickets.is_wanted(left));
        let next = tickets.begin().unwrap();
        assert!(!tickets.claim(left));
        assert!(tickets.claim(next));
    }
}
