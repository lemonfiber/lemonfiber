use lemonfiber_core::app::Command;
use lemonfiber_core::keys::Scope;

use super::{key, may, member, Door, Permitted, ASKING};

/// An undo can name who changed their password since, so its answer is the operator's alone: no
/// member and no key is let ask for one.
#[test]
fn an_undo_is_the_operators_alone() {
    let undo = || Command::Undo { run: None };
    for door in [Door::Reading, Door::Acting] {
        assert_eq!(may(&member(), door, undo()), Permitted::Nothing);
        let theirs = key(Scope::Member {
            id: ASKING.to_owned(),
            name: "Ada".to_owned(),
        });
        assert_eq!(may(&theirs, door, undo()), Permitted::Nothing);
    }
    for scope in [Scope::Read, Scope::Act] {
        let refused = may(&key(scope.clone()), Door::Acting, undo());
        assert_eq!(refused, Permitted::NotForAKey(scope.written()));
    }
}
