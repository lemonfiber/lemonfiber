use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_pin::sha256;
use lemonfiber_ports::random::Random;

use super::{known_by, Book, Calls, Met, Why};
use crate::proof::number;
use crate::tests::fixtures::{offered, Said, Tested, HERE, ONCE, UNTIL};
use crate::wire::{Hello, Runs, Told, PROTOCOL};

/// What the certificate of these tests is known by.
const CERTIFICATE: &str = "certificate";

fn hello(key: &str, secret: Option<&str>) -> Hello {
    Hello {
        protocol: PROTOCOL,
        program: "0.20.0".to_owned(),
        key: key.to_owned(),
        proof: String::new(),
        run: String::new(),
        secret: secret.map(str::to_owned),
        runs: Runs::Always,
        answers: true,
    }
}

fn judged(book: &Book, hello: &Hello) -> Calls {
    book.judged(hello, &known_by(&hello.key), HERE)
}

/// What the holder of `key` is told, which gives `secret`.
fn told(book: &Book, key: &str, secret: Option<&str>) -> Told {
    judged(book, &hello(key, secret)).told
}

/// A book in `kept`, offering the first command, at the time `now` holds.
fn drawing(kept: &Scratch, now: &Arc<AtomicU64>, random: Arc<dyn Random>) -> std::io::Result<Book> {
    let at = kept.join("offered");
    std::fs::write(&at, serde_json::to_vec(&offered(ONCE))?)?;
    let now = Arc::clone(now);
    Book::open(
        (at, kept.join("met")),
        (CERTIFICATE.to_owned(), random),
        Arc::new(move || now.load(Ordering::SeqCst)),
        Said::default().saying(),
    )
}

fn book(kept: &Scratch, now: &Arc<AtomicU64>) -> std::io::Result<Book> {
    drawing(kept, now, Arc::new(Chance::turning(1)))
}

fn beginning() -> (Scratch, Arc<AtomicU64>) {
    (Scratch::new("book"), Arc::new(AtomicU64::new(1)))
}

/// What is written of what `kept` met.
fn written(kept: &Scratch) -> Result<Met, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&std::fs::read(kept.join("met"))?)?)
}

#[test]
fn a_key_is_known_once_introduced_and_after_the_stack_started_again() -> Tested {
    let (kept, now) = beginning();
    let first = book(&kept, &now)?;
    assert_eq!(told(&first, "a", None), Told::Refused);
    assert_eq!(told(&first, "a", Some(ONCE)), Told::Taken);
    now.store(5_000, Ordering::SeqCst);
    let again = book(&kept, &now)?;
    for secret in [None, Some(ONCE)] {
        assert_eq!(told(&again, "a", secret), Told::Taken);
    }
    assert_eq!(told(&again, "b", None), Told::Refused);
    Ok(())
}

#[test]
fn both_ends_make_one_number_until_connecting_is_finished() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    let nonce = judged(&book, &hello("a", Some(ONCE))).nonce;
    assert!(nonce.is_some());
    assert_eq!(judged(&book, &hello("a", None)).nonce, nonce);
    let shown = number(
        "a",
        CERTIFICATE,
        &sha256(ONCE.as_bytes()),
        &nonce.unwrap_or_default(),
    );
    assert_eq!(written(&kept)?.number, Some(shown));

    let mut settled = offered(ONCE);
    settled.settled = true;
    std::fs::write(kept.join("offered"), serde_json::to_vec(&settled)?)?;
    assert_eq!(judged(&book, &hello("a", None)).nonce, None);
    Ok(())
}

#[test]
fn a_known_key_with_a_new_command_has_a_new_number() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Taken);
    let first = book.met().clone();
    std::fs::write(kept.join("offered"), serde_json::to_vec(&offered("new"))?)?;
    assert_eq!(told(&book, "a", Some("new")), Told::Taken);
    let next = book.met().clone();
    assert!(next.number.is_some() && next.number != first.number);
    assert!(next.key == first.key && next.used != first.used);
    Ok(())
}

#[test]
fn nobody_is_introduced_where_no_number_can_be_drawn() -> Tested {
    let (kept, now) = beginning();
    let book = drawing(&kept, &now, Arc::new(Chance::exactly(None)))?;
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Refused);
    assert_eq!((book.key(), book.met().used.clone()), (None, None));
    Ok(())
}

#[test]
fn nobody_is_introduced_where_nothing_is_offered() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    std::fs::remove_file(kept.join("offered"))?;
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Refused);
    assert!(book.wanted(), "what cannot be read takes nobody away");
    Ok(())
}

#[test]
fn a_far_end_no_longer_wanted_is_told_to_leave_and_nobody_else_is() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Taken);
    let mut away = offered(ONCE);
    away.wanted = false;
    std::fs::write(kept.join("offered"), serde_json::to_vec(&away)?)?;
    assert_eq!(told(&book, "a", None), Told::Leave);
    assert_eq!(told(&book, "b", None), Told::Refused);
    Ok(())
}

