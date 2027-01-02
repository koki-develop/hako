//! Hands on several features as one. Each is held until the next Hako has all of them, so
//! that either all change hands or none. No Tauri types.

use super::{Give, Handed, Pipes};
use crate::support::handover::Features;

/// A feature: its name, and how it hands on what it has ([`super::Feature::hand_on`]).
pub type Each<'a> = (&'static str, Box<dyn Fn(Give) -> Handed + 'a>);

/// Has `give` give what each has to give, by its name.
pub fn all(each: &[Each], give: &mut dyn FnMut(Features, Pipes) -> Handed) -> Handed {
    rest(each, &Features::new(), None, give)
}

/// The same, with what those before had to give.
fn rest(
    each: &[Each],
    before: &Features,
    pipes: Pipes,
    give: &mut dyn FnMut(Features, Pipes) -> Handed,
) -> Handed {
    let Some(((name, hand_on), each)) = each.split_first() else {
        return give(before.clone(), pipes);
    };
    hand_on(&mut |what, own| {
        // The next Hako gets one pair, and would not know whose another one is.
        if pipes.is_some() && own.is_some() {
            return Err(format!("{name} is not the only one with pipes"));
        }
        let mut given = before.clone();
        given.insert((*name).into(), what);
        rest(each, &given, own.or(pipes), give)
    })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::fs::File;

    use serde_json::{Value, json};

    use super::*;

    /// Hands on `bots`, which has pipes, and `other`, and says what each did in turn.
    fn hand_on(
        other: impl Fn(Give) -> Handed,
        give: &mut dyn FnMut(Features, Pipes) -> Handed,
    ) -> (Handed, Vec<&'static str>) {
        let did = RefCell::new(Vec::new());
        let does = |what: &'static str| did.borrow_mut().push(what);
        let null = File::open("/dev/null").unwrap();
        let bots = |give: Give| {
            does("the Bots are held");
            let given = give(json!(1), Some([&null, &null]));
            does(if given.is_ok() {
                "the Bots are gone"
            } else {
                "the Bots go on"
            });
            given
        };
        let each: [Each; 2] = [("bots", Box::new(bots)), ("other", Box::new(other))];
        let handed = all(&each, &mut |given, pipes| {
            does("all is given");
            give(given, pipes)
        });
        (handed, did.take())
    }

    #[test]
    fn holds_each_until_the_next_hako_has_all_of_them() {
        let (handed, did) = hand_on(|give| give(json!({ "a": 2 }), None), &mut |given, pipes| {
            assert_eq!(
                Value::Object(given),
                json!({ "bots": 1, "other": { "a": 2 } })
            );
            assert!(pipes.is_some());
            Ok(())
        });
        assert_eq!(handed, Ok(()));
        let expected = ["the Bots are held", "all is given", "the Bots are gone"];
        assert_eq!(did, expected);
    }

    #[test]
    fn all_go_on_when_one_cannot_be_handed_on_or_the_next_hako_does_not_take_them() {
        let (handed, did) = hand_on(|_| Err("busy".into()), &mut |_, _| Ok(()));
        assert_eq!(handed, Err("busy".into()));
        assert_eq!(did, ["the Bots are held", "the Bots go on"]);

        let null = File::open("/dev/null").unwrap();
        let with_pipes = |give: Give| give(json!(2), Some([&null, &null]));
        let (handed, did) = hand_on(with_pipes, &mut |_, _| Ok(()));
        assert!(handed.is_err());
        assert_eq!(did, ["the Bots are held", "the Bots go on"]);

        let (handed, did) = hand_on(|give| give(json!(2), None), &mut |_, _| Err("no".into()));
        assert_eq!(handed, Err("no".into()));
        assert_eq!(did.last(), Some(&"the Bots go on"));
    }

    #[test]
    fn gives_nothing_when_there_is_no_feature() {
        let handed = all(&[], &mut |given, pipes| {
            assert!(given.is_empty() && pipes.is_none());
            Ok(())
        });
        assert_eq!(handed, Ok(()));
    }
}
