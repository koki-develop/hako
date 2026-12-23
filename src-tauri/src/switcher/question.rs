//! macOS asks the user about an app that takes pictures of the screen a second time: not
//! as they give the permission, but once the app takes its first one, over whatever they
//! do then. It would close the first list, so Hako takes a picture nobody sees as soon as
//! it has the permission. The picture comes without waiting for the user: one who does not
//! allow it is led to System Settings, to take the permission back. Pure, no Tauri types.

#[derive(Debug, PartialEq, Eq)]
pub enum Do {
    Nothing,
    /// Take the picture that has macOS ask.
    Ask,
    /// The permission is gone: macOS is to ask once it is given again.
    Forget,
}

#[derive(Debug, Default)]
pub struct Question {
    /// Whether Hako had the permission when it was last read, and so took the picture.
    given: bool,
}

impl Question {
    /// The permission was read. `asked` is whether macOS asked since it was given, which is
    /// kept while Hako does not run.
    pub fn read(&mut self, given: bool, asked: bool) -> Do {
        let was_given = std::mem::replace(&mut self.given, given);
        match (given, asked) {
            (true, false) if !was_given => Do::Ask,
            (false, true) => Do::Forget,
            _ => Do::Nothing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_asks_once_as_soon_as_the_permission_is_given() {
        let mut question = Question::default();
        assert_eq!(question.read(false, false), Do::Nothing);
        assert_eq!(question.read(true, false), Do::Ask);
        // The picture has not come yet, and then did.
        assert_eq!(question.read(true, false), Do::Nothing);
        assert_eq!(question.read(true, true), Do::Nothing);
    }

    #[test]
    fn macos_asks_as_hako_starts_only_when_it_has_not_since_the_permission_was_given() {
        assert_eq!(Question::default().read(true, false), Do::Ask);
        assert_eq!(Question::default().read(true, true), Do::Nothing);
    }

    #[test]
    fn macos_asks_again_once_the_permission_was_taken_back() {
        let mut question = Question::default();
        assert_eq!(question.read(true, true), Do::Nothing);
        assert_eq!(question.read(false, true), Do::Forget);
        assert_eq!(question.read(false, false), Do::Nothing);
        assert_eq!(question.read(true, false), Do::Ask);
    }
}
