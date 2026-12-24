//! Coming back at a time. One thread waits for all of them.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Instant;

/// Waits until it is dropped.
pub struct Clock(Sender<Option<Instant>>);

impl Clock {
    /// Calls `then` on a thread of its own at each time that is set.
    pub fn start(then: impl Fn() + Send + 'static) -> Clock {
        let (set, times) = channel();
        std::thread::spawn(move || wait(&times, then));
        Clock(set)
    }

    /// At that time and no other.
    pub fn set(&self, at: Option<Instant>) {
        self.0
            .send(at)
            .expect("the clock runs until this is dropped");
    }
}

fn wait(times: &Receiver<Option<Instant>>, then: impl Fn()) {
    let mut next = None;
    loop {
        let set = match next {
            None => times.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(at) => times.recv_timeout(Instant::saturating_duration_since(&at, Instant::now())),
        };
        match set {
            Ok(set) => next = set,
            Err(RecvTimeoutError::Timeout) => {
                next = None;
                then();
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const LONG: Duration = Duration::from_secs(10);

    #[test]
    fn comes_back_at_the_time_set_last_and_once() {
        let (tell, told) = channel();
        let clock = Clock::start(move || {
            let _ = tell.send(Instant::now());
        });
        let start = Instant::now();
        clock.set(Some(start + LONG * 6));
        clock.set(Some(start + Duration::from_millis(30)));
        let came = told.recv_timeout(LONG).expect("in time");
        assert!(came >= start + Duration::from_millis(30));
        let again = told.recv_timeout(Duration::from_millis(50));
        assert_eq!(again, Err(RecvTimeoutError::Timeout));
    }

    #[test]
    fn does_not_come_back_once_no_time_is_set() {
        let (tell, told) = channel();
        let (set, times) = channel();
        let clock = Clock(set);
        // The time has come already, and both are there before the clock looks.
        clock.set(Some(Instant::now()));
        clock.set(None);
        let (begin, begun) = channel();
        std::thread::spawn(move || {
            begin.send(()).unwrap();
            wait(&times, || {
                let _ = tell.send(());
            });
        });
        begun.recv().unwrap();
        let came = told.recv_timeout(Duration::from_millis(200));
        assert_eq!(came, Err(RecvTimeoutError::Timeout));
    }
}
