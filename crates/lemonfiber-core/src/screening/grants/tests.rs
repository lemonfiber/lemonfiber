use std::collections::BTreeSet;

use super::{forgot, forgotten, lapsed, opened, read, renewed, until, written, Grant, Kept};
use crate::test_support::a_context;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_manifest::Date;

fn day(text: &str) -> Date {
    Date::parse(text).unwrap_or(Date {
        year: 1970,
        month: 1,
        day: 1,
    })
}

#[test]
fn a_grant_lasts_thirty_days_from_the_day_it_was_renewed() {
    assert_eq!(
        until(day("2026-10-09")).map(written).as_deref(),
        Some("2026-11-08")
    );
    assert_eq!(
        until(day("2026-12-15")).map(written).as_deref(),
        Some("2027-01-14")
    );
}

#[test]
fn a_grant_lapses_only_once_its_thirty_days_are_past() {
    let kept: Kept = [
        ("fresh", "2026-10-09"),
        ("last-day", "2026-09-09"),
        ("gone", "2026-09-08"),
        ("torn", "yesterday"),
    ]
    .into_iter()
    .map(|(member, said)| {
        let grant = Grant {
            renewed: said.to_owned(),
            ..Grant::default()
        };
        (member.to_owned(), grant)
    })
    .collect();
    assert_eq!(lapsed(&kept, day("2026-10-09")), vec!["gone", "torn"]);
}

#[test]
fn a_renewal_is_kept_beside_the_configuration_and_a_removal_forgets_it() {
    let dir_scratch = Scratch::named("grants-kept");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let mut ctx = a_context().holding(dir_scratch).build();
    ctx.settings.env_file = Some(dir.join(".env"));

    let today = renewed(&ctx, "a7f3");
    assert_eq!(
        read(&ctx).get("a7f3").map(|grant| grant.renewed.clone()),
        Some(written(today))
    );
    let _ = opened(&ctx, "a7f3", "0a");
    let _ = renewed(&ctx, "a7f3");
    assert_eq!(
        read(&ctx).get("a7f3").map(|grant| grant.signed_in_as.len()),
        Some(1)
    );
    assert!(forgotten(&ctx, "a7f3"));
    assert!(forgotten(&ctx, "nobody"));
    assert!(read(&ctx).is_empty());
}

