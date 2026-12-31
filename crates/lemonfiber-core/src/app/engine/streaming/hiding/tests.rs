use std::sync::Arc;
use std::time::Duration;

use super::{Hiding, AGAIN, UNREAD};
use crate::app::Ctx;
use crate::config::paths::SECRETS;
use crate::ports::docker::{LogLine, Stream};
use crate::test_support::a_context;
use lemonfiber_fixtures::scratch::Scratch;

/// A context whose secret store is beside an environment file in a directory of its own.
fn keeping(name: &str) -> (Scratch, Ctx) {
    let dir = Scratch::new(name);
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(dir.join(".env")),
            ..crate::config::Settings::default()
        })
        .build();
    (dir, ctx)
}

/// `value` stored under `name`.
fn stored(ctx: &Ctx, name: &str, value: &str) {
    let store = crate::settings::secrets_at(ctx).unwrap_or_default();
    assert!(crate::settings::lapsing(&store, name, value, 1).is_ok());
}

/// **A secret stored while a log is read is hidden from the next line**, and one it replaced
/// stays hidden.
#[test]
fn a_secret_stored_while_a_log_is_read_is_hidden_from_the_next_line() {
    let (_dir, ctx) = keeping("hiding-stored");
    let mut hiding = Hiding::new();
    let line = "signed in with first-of-two, then with the-second-one";

    assert_eq!(hiding.renewed(&ctx), None);
    assert_eq!(hiding.shown(line), line);

    stored(&ctx, "server:key", "first-of-two");
    assert_eq!(hiding.renewed(&ctx), None);
    assert_eq!(
        hiding.shown(line),
        "signed in with <withheld>, then with the-second-one"
    );

    stored(&ctx, "server:key", "the-second-one");
    assert_eq!(hiding.renewed(&ctx), None);
    assert_eq!(
        hiding.shown(line),
        "signed in with <withheld>, then with <withheld>"
    );
}

/// **The secret of an invitation's address is hidden from every line**, though the store holds
/// none.
#[test]
fn an_invitations_secret_is_hidden_from_a_line_the_store_knows_nothing_of() {
    let (_dir, ctx) = keeping("hiding-invitation");
    let mut hiding = Hiding::new();
    assert_eq!(hiding.renewed(&ctx), None);

    assert_eq!(
        hiding.shown("failed [192.0.2.7:4312 - /invitation/Ab-c_9dE-f_3/password]: nil"),
        "failed [192.0.2.7:4312 - /invitation/<withheld>/password]: nil"
    );
}

/// **A reader is told once that the lines are withheld**, each of them whole, for as long as
/// the store cannot be read, and reads on once it can.
#[test]
fn a_store_that_cannot_be_read_is_said_once_and_hides_every_line_whole() {
    let (dir, ctx) = keeping("hiding-unread");
    let store = dir.join(SECRETS);
    assert!(std::fs::create_dir_all(&store).is_ok());
    let mut hiding = Hiding::new();

    let told = hiding.renewed(&ctx);
    assert_eq!(
        told.map(|line| (line.service, line.line)),
        Some((crate::PRODUCT.to_owned(), UNREAD.to_owned()))
    );
    assert_eq!(hiding.renewed(&ctx), None, "said once");
    assert_eq!(hiding.shown("a line"), "<withheld>");

    assert!(std::fs::remove_dir(&store).is_ok());
    assert_eq!(hiding.renewed(&ctx), None);
    assert_eq!(hiding.shown("a line"), "a line");

    assert!(std::fs::create_dir_all(&store).is_ok());
    assert!(hiding.renewed(&ctx).is_some(), "said again");
}

/// What a follow hands on where a secret held as the first of `values` is replaced by each
/// next one while nothing is written, `apart` from one another, and one line then quotes
/// them all.
async fn quoted_after(name: &str, values: &[&str], apart: Duration) -> Vec<String> {
    let (_dir, ctx) = keeping(name);
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = ctx.with_narrator(heard.clone());
    let (sender, lines) = tokio::sync::mpsc::channel(1);
    let mut values_in_turn = values.iter();
    if let Some(first) = values_in_turn.next() {
        stored(&ctx, "server:key", first);
    }
    let mut hiding = Hiding::new();
    assert_eq!(hiding.renewed(&ctx), None);

    let (seen, ()) = tokio::join!(hiding.handed_on(&ctx, lines), async {
        for value in values_in_turn {
            stored(&ctx, "server:key", value);
            tokio::time::sleep(apart).await;
        }
        let said = LogLine {
            service: "server".to_owned(),
            stream: Stream::Stdout,
            stamped: None,
            line: values.join(", "),
        };
        assert!(sender.send(said).await.is_ok());
        drop(sender);
    });

    assert_eq!(seen, 1);
    heard.log_lines()
}

/// **A value replaced on a service that has said nothing is hidden from its first line**, and
/// so is one stored and replaced again between two lines.
#[tokio::test(start_paused = true)]
async fn a_value_replaced_while_nothing_is_written_is_hidden_from_the_next_line() {
    let replaced = quoted_after(
        "hiding-quiet",
        &["first-of-two", "the-second-one"],
        Duration::ZERO,
    );
    assert_eq!(replaced.await, ["<withheld>, <withheld>"]);

    let twice = quoted_after(
        "hiding-quiet-twice",
        &["first-of-three", "the-one-between", "the-third-one"],
        AGAIN * 2,
    );
    assert_eq!(twice.await, ["<withheld>, <withheld>, <withheld>"]);
}

/// **A store that stops being readable while nothing is written is said then**, not with the
/// next line.
#[tokio::test(start_paused = true)]
async fn a_store_lost_while_nothing_is_written_is_said_before_the_next_line() {
    let (dir, ctx) = keeping("hiding-lost");
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = ctx.with_narrator(heard.clone());
    let (sender, lines) = tokio::sync::mpsc::channel(1);
    let mut hiding = Hiding::new();
    assert_eq!(hiding.renewed(&ctx), None);

    let (seen, ()) = tokio::join!(hiding.handed_on(&ctx, lines), async {
        assert!(std::fs::create_dir_all(dir.join(SECRETS)).is_ok());
        tokio::time::sleep(AGAIN * 2).await;
        assert_eq!(heard.log_lines(), [UNREAD]);
        drop(sender);
    });

    assert_eq!(seen, 0);
}
