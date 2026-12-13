//! Who may replace the certificate paired phones pin.

use lemonfiber_core::app::Command;

use super::super::{may, Door, Permitted};
use super::{key, member, ASKING};
use crate::admission::Caller;

/// Replacing the certificate phones pin is the operator's, from a session or the machine:
/// refused to a member, to a key of either scope by its scope, and to a member's key.
#[test]
fn replacing_the_certificate_phones_pin_is_the_operators_alone() {
    use lemonfiber_core::companion::Asked;
    use lemonfiber_core::keys::Scope;
    let replacing = || {
        Command::Companion(Asked::Certificate {
            agreement: Some("00000000".to_owned()),
            from: None,
        })
    };
    for operator in [Caller::Operator, Caller::Machine] {
        assert_eq!(
            may(&operator, Door::Acting, replacing()),
            Permitted::This(replacing())
        );
    }
    assert_eq!(
        may(&member(), Door::Acting, replacing()),
        Permitted::Nothing
    );
    for scope in [Scope::Act, Scope::Read] {
        assert_eq!(
            may(&key(scope.clone()), Door::Acting, replacing()),
            Permitted::NotForAKey(scope.written())
        );
    }
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    assert_eq!(may(&theirs, Door::Acting, replacing()), Permitted::Nothing);
}
