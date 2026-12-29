//! How a member gets in, on their line: the stack's sentence, with the moments behind it.

use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{LockedHow, MemberEntry, MemberLocked};

/// What is said of how somebody gets in, and when each thing it speaks of was.
pub(super) fn way_in(entry: &MemberEntry) -> Option<String> {
    if let Some(host) = &entry.own_account {
        let said = if entry.accepted == Some(true) {
            format!("gets in with the account they have at {host}")
        } else {
            format!("has not accepted yet with the account they have at {host}")
        };
        return Some(behind(&said, &[("invited", entry.invited_at)]));
    }
    let said = entry.way_said.as_deref()?;
    let moments = [
        ("invited", entry.invited_at),
        ("signed in with the code", entry.code_used),
        ("link until", entry.link_until),
        ("chosen", entry.chosen.map(|chosen| chosen.at)),
        ("tried", entry.tried_at),
    ];
    Some(behind(said, &moments))
}

/// What is said of the lock on somebody's account, and when it was put there.
pub(super) fn locked(lock: &MemberLocked) -> String {
    let until = (lock.standing == LockedHow::Held).then_some(lock.until);
    behind(&lock.said, &[("locked", Some(lock.at)), ("until", until)])
}

/// `said`, with each of `moments` there is behind it.
fn behind(said: &str, moments: &[(&str, Option<Instant>)]) -> String {
    let dated: Vec<String> = moments
        .iter()
        .filter_map(|(what, at)| at.map(|at| format!("{what} {}", at.said())))
        .collect();
    if dated.is_empty() {
        said.to_owned()
    } else {
        format!("{said} ({})", dated.join(", "))
    }
}
