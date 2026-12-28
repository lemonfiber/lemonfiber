use super::{verdict, Shown};
use crate::doctor::Verdict;

/// What a warning over `owed` says, with everything it offers to do.
fn said(owed: &[(String, Shown)]) -> String {
    match verdict(owed) {
        Verdict::Warn(problem) => format!("{problem:?}"),
        other => format!("not a warning: {other:?}"),
    }
}

#[test]
fn nothing_owed_passes() {
    assert!(matches!(verdict(&[]), Verdict::Pass { note: None }));
}

/// The next seed replaces one that is owed; one the server refused is not made again
/// unasked, so what the operator does instead is offered beside it.
#[test]
fn a_password_not_replaced_is_named_with_what_replaces_it() {
    let owed = said(&[("IDENTITY_SOURCE_ADMIN_PASSWORD".to_owned(), Shown::Owed)]);
    assert!(owed.contains("IDENTITY_SOURCE_ADMIN_PASSWORD"), "{owed}");
    assert!(owed.contains("lemonfiber seed"), "{owed}");
    assert!(!owed.contains("config set"), "{owed}");

    let refused = said(&[("IDENTITY_SOURCE_ADMIN_PASSWORD".to_owned(), Shown::Refused)]);
    assert!(refused.contains("lemonfiber config set"), "{refused}");
}
