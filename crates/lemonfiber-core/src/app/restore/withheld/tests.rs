use std::path::Path;

use lemonfiber_fixtures::scratch::Scratch;

use super::archived::Files;
use super::{held, kept_out, returning, Differs, Kind, Outcome, Was, NO_RECORD};
use crate::instant::Instant;
use crate::plugin::Register;
use crate::test_support::letting::{a_renderer, a_renderer_let_through, RENDERER};

const NOW: Instant = Instant::from_seconds(1_800_000_000);

/// The record of what is installed holding `one`.
fn register(one: crate::plugin::Installed) -> String {
    let mut register = Register::empty();
    assert!(register.record(one).is_ok());
    register.to_json().unwrap_or_default()
}

/// Write `text` as `name` beneath `dir`.
fn write(dir: &Path, name: &str, text: &str) {
    assert!(std::fs::create_dir_all(dir).is_ok());
    assert!(std::fs::write(dir.join(name), text).is_ok());
}

/// A backup's own files, each with what it holds.
fn backup(files: &[(&str, &str)]) -> Files {
    let held = files.iter();
    held.map(|(name, text)| ((*name).to_owned(), text.as_bytes().to_vec()))
        .collect()
}

#[test]
fn what_differs_is_one_row_a_kind_and_nothing_else_is_said() {
    let scratch = Scratch::new("withheld-rows");
    let config = scratch.path();
    write(config, "plugins.json", &register(a_renderer()));
    write(config, ".env", "SONARR_API_KEY=new\nLAN_BIND=127.0.0.1\n");
    write(config, "secrets.json", "{}");
    let then = backup(&[
        ("plugins.json", &register(a_renderer_let_through())),
        (".env", "SONARR_API_KEY=old\nLAN_BIND=127.0.0.1\n"),
        (
            "secrets.json",
            r#"{"held":{"charts.key":{"value":"a","from":"minted","at":1}}}"#,
        ),
    ]);

    let rows = returning(config, &then, NOW);

    let said: Vec<_> = rows
        .iter()
        .map(|one| {
            (
                one.kind,
                one.differs,
                one.outcome,
                one.names.len(),
                one.count,
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            (Kind::Permissions, Differs::Yes, Outcome::StaysOut, 2, None),
            (Kind::Credentials, Differs::Yes, Outcome::ComesBack, 2, None),
        ]
    );
    assert!(rows.iter().all(|one| one.why.is_none()));
    let words: Vec<String> = rows.iter().flat_map(super::Returning::words).collect();
    let words = words.join(" ");
    assert!(words.contains("SONARR_API_KEY"), "{words}");
    assert!(!words.contains("old"), "{words}");
}

/// On a machine that keeps no record of its own nothing is kept out by guessing, and what would
/// come back is named with why.
#[test]
fn what_cannot_be_told_comes_back_and_says_why() {
    let scratch = Scratch::new("withheld-untold");
    let config = scratch.path();
    let then = backup(&[
        ("plugins.json", &register(a_renderer_let_through())),
        ("invitations.json", "{}"),
        ("secrets.json", "{"),
        (".env", "SONARR_API_KEY=old\n"),
    ]);

    let rows = returning(config, &then, NOW);

    let kinds: Vec<Kind> = rows.iter().map(|one| one.kind).collect();
    assert_eq!(
        kinds,
        [Kind::Permissions, Kind::Credentials, Kind::Exposure]
    );
    for one in &rows {
        assert_eq!(
            (one.differs, one.outcome),
            (Differs::Untold, Outcome::ComesBack)
        );
        assert_eq!(one.why.as_deref(), Some(NO_RECORD));
        assert!(one.names.iter().all(|one| one.was == Was::Untold));
    }

    write(config, "secrets.json", "{}");
    write(config, "invitations.json", "[");
    std::fs::create_dir_all(config.join("plugins.json")).unwrap_or_default();
    write(config, ".env", "SONARR_API_KEY=old\n");
    let rows = returning(config, &then, NOW);
    let whys: Vec<(Kind, bool)> = rows
        .iter()
        .map(|one| {
            let why = one.why.as_deref().unwrap_or_default();
            (one.kind, why.contains("backup's own record"))
        })
        .collect();
    assert_eq!(
        whys,
        [(Kind::Permissions, false), (Kind::Credentials, true)]
    );
}

#[test]
fn a_counted_kind_says_how_many() {
    let scratch = Scratch::new("withheld-counted");
    write(scratch.path(), "invitations.json", "{}");
    let offer = serde_json::json!({ "anna": {
        "offered": NOW, "lapses": Instant::from_seconds(NOW.seconds() + 60)
    } });
    let then = backup(&[("invitations.json", &offer.to_string())]);

    let rows = returning(scratch.path(), &then, NOW);

    assert_eq!(rows.first().and_then(|one| one.count), Some(1));
}

/// The copy is corrected before it takes its place: a permission taken away since is not in it,
/// what comes back is as the backup has it, and what cannot be told is left alone.
#[test]
fn what_was_taken_away_is_left_out_of_the_copy_and_the_rest_is_not() {
    let scratch = Scratch::new("withheld-copy");
    let (config, staged) = (scratch.path().join("config"), scratch.path().join("copy"));
    write(&config, "plugins.json", &register(a_renderer()));
    write(&config, ".env", "SONARR_API_KEY=new\n");
    write(&config, "push-endpoints.json", "[");
    write(&staged, "plugins.json", &register(a_renderer_let_through()));
    write(&staged, ".env", "SONARR_API_KEY=old\n");
    write(&staged, "push-endpoints.json", "{\"endpoints\":[]}");
    write(&staged, "invitations.json", "{}");

    assert!(kept_out(&config, &staged, NOW).is_ok());

    let read = |name: &str| std::fs::read_to_string(staged.join(name)).unwrap_or_default();
    let register = Register::parse(&read("plugins.json")).ok();
    let granted = register.and_then(|one| one.holds(RENDERER).map(|one| one.granted.len()));
    assert_eq!(granted, Some(0));
    assert_eq!(read(".env"), "SONARR_API_KEY=old\n");
    assert_eq!(read("push-endpoints.json"), "{\"endpoints\":[]}");
    assert_eq!(read("invitations.json"), "{}");
}

#[test]
fn a_copy_that_cannot_be_read_back_refuses_the_restore() {
    let scratch = Scratch::new("withheld-unread");
    let staged = scratch.path().join("copy");
    assert!(std::fs::create_dir_all(staged.join("plugins.json")).is_ok());

    let refused = kept_out(scratch.path(), &staged, NOW).err();

    let said = refused.map(|why| format!("{why:?}")).unwrap_or_default();
    assert!(said.contains("plugins.json"), "{said}");
    assert!(held(&staged.join("nothing")).is_ok_and(|held| held.is_none()));
}