#[test]
fn a_version_the_stack_does_not_speak_with_is_refused_by_name() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    let mut old = hello("a", Some(ONCE));
    old.protocol = PROTOCOL + 1;
    old.program = "9.9.9\n<b>".to_owned();
    assert_eq!(judged(&book, &old).told, Told::Outdated);
    let refused = book.met().refused.clone();
    let named = refused.map(|one| (one.why, one.program, one.from));
    assert_eq!(named, Some((Why::Outdated, "9.9.9b".to_owned(), HERE)));
    assert_eq!(book.key(), None);
    Ok(())
}

#[test]
fn a_second_program_with_the_same_key_is_named_and_cuts_nothing() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Taken);
    let from = IpAddr::from([192, 0, 2, 9]);
    book.elsewhere(&hello("a", None), from);
    let refused = book.met().refused.clone();
    let named = refused.map(|one| (one.why, one.from));
    assert_eq!(named, Some((Why::Elsewhere, from)));
    assert!(book.key().is_some());
    Ok(())
}

#[test]
fn what_changes_at_every_call_is_written_now_and_then() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    for (at, version, seen) in [(1, "1", "1"), (2, "2", "1"), (30, "3", "1"), (31, "4", "4")] {
        now.store(at, Ordering::SeqCst);
        let mut stranger = hello("b", None);
        stranger.program = version.to_owned();
        assert_eq!(judged(&book, &stranger).told, Told::Refused);
        let refused = written(&kept)?.refused;
        assert_eq!(
            refused.map(|one| one.program),
            Some(seen.to_owned()),
            "{at}"
        );
    }
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Taken);
    assert!(written(&kept)?.key.is_some(), "an introduction is, at once");
    Ok(())
}

#[test]
fn since_when_the_server_answers_or_does_not_is_kept() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    book.heard(false);
    assert_eq!(*book.met(), Met::default(), "nobody was introduced");
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Taken);
    for (at, answers, since) in [(100, true, 1), (110, false, 110), (200, false, 110)] {
        now.store(at, Ordering::SeqCst);
        book.heard(answers);
        let heard = written(&kept)?.heard;
        let told = heard.map(|heard| (heard.at, heard.answers, heard.since));
        assert_eq!(told, Some((at, answers, since)));
    }
    Ok(())
}

#[test]
fn a_key_that_cannot_be_written_is_not_taken_and_a_known_one_still_is() -> Tested {
    let (kept, now) = beginning();
    let first = book(&kept, &now)?;
    let staging = kept.join("met.writing");
    std::fs::create_dir_all(staging.join("held"))?;
    assert_eq!(told(&first, "a", Some(ONCE)), Told::Refused);
    assert_eq!(first.key(), None);

    std::fs::remove_dir_all(&staging)?;
    assert_eq!(told(&first, "a", Some(ONCE)), Told::Taken);
    std::fs::create_dir_all(staging.join("held"))?;
    let mut away = hello("a", None);
    away.answers = false;
    assert_eq!(judged(&first, &away).told, Told::Taken);
    now.store(UNTIL, Ordering::SeqCst);
    assert_eq!(told(&first, "a", None), Told::Taken);
    Ok(())
}

#[test]
fn a_key_whose_command_was_taken_back_is_known_again_only_with_a_new_one() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Taken);
    let mut next = offered("new");
    next.withdrawn = Some(offered(ONCE).secret);
    std::fs::write(kept.join("offered"), serde_json::to_vec(&next)?)?;
    assert_eq!(told(&book, "a", None), Told::Refused);
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Refused);
    assert_eq!(book.key(), None);
    assert!(!book.wanted());

    assert_eq!(told(&book, "a", Some("new")), Told::Taken);
    assert_eq!(told(&book, "a", None), Told::Taken);
    assert!(book.wanted());
    Ok(())
}

#[test]
fn once_connecting_is_finished_a_new_command_is_for_the_known_key_alone() -> Tested {
    let (kept, now) = beginning();
    let book = book(&kept, &now)?;
    assert_eq!(told(&book, "a", Some(ONCE)), Told::Taken);
    let mut next = offered("new");
    next.settled = true;
    std::fs::write(kept.join("offered"), serde_json::to_vec(&next)?)?;
    assert_eq!(told(&book, "b", Some("new")), Told::Refused);
    assert_eq!(told(&book, "a", Some("new")), Told::Taken);
    assert_eq!(book.key(), Some(known_by("a")));

    next.settled = false;
    next.secret = offered("replaced").secret;
    std::fs::write(kept.join("offered"), serde_json::to_vec(&next)?)?;
    assert_eq!(told(&book, "b", Some("replaced")), Told::Taken);
    assert_eq!(book.key(), Some(known_by("b")));
    Ok(())
}
