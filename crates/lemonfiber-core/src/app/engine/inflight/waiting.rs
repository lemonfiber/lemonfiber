//! Waiting until nothing a stop would interrupt is coming down.

use std::collections::BTreeMap;
use std::time::Duration;

use tokio::time::Instant;

use super::{Clients, InFlightReport, Unread, coming_down};
use crate::app::Ctx;
use crate::error::codes::life::CLIENT_SILENT;
use crate::error::{Problem, Remedy, State};
use lunarlight_problem::plural::s;

/// How often a wait looks again.
///
/// Ten seconds: long enough that two clients are not being polled at, short enough
/// that whoever is watching the last download finish is not left wondering whether
/// the wait noticed.
const AGAIN: Duration = Duration::from_secs(10);

/// How long one client may go without saying what it is downloading, in a row, before a wait for it ends.
const SILENT_FOR: Duration = Duration::from_secs(5 * 60);

/// What an operator may do where a wait ended on a client that did not say.
pub(crate) struct Ways {
    /// The command that waits again, where there is one to name.
    pub wait: Option<&'static str>,
    /// The command that goes ahead, where there is one to name.
    pub ahead: Option<&'static str>,
}

/// The ways out of an act that is asked for again with or without its wait.
pub(crate) const GO_AHEAD: Ways = Ways {
    wait: None,
    ahead: None,
};

/// Hold on until nothing in `clients` is coming down any more, asking no other client.
///
/// The waiting itself rather than the decision to wait: whoever asked has already
/// settled that, and a surface that put the question is not the one that has to sit
/// through the answer. That is what lets a browser ask for it — a request cannot be
/// held open for an hour, and the wait is inside the teardown rather than around it.
///
/// Said again only when what it waits for changes, because a line repeated every ten
/// seconds is one whoever is reading scrolls past.
///
/// # Errors
///
/// Returns the [`Problem`] naming each client that ran and did not say what it is
/// downloading for [`SILENT_FOR`] in a row, with why and `ways` out.
pub(crate) async fn drained(
    ctx: &Ctx,
    clients: Clients<'_>,
    ways: &Ways,
) -> Result<(), Box<Problem>> {
    let mut silent: BTreeMap<String, Instant> = BTreeMap::new();
    let mut said = String::new();
    loop {
        let read = coming_down(ctx, clients).await;
        if read.quiet() {
            ctx.narrator.say("downloads finished — stopping now").await;
            return Ok(());
        }
        let now = Instant::now();
        silent.retain(|client, _| read.unread.iter().any(|one| one.service == *client));
        for client in &read.unread {
            silent.entry(client.service.clone()).or_insert(now);
        }
        let over: Vec<Unread> = read
            .unread
            .iter()
            .filter(|one| {
                silent
                    .get(&one.service)
                    .is_some_and(|since| now.duration_since(*since) >= SILENT_FOR)
            })
            .cloned()
            .collect();
        if !over.is_empty() {
            return Err(Box::new(unanswering(&over, ways)));
        }
        let waiting = waiting_for(&read);
        if waiting != said {
            ctx.narrator.say(&waiting).await;
            said = waiting;
        }
        tokio::time::sleep(AGAIN).await;
    }
}

/// What a wait on `read` is waiting for.
fn waiting_for(read: &InFlightReport) -> String {
    let count = read.downloads.len();
    let downloads = (count > 0).then(|| format!("{count} download{} to finish", s(count)));
    let silent: Vec<&str> = read.unread.iter().map(|one| one.service.as_str()).collect();
    let silent = (!silent.is_empty()).then(|| {
        format!(
            "{} to say whether anything is downloading there",
            silent.join(", ")
        )
    });
    let waited: Vec<String> = downloads.into_iter().chain(silent).collect();
    format!("waiting for {}", waited.join(", and for "))
}

/// The refusal of an act told to wait for `clients`, which did not say what they are
/// downloading.
fn unanswering(clients: &[Unread], ways: &Ways) -> Problem {
    let remedy = |said: &str, command: Option<&str>| match command {
        Some(command) => Remedy::new(said).with_detail(command),
        None => Remedy::new(said),
    };
    let minutes = SILENT_FOR.as_secs() / 60;
    let names: Vec<&str> = clients.iter().map(|one| one.service.as_str()).collect();
    let why = Unread::why(clients).unwrap_or_default();
    Problem::new(
        CLIENT_SILENT,
        format!(
            "{} did not say for {minutes} minutes whether anything is downloading there",
            names.join(", ")
        ),
        format!(
            "When last looked at, {why}. This was to wait for the downloads. Nothing was \
             stopped or changed."
        ),
        remedy("See why it does not say, then wait again", ways.wait),
    )
    .or_try(remedy(
        "Or go ahead without waiting, which interrupts whatever is downloading there",
        ways.ahead,
    ))
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
