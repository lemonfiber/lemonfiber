//! An undo over older data that holds lemonfiber's own account with another password, or none.

use lemonfiber_fixtures::http::Fake;

use super::{house, keeping_out, recorded};
use crate::app::staying::Staying;
use crate::ports::service::{Member, Signed};
use crate::test_support::media;

/// Where the older data does not open to lemonfiber's own account with the password held for
/// it, that is said, and only where the service says so of a password lemonfiber holds.
#[tokio::test(start_paused = true)]
async fn lemonfibers_own_account_that_does_not_open_lets_nobody_in() {
    let wrong = || media::answered(&None::<Member>);
    for (name, holds, answer, said) in [
        ("closed-own", true, wrong(), true),
        ("closed-own-unsaid", true, media::refusing(), false),
        ("closed-own-none", false, wrong(), false),
    ] {
        let (ctx, _) = house(name, true);
        assert!(!holds || recorded(&ctx, "held-now"));
        let http = Fake::by_path_in_turn(vec![
            (media::identity("household"), vec![media::refusing()]),
            (media::identity("whoever"), vec![answer]),
        ]);
        let ctx = ctx.with_http(http.clone());

        let came = keeping_out(&ctx, &Staying::default()).await;

        let (came, out) = came.unwrap_or_else(|| unreachable!("the media server is installed"));
        let why = came.err().unwrap_or_default();
        assert_eq!(why.starts_with("the account admin, which"), said, "{why}");
        assert_eq!(why.contains("did not answer"), !said, "{why}");
        assert_eq!(out.is_lasting, said);
        let given = signed_in_with(&http);
        let looked: &[&str] = match (holds, said) {
            (true, true) => &["held-now", "held-now", ""],
            (true, false) => &["held-now"],
            (false, _) => &[],
        };
        assert_eq!(given, looked);
        assert!(signs_in_as_itself(&http));
    }
}

/// Every password the media server's administrator was signed in with, in order.
fn signed_in_with(http: &Fake) -> Vec<String> {
    media::asked(&http.requests(), "whoever")
        .iter()
        .filter_map(|asked| asked.get("password")?.as_str().map(str::to_owned))
        .collect()
}

/// Whether each sign-in to try a password names the device kept for that, never the one the
/// adapter's own session is under, which such a sign-in would end.
fn signs_in_as_itself(http: &Fake) -> bool {
    let asked = media::asked(&http.requests(), "whoever");
    let device = |one: &serde_json::Value| one.get("device")?.as_str().map(str::to_owned);
    asked
        .iter()
        .all(|one| device(one).as_deref() == Some(crate::config::PROVING_DEVICE))
}

/// Where the older data holds lemonfiber's own account without a password, it is given the one
/// held before anybody is kept out, and the undo goes on.
#[tokio::test(start_paused = true)]
async fn lemonfibers_own_account_without_a_password_is_given_the_one_held_and_the_undo_goes_on() {
    let wrong = || media::answered(&None::<Member>);
    let opens = || {
        media::answered(&Some(Signed {
            id: "own".to_owned(),
            token: "a-token".to_owned(),
        }))
    };
    let (ctx, _) = house("closed-own-given", true);
    assert!(recorded(&ctx, "held-now"));
    let bea = media::member("b8e4", "Bea", true);
    let http = Fake::by_path_in_turn(vec![
        (
            media::identity("household"),
            vec![media::refusing(), media::answered(&[bea])],
        ),
        (
            media::identity("whoever"),
            vec![wrong(), wrong(), opens(), wrong(), opens()],
        ),
        (
            media::identity("replace_admin_password"),
            vec![media::answered(&())],
        ),
        (media::identity("withdraw"), vec![media::answered(&())]),
    ]);
    let ctx = ctx.with_http(http.clone());
    let staying = Staying {
        now: None,
        removed: vec!["b8e4".to_owned()],
        ..Staying::default()
    };

    let came = keeping_out(&ctx, &staying).await;

    assert_eq!(came.map(|(came, _)| came), Some(Ok(())));
    assert_eq!(
        signed_in_with(&http),
        ["held-now", "held-now", "", "", "held-now"]
    );
    assert!(signs_in_as_itself(&http));
    let place = |operation| {
        let at = media::identity(operation);
        http.requests().iter().position(|one| one.url.ends_with(at))
    };
    assert!(place("replace_admin_password") < place("withdraw"));
    assert_eq!(media::asked_about(&http.requests(), "withdraw"), ["b8e4"]);
}