/// A client that speaks twice in a day writes the file once: the second renewal finds
/// the day already kept, and a session opened again under a kept id finds it kept, and
/// each leaves the file as it was.
#[test]
fn a_second_renewal_on_the_same_day_leaves_the_file_alone() {
    let dir_scratch = Scratch::named("grants-same-day");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let mut ctx = a_context().holding(dir_scratch).build();
    ctx.settings.env_file = Some(dir.join(".env"));
    let kept = dir.join("grants.json");
    let today = written(ctx.today());
    let as_written = format!(r#"{{"a7f3":{{"renewed":"{today}","signed_in_as":["0a"]}}}}"#);
    let _ = std::fs::write(&kept, &as_written);
    let _ = renewed(&ctx, "a7f3");
    let _ = opened(&ctx, "a7f3", "0a");
    assert_eq!(std::fs::read_to_string(&kept).ok(), Some(as_written));
}

#[test]
fn with_nowhere_to_keep_them_grants_are_neither_read_nor_written() {
    let ctx = a_context().build();
    let _ = renewed(&ctx, "a7f3");
    assert!(read(&ctx).is_empty());
    assert!(forgotten(&ctx, "a7f3"));
}

/// A grant as kept: renewed on `renewed`, keeping `ids`.
fn grant(renewed: &str, ids: &[&str]) -> Grant {
    Grant {
        renewed: renewed.to_owned(),
        signed_in_as: ids.iter().map(|id| (*id).to_owned()).collect(),
    }
}

/// Ada's grant alone, as kept.
fn adas(held: Grant) -> Kept {
    [("a7f3".to_owned(), held)].into_iter().collect()
}

fn ids(of: &[&str]) -> BTreeSet<String> {
    of.iter().map(|id| (*id).to_owned()).collect()
}

#[test]
fn an_id_opened_while_the_sessions_were_being_ended_is_kept() {
    let asked = grant("2020-01-01", &["0a"]);
    let mut kept = adas(grant("2020-01-01", &["0a", "0b"]));
    assert!(forgot(
        &mut kept,
        "a7f3",
        &asked,
        &ids(&["0a"]),
        day("2026-10-09")
    ));
    assert_eq!(kept, adas(grant("2020-01-01", &["0b"])));
}

#[test]
fn a_grant_renewed_while_its_sessions_were_being_ended_keeps_every_id() {
    let asked = grant("2020-01-01", &["0a", "0b"]);
    let mut kept = adas(grant("2026-10-09", &["0a", "0b"]));
    assert!(!forgot(
        &mut kept,
        "a7f3",
        &asked,
        &ids(&["0a", "0b"]),
        day("2026-10-09")
    ));
    assert_eq!(kept, adas(grant("2026-10-09", &["0a", "0b"])));
}

#[test]
fn a_grant_is_forgotten_with_its_last_id_only_once_it_ran_out() {
    let lapsed_one = grant("2020-01-01", &["0a"]);
    let mut kept = adas(lapsed_one.clone());
    assert!(forgot(
        &mut kept,
        "a7f3",
        &lapsed_one,
        &ids(&["0a"]),
        day("2026-10-09")
    ));
    assert!(kept.is_empty());

    let held = grant("2026-10-09", &["0a"]);
    let mut kept = adas(held.clone());
    assert!(forgot(
        &mut kept,
        "a7f3",
        &held,
        &ids(&["0a"]),
        day("2026-10-09")
    ));
    assert_eq!(kept, adas(grant("2026-10-09", &[])));

    let mut gone = Kept::new();
    assert!(!forgot(
        &mut gone,
        "a7f3",
        &held,
        &ids(&["0a"]),
        day("2026-10-09")
    ));
    assert!(gone.is_empty());
}

#[test]
fn an_id_not_confirmed_ended_is_kept() {
    let asked = grant("2020-01-01", &["0a", "0b"]);
    let mut kept = adas(asked.clone());
    assert!(forgot(
        &mut kept,
        "a7f3",
        &asked,
        &ids(&["0a"]),
        day("2026-10-09")
    ));
    assert_eq!(kept, adas(grant("2020-01-01", &["0b"])));
    let mut unmoved = adas(asked.clone());
    assert!(!forgot(
        &mut unmoved,
        "a7f3",
        &asked,
        &BTreeSet::new(),
        day("2026-10-09")
    ));
    assert_eq!(unmoved, adas(asked));
}

/// A file kept in the shape that held only each member's day reads as no grant kept.
#[test]
fn grants_kept_as_days_alone_read_as_nothing_kept() {
    let dir_scratch = Scratch::named("grants-days-alone");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let mut ctx = a_context().holding(dir_scratch).build();
    ctx.settings.env_file = Some(dir.join(".env"));
    let _ = std::fs::write(dir.join("grants.json"), r#"{"a7f3":"2026-10-09"}"#);
    assert!(read(&ctx).is_empty());
}

/// A grant is said forgotten only where what is kept could be read and written.
#[test]
fn a_grant_that_cannot_be_read_is_never_said_forgotten() {
    let dir = lemonfiber_fixtures::scratch::Scratch::named("grants-unread");
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.env_file = Some(dir.join(".env"));
    let kept = crate::app::targets::beside_env(&ctx, super::KEPT).unwrap_or_default();
    assert!(forgotten(&ctx, "a7f3"), "nothing was ever kept");

    assert!(std::fs::create_dir_all(kept.parent().unwrap_or(&kept)).is_ok());
    assert!(std::fs::write(&kept, "not a record").is_ok());
    assert!(!forgotten(&ctx, "a7f3"));

    assert!(std::fs::remove_file(&kept).is_ok());
    assert!(std::fs::create_dir(&kept).is_ok());
    assert!(!forgotten(&ctx, "a7f3"));
}

/// The grants are one of lemonfiber's own files: a link or a pipe at their name is neither read
/// nor waited on, and the member is said to be kept still.
#[cfg(unix)]
#[test]
fn a_link_or_a_pipe_in_place_of_the_grants_is_never_read() {
    let dir_scratch = Scratch::new("grants-led");
    let dir = dir_scratch.to_path_buf();
    let outside = dir.join("outside");
    assert!(std::fs::write(&outside, "{}").is_ok());
    let home = dir.join("home");
    assert!(std::fs::create_dir(&home).is_ok());
    let kept = home.join("grants.json");
    lemonfiber_platform::fs::settle_root(&home);
    let mut ctx = a_context().holding(dir_scratch).build();
    ctx.settings.env_file = Some(home.join(".env"));

    assert!(std::os::unix::fs::symlink(&outside, &kept).is_ok());
    assert!(!forgotten(&ctx, "a7f3"));
    assert!(std::fs::remove_file(&kept).is_ok());
    let piped = std::process::Command::new("mkfifo").arg(&kept).status();
    assert!(piped.is_ok_and(|ended| ended.success()));
    assert!(!forgotten(&ctx, "a7f3"));
}
