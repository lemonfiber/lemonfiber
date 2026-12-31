use std::sync::Arc;

use super::{OwedCheck, Owes, Shown};
use crate::doctor::{Category, Check as _, Verdict};

/// The secrets a test says are owed another.
struct Owing(Vec<(String, Shown)>);

impl Owes for Owing {
    fn owed(&self) -> Vec<(String, Shown)> {
        self.0.clone()
    }
}

/// What the check finds where `owed` is.
async fn found(owed: &[(&str, Shown)]) -> Vec<Verdict> {
    let owed = owed
        .iter()
        .map(|(name, owed)| ((*name).to_owned(), *owed))
        .collect();
    let check = OwedCheck::new(Arc::new(Owing(owed)));
    assert_eq!(check.category(), Category::Services);
    check
        .run()
        .await
        .into_iter()
        .map(|one| one.verdict)
        .collect()
}

/// What the check warns of where `owed` is, with everything it offers to do.
async fn said(owed: &[(&str, Shown)]) -> String {
    match found(owed).await.as_slice() {
        [Verdict::Warn(problem)] => format!("{problem:?}"),
        other => format!("not one warning: {other:?}"),
    }
}

#[tokio::test]
async fn nothing_owed_passes() {
    assert!(matches!(
        found(&[]).await.as_slice(),
        [Verdict::Pass { note: None }]
    ));
}

/// The next seed replaces one that is owed; one the server refused is not made again
/// unasked, so what the operator does instead is offered beside it.
#[tokio::test]
async fn a_password_not_replaced_is_named_with_what_replaces_it() {
    let owed = said(&[("IDENTITY_SOURCE_ADMIN_PASSWORD", Shown::Owed)]).await;
    assert!(owed.contains("IDENTITY_SOURCE_ADMIN_PASSWORD"));
    assert!(owed.contains("lemonfiber seed"));
    assert!(!owed.contains("config set"));

    let refused = said(&[("IDENTITY_SOURCE_ADMIN_PASSWORD", Shown::Refused)]).await;
    assert!(refused.contains("lemonfiber config set"));
    assert!(!refused.contains("lemonfiber seed"));

    let both = said(&[
        ("IDENTITY_SOURCE_ADMIN_PASSWORD", Shown::Refused),
        ("OTHER_ADMIN_PASSWORD", Shown::Owed),
    ])
    .await;
    assert!(both.contains("lemonfiber seed"));
    assert!(both.contains("lemonfiber config set"));
}
