use std::sync::Arc;

use super::{kept, line, said, Record, RECORD};
use crate::app::Ctx;
use crate::config::Settings;
use crate::seed::{Report, State, Wiring};
use crate::test_support::{a_context, Holds as _};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::scratch::Scratch;

/// A context keeping its records beside an environment file named for `name`.
fn keeping(name: &str) -> Ctx {
    let scratch = Scratch::new(name);
    let settings = Settings {
        env_file: Some(scratch.path().join(".env")),
        ..Settings::default()
    };
    a_context().settings(settings).build().holding(scratch)
}

/// A pass that made one connection and left `left` to be made.
fn passed(left: usize, rehearsed: bool) -> Report {
    let made = std::iter::once(State::Wired);
    let skipped = std::iter::repeat_n(
        State::Skipped {
            reason: "not answering".to_owned(),
        },
        left,
    );
    Report {
        wirings: made
            .chain(skipped)
            .map(|state| Wiring::settled("one to another".to_owned(), state))
            .collect(),
        rehearsed,
        ..Report::default()
    }
}

/// What a start says of `ctx`'s last wiring.
async fn heard(ctx: &mut Ctx) -> Vec<String> {
    let heard = Arc::new(Heard::default());
    ctx.narrator = heard.clone();
    said(ctx).await;
    heard.said()
}

#[tokio::test]
async fn a_start_says_what_the_last_wiring_left_until_one_leaves_nothing() {
    let mut ctx = keeping("unconnected-said");
    assert!(heard(&mut ctx).await.is_empty(), "nothing was ever wired");

    kept(&ctx, &passed(2, false));
    let told = heard(&mut ctx).await;
    assert!(
        matches!(told.as_slice(), [one] if one.contains("2 connections") && one.contains("run lemonfiber seed to")),
        "{told:?}"
    );

    kept(&ctx, &passed(0, false));
    assert!(heard(&mut ctx).await.is_empty(), "everything is connected");
}

#[test]
fn a_rehearsed_wiring_is_not_kept() {
    let ctx = keeping("unconnected-rehearsed");
    kept(&ctx, &passed(1, true));
    let record: Record = crate::app::record::beside(&ctx, RECORD);
    assert_eq!(record, Record::default());
}

#[test]
fn one_connection_is_said_as_one() {
    assert!(line(1).is_some_and(|said| said.starts_with("1 connection between")));
    assert_eq!(line(0), None);
}
