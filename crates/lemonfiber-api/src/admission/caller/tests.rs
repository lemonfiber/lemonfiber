use lemonfiber_core::keys::Scope;

use super::{speaking, Caller, Keyed};

/// A key for a member may have been made by the operator, so only a session speaks as them.
#[test]
fn a_run_is_spoken_by_a_member_only_on_a_session_of_their_own() {
    let ctx = lemonfiber_testing::a_context().build();
    let key = Caller::Key(Keyed {
        name: "home-assistant".to_owned(),
        scope: Scope::Member {
            id: "9".to_owned(),
            name: "carol".to_owned(),
        },
    });

    let carol = speaking(&ctx, &Caller::Member("9".to_owned()));
    assert_eq!(carol.speaking.as_deref(), Some("9"));
    for caller in [Caller::Machine, Caller::Operator, key] {
        assert_eq!(speaking(&carol, &caller).speaking, None, "{caller:?}");
    }
}
