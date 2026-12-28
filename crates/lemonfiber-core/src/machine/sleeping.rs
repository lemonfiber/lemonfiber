//! How long a Windows machine was not awake, read from its own event log.
//!
//! One bounded reading of the log every account may read, made only where a job already
//! reads late by the plain clock. Four kinds of event say it: a resume, naming when the
//! machine slept and woke; the start and end of modern standby; a shutdown and a start;
//! and a clock set to another time. Each is a span nobody lived through, and spans that
//! overlap are counted once.

use std::time::Duration;

use crate::instant::Instant;
use crate::ports::Runner;

/// How long the log is given to answer.
const WITHIN: Duration = Duration::from_secs(5);

/// How many events are read at most: a log holding more of them says too much to be read
/// here, and is not read in part.
const MOST: usize = 1_000;

/// The provider that says when a machine slept and woke.
const RESUMED: &str = "Microsoft-Windows-Power-Troubleshooter";

/// The provider that says when modern standby began and ended.
const POWER: &str = "Microsoft-Windows-Kernel-Power";

/// The provider that says when the system started and stopped, and its clock was set.
const GENERAL: &str = "Microsoft-Windows-Kernel-General";

/// The words that read each of those events of the last `seconds` out of the system log.
fn asked(seconds: u64) -> Vec<String> {
    let query = format!(
        "/q:*[System[((Provider[@Name='{RESUMED}'] and EventID=1) or \
         (Provider[@Name='{POWER}'] and (EventID=506 or EventID=507)) or \
         (Provider[@Name='{GENERAL}'] and (EventID=1 or EventID=12 or EventID=13))) and \
         TimeCreated[timediff(@SystemTime) <= {}]]]",
        seconds.saturating_mul(1_000)
    );
    ["wevtutil", "qe", "System", "/f:xml"]
        .map(str::to_owned)
        .into_iter()
        .chain([format!("/c:{MOST}"), query])
        .collect()
}

/// How many of the seconds from `since` to `until` this machine was not awake for.
///
/// # Errors
///
/// Why the log could not be read.
pub(super) async fn not_awake(runner: &dyn Runner, since: u64, until: u64) -> Result<u64, String> {
    let argv = asked(until.saturating_sub(since));
    let output = tokio::time::timeout(WITHIN, runner.run(&argv))
        .await
        .map_err(|_| unread("did not answer in time"))?
        .map_err(|_| unread("cannot be read here"))?;
    if !output.succeeded() {
        return Err(unread("could not be read"));
    }
    let slept = spans(&output.stdout, since, until)
        .ok_or_else(|| unread("holds what could not be understood"))?;
    Ok(counted(slept, since, until))
}

/// What is said where the log does not say.
fn unread(why: &str) -> String {
    format!("how long this machine was asleep is not known: its system log {why}")
}

/// Every span the events in `said` name, or nothing where one of them cannot be read or
/// there are as many as were asked for at most.
fn spans(said: &str, since: u64, until: u64) -> Option<Vec<(u64, u64)>> {
    let said = said.replace('"', "'");
    let mut found = Vec::new();
    let mut downs = Vec::new();
    let mut ups = Vec::new();
    let mut read = 0_usize;
    for event in said.split("<Event ").skip(1) {
        read += 1;
        let provider = between(event, "<Provider Name='", "'")?;
        let id = event.split_once("<EventID")?.1;
        match (provider, between(id, ">", "<")?) {
            (RESUMED, _) => found.push((data(event, "SleepTime")?, data(event, "WakeTime")?)),
            (GENERAL, "1") => found.push((data(event, "OldTime")?, data(event, "NewTime")?)),
            (_, "506" | "13") => downs.push(created(event)?),
            (_, "507" | "12") => ups.push(created(event)?),
            _ => return None,
        }
    }
    if read >= MOST || (read == 0 && !said.trim().is_empty()) {
        return None;
    }
    found.extend(paired(downs, ups, since, until));
    Some(found)
}

/// Each stretch from going down to coming up. One that came up with nothing said of going
/// down began when it last came up, and one still down ends at `until`, so a stretch half
/// said is never read as time awake.
fn paired(mut downs: Vec<u64>, mut ups: Vec<u64>, since: u64, until: u64) -> Vec<(u64, u64)> {
    downs.sort_unstable();
    ups.sort_unstable();
    let mut from = since;
    let mut found = Vec::new();
    for up in ups {
        let down = downs
            .iter()
            .copied()
            .find(|down| (from..=up).contains(down));
        found.push((down.unwrap_or(from), up));
        from = up;
    }
    let still = downs.iter().copied().find(|down| *down > from);
    found.extend(still.map(|down| (down, until)));
    found
}

/// The seconds of `spans` that fall between `since` and `until`, a second two of them hold
/// counted once.
fn counted(mut spans: Vec<(u64, u64)>, since: u64, until: u64) -> u64 {
    spans.sort_unstable();
    let mut reached = since;
    let mut seconds = 0;
    for (from, to) in spans {
        let (from, to) = (from.max(reached), to.min(until));
        seconds += to.saturating_sub(from);
        reached = reached.max(to);
    }
    seconds
}

/// The second an event's value named `name` holds.
fn data(event: &str, name: &str) -> Option<u64> {
    moment(between(event, &format!("<Data Name='{name}'>"), "<")?)
}

/// The second an event was written at.
fn created(event: &str) -> Option<u64> {
    moment(between(event, "SystemTime='", "'")?)
}

/// The second ISO-8601 text names.
fn moment(stamp: &str) -> Option<u64> {
    Instant::from_service_text(stamp).map(Instant::seconds)
}

/// What `text` holds between the first `from` and the next `to`.
fn between<'a>(text: &'a str, from: &str, to: &str) -> Option<&'a str> {
    text.split_once(from)?
        .1
        .split_once(to)
        .map(|(inside, _)| inside)
}

#[cfg(test)]
mod tests;
