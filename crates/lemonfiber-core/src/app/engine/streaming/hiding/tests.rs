use super::{Hiding, UNREAD};
use crate::app::Ctx;
use crate::config::paths::SECRETS;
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
