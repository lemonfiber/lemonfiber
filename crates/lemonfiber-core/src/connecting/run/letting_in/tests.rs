use lemonfiber_fixtures::http::Answer;

use super::super::tests::{agreed, at, given_up, machine, serving, told, who, ID};
use crate::app::targets::connected::recorded;
use crate::app::Owning;
use crate::ports::service::LetIn;

/// An account lemonfiber asked for and never heard of is named as the server is given up.
#[tokio::test(start_paused = true)]
async fn an_account_asked_for_and_never_heard_of_is_named_on_giving_up() {
    let http = serving(who(ID, true), &[]);
    http.from_now(at("let_in"), vec![Answer::went_quiet("no answer")]);
    let ctx = machine("unheard", &http, &crate::test_support::egress::ran());
    assert!(agreed(&ctx).await.is_ok());
    assert!(told(&ctx, &Owning::LetIn(None)).await.is_err());
    let mark = recorded(&ctx).ok().flatten().map(|one| one.mark);

    let report = given_up(&ctx, &http).await;

    let left = report.ok().and_then(|one| one.leaving).map(|one| one.left);
    let left: Vec<String> = left.into_iter().flatten().map(|one| one.what).collect();
    assert_eq!(left, [format!("lemonfiber-{}", mark.unwrap_or_default())]);
}

#[tokio::test(start_paused = true)]
async fn an_account_that_was_not_made_is_not_named_on_giving_up() {
    let http = serving(who(ID, true), &[LetIn::Waiting {}, LetIn::NameTaken {}]);
    let ctx = machine("unmade", &http, &crate::test_support::egress::ran());
    assert!(agreed(&ctx).await.is_ok());
    assert!(told(&ctx, &Owning::LetIn(None)).await.is_ok());
    assert!(told(&ctx, &Owning::LetIn(None)).await.is_err());

    let report = given_up(&ctx, &http).await;

    let left = report.ok().and_then(|one| one.leaving).map(|one| one.left);
    assert_eq!(left, Some(Vec::new()));
}
