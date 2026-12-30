use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use super::{Book, Met, Why};
use crate::fixtures::{offered, Directory, Said, Tested, ONCE};
use crate::wire::{Hello, Runs, Told, PROTOCOL};

const FROM: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

fn hello(key: &str, secret: Option<&str>) -> Hello {
    Hello {
        protocol: PROTOCOL,
        program: "0.20.0".to_owned(),
        key: key.to_owned(),
        secret: secret.map(str::to_owned),
        runs: Runs::Always,
        answers: true,
    }
}

/// A book in `directory`, offering the first command, at the time `now` holds.
fn book(directory: &Directory, now: &Arc<AtomicU64>) -> std::io::Result<Book> {
    let at = directory.0.join("offered");
    std::fs::write(&at, serde_json::to_vec(&offered(ONCE))?)?;
    let now = Arc::clone(now);
    Book::open(
        at,
        directory.0.join("met"),
        Arc::new(move || now.load(Ordering::SeqCst)),
        Said::default().saying(),
    )
}

#[test]
fn a_key_is_known_once_introduced_and_after_the_stack_started_again() -> Tested {
    let (directory, now) = (Directory::new()?, Arc::new(AtomicU64::new(1)));
    let first = book(&directory, &now)?;
    assert_eq!(first.judged(&hello("a", None), FROM).told, Told::Refused);
    assert_eq!(
        first.judged(&hello("a", Some(ONCE)), FROM).told,
        Told::Taken
    );
    now.store(5_000, Ordering::SeqCst);
    let again = book(&directory, &now)?;
    for secret in [None, Some(ONCE)] {
        assert_eq!(again.judged(&hello("a", secret), FROM).told, Told::Taken);
    }
    assert_eq!(again.judged(&hello("b", None), FROM).told, Told::Refused);
    Ok(())
}

#[test]
fn a_version_the_stack_does_not_speak_with_is_refused_by_name() -> Tested {
    let (directory, now) = (Directory::new()?, Arc::new(AtomicU64::new(1)));
    let book = book(&directory, &now)?;
    let mut old = hello("a", Some(ONCE));
    old.protocol = PROTOCOL + 1;
    old.program = "9.9.9\n<b>".to_owned();
    assert_eq!(book.judged(&old, FROM).told, Told::Outdated);
    let refused = book.met().refused.clone();
    let named = refused.map(|one| (one.why, one.program, one.from));
    assert_eq!(named, Some((Why::Outdated, "9.9.9b".to_owned(), FROM)));
    assert_eq!(book.key(), None);
    Ok(())
}

#[test]
fn since_when_the_server_answers_or_does_not_is_kept() -> Tested {
    let (directory, now) = (Directory::new()?, Arc::new(AtomicU64::new(1)));
    let book = book(&directory, &now)?;
    book.heard(false);
    assert_eq!(*book.met(), Met::default(), "nobody was introduced");
    let _ = book.judged(&hello("a", Some(ONCE)), FROM);
    for (at, answers, since) in [(100, true, 1), (110, false, 110), (200, false, 110)] {
        now.store(at, Ordering::SeqCst);
        book.heard(answers);
        let heard = book.met().heard.clone();
        let told = heard.map(|heard| (heard.at, heard.answers, heard.since));
        assert_eq!(told, Some((at, answers, since)));
    }
    Ok(())
}

#[test]
fn a_key_that_cannot_be_kept_is_not_taken() -> Tested {
    let (directory, now) = (Directory::new()?, Arc::new(AtomicU64::new(1)));
    let book = book(&directory, &now)?;
    std::fs::create_dir_all(directory.0.join("met").join("held"))?;
    let told = book.judged(&hello("a", Some(ONCE)), FROM).told;
    assert_eq!(told, Told::Refused);
    assert_eq!(book.key(), None);
    Ok(())
}
