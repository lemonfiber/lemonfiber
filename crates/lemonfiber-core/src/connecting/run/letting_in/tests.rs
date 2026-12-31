use lemonfiber_fixtures::http::Answer;

use super::super::tests::{agreed, at, given_up, machine, serving, told, who, ID};
use crate::app::targets::connected::{recorded, Account, Connected};
use crate::app::Owning;
use crate::error::codes::connect as codes;
use crate::error::Code;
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

/// What another run does to the record.
type Change = fn(&mut Connected);

/// An account is asked for only at the server that is connected, while nobody leaves it and
/// nobody was let in to it already.
#[tokio::test(start_paused = true)]
async fn an_account_is_asked_for_only_while_the_same_connection_stands() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("as-before", &http, &crate::test_support::egress::ran());
    let asking = |server| super::asking_for(&ctx, server, "lemonfiber-a1b2c3");
    let refused = |server| asking(server).err().map(|why| why.code);
    let asked = || {
        recorded(&ctx)
            .ok()
            .flatten()
            .map(|one| one.letting_in.len())
    };
    assert_eq!(refused(ID), Some(codes::NOT_CONNECTED));

    assert!(agreed(&ctx).await.is_ok());
    assert!(asking(ID).is_ok());
    assert_eq!(asked(), Some(1));
    assert_eq!(refused("another"), Some(codes::ALREADY_CONNECTED));
    let changes: [(Change, Code); 3] = [
        (|one| one.account = Some(own()), codes::ALREADY_CONNECTED),
        (
            |one| (one.account, one.leaving) = (None, Some(Vec::new())),
            codes::ALREADY_CONNECTED,
        ),
        (
            |one| (one.leaving, one.returning) = (None, true),
            codes::OURS_NOT_BACK,
        ),
    ];
    for (change, code) in changes {
        assert!(super::super::changed(&ctx, &mut |one| change(one)).is_ok());
        assert_eq!(refused(ID), Some(code));
        assert_eq!(asked(), Some(1));
    }
}

/// The account of lemonfiber's own there.
fn own() -> Account {
    Account {
        name: "lemonfiber-a1b2c3".to_owned(),
        id: "ours".to_owned(),
    }
}
