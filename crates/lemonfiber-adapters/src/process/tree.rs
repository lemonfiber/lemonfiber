//! A program and everything it started, stopped together.
//!
//! What belongs to a program is found by who started what and by a mark in the environment
//! each program is given, which what it starts inherits: a process whose own parent has ended
//! is found by the mark alone, and only where it runs as this user.

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::process::ExitStatus;
use std::sync::OnceLock;
use std::time::Duration;

use lemonfiber_platform::ending;
use lemonfiber_platform::together::{told, Held, Told};
use lemonfiber_ports::digest::hex;
use lemonfiber_ports::process::{Stopped, Survivor, Traced};
use lemonfiber_ports::random::Random as _;
use tokio::process::{ChildStderr, ChildStdin, ChildStdout, Command};
use tokio::runtime::{Handle, RuntimeFlavor};

use crate::system::{booted, process, processes, processes_with, Listed, Marked};

/// The variable that carries the mark: the number of the lemonfiber that started the program,
/// when that one started, and a value of the program's own.
pub(super) const MARK: &str = "LEMONFIBER_STARTED";

/// How many random bytes a mark is made of.
const MARKED_BY: usize = 16;

/// How many times what is left of a program is looked at before it is said to be left.
const LOOKS: usize = 50;

/// How long is waited between two looks.
const BETWEEN: Duration = Duration::from_millis(20);

/// How many seconds two readings of when one process started may differ, since a platform may
/// count it from a clock that was set meanwhile.
const SLACK: u64 = 2;

/// A running program that is stopped with everything it started where it is dropped before it
/// ended by itself.
#[derive(Debug)]
pub(super) struct Running {
    held: Option<Held>,
    leader: Leader,
    /// Where what a stop could not prove ended is noted.
    stopped: Stopped,
}

/// The program at the top of a tree.
#[derive(Debug, Clone)]
struct Leader {
    pid: u32,
    started: u64,
    name: String,
    /// The mark as it stands in an environment, its name and value.
    mark: String,
}

impl Running {
    /// Start `command`, marked, for the operation that notes in `stopped` what may still run
    /// of it.
    pub(super) fn start(mut command: Command, stopped: &Stopped) -> io::Result<Self> {
        let mark = drawn().map_or_else(String::new, |value| {
            command.env(MARK, &value);
            format!("{MARK}={value}")
        });
        let name = command
            .as_std()
            .get_program()
            .to_string_lossy()
            .into_owned();
        let held = Held::start(command)?;
        let pid = held.id().unwrap_or_default();
        let started = process(pid, &mark).map_or(0, |listed| listed.started);
        Ok(Self {
            held: Some(held),
            leader: Leader {
                pid,
                started,
                name,
                mark,
            },
            stopped: stopped.clone(),
        })
    }

    pub(super) fn stdin(&mut self) -> Option<ChildStdin> {
        self.held.as_mut()?.stdin()
    }

    pub(super) fn stdout(&mut self) -> Option<ChildStdout> {
        self.held.as_mut()?.stdout()
    }

    pub(super) fn stderr(&mut self) -> Option<ChildStderr> {
        self.held.as_mut()?.stderr()
    }

    /// Wait for the program itself to end. What it left running is left running where it
    /// ended by itself.
    pub(super) async fn wait(&mut self) -> Option<ExitStatus> {
        let status = self.held.as_mut()?.wait().await.ok()?;
        self.stop();
        Some(status)
    }

    /// Stop the program and everything it started, and note what may still run. One that
    /// ended by itself is let go of with what it left running; one that a signal ended did
    /// not, nor did one that ended once this process was told to end, which whoever is at the
    /// keyboard told it too.
    pub(super) fn stop(&mut self) {
        self.stop_where(ending::told());
    }

    /// Stop it, where this process was `told` to end or not.
    fn stop_where(&mut self, told: bool) {
        let Some(mut held) = self.held.take() else {
            return;
        };
        let coded = held.over().is_some_and(|status| status.code().is_some());
        if coded && !told {
            held.let_run();
            return;
        }
        let left = blocking(|| emptied(held, &self.leader));
        self.stopped.note(left);
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Do `work`, which holds its thread, with whatever else this thread was to run handed to
/// another where the runtime has one.
fn blocking<T>(work: impl FnOnce() -> T) -> T {
    let several = Handle::try_current()
        .is_ok_and(|runtime| runtime.runtime_flavor() == RuntimeFlavor::MultiThread);
    if several {
        tokio::task::block_in_place(work)
    } else {
        work()
    }
}

/// The number of this process, when it started and a value no other program was given, where
/// the machine draws one.
fn drawn() -> Option<String> {
    let own = crate::Os.bytes(MARKED_BY).as_deref().map(hex)?;
    Some(format!("{}.{}.{own}", std::process::id(), begun()))
}

/// When this process started, or nothing of it where the machine does not say.
fn begun() -> u64 {
    static BEGUN: OnceLock<u64> = OnceLock::new();
    *BEGUN.get_or_init(|| process(std::process::id(), "").map_or(0, |own| own.started))
}

/// What still runs of everything the lemonfiber numbered `run` started from the second `since`
/// on.
pub(super) fn started_by(run: u32, since: u64) -> Traced {
    let listing = processes_with(&|one| of_run(one, run, since)).unwrap_or_default();
    traced(&listing, since, us().as_deref())
}

/// Whether `variable` is the mark of a program that was started by the lemonfiber numbered
/// `run` that ran at the second `since`, and not by a later one that was given its number.
fn of_run(variable: &OsStr, run: u32, since: u64) -> bool {
    let read = || {
        let value = variable.to_str()?.strip_prefix(MARK)?.strip_prefix('=')?;
        let mut parts = value.split('.');
        let (number, begun): (u32, u64) =
            (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        parts.next()?;
        Some(number == run && begun <= since + SLACK)
    };
    read().unwrap_or(false)
}

/// Those of `listing` that carry its mark, run as the user `us` and started from the second
/// `since` on; whether they are all rests on every other one of that user's having been read.
fn traced(listing: &[Listed], since: u64, us: Option<&str>) -> Traced {
    let booted = booted();
    let of = |marked: Marked| {
        listing.iter().filter(move |one| {
            one.marked == marked
                && us.is_some()
                && one.user.as_deref() == us
                && one.started + SLACK >= since
        })
    };
    Traced {
        running: of(Marked::Carries)
            .filter(|one| one.pid != std::process::id())
            .map(|one| survivor(one, booted))
            .collect(),
        every: Held::WHOLE || (us.is_some() && of(Marked::Unread).next().is_none()),
    }
}

/// Whether two readings of a start are of one start.
const fn at_once(one: u64, other: u64) -> bool {
    one.abs_diff(other) <= SLACK
}

/// Which of `these` still run, a number that is another process's now not among them.
pub(super) fn standing(these: &[Survivor]) -> Vec<Survivor> {
    let booted = booted();
    let still = |one: &&Survivor| {
        process(one.pid, "").is_some_and(|listed| is_still(one, &survivor(&listed, booted)))
    };
    these.iter().filter(still).cloned().collect()
}

/// Whether the process `now` has the number of `one` as that one itself: started when it did,
/// or as long after this machine did and called the same, where its clock was set meanwhile.
fn is_still(one: &Survivor, now: &Survivor) -> bool {
    let after = |one: &Survivor| one.started.saturating_sub(one.booted);
    at_once(now.started, one.started)
        || (one.booted > 0 && now.name == one.name && at_once(after(now), after(one)))
}

/// Those of `listing` that belong to the program `leader`: itself, whatever it or anything in
/// `known` started, however far down, and each marked process of the user `us` that is no
/// older than it.
fn belonging<'l>(
    listing: &'l [Listed],
    leader: &Leader,
    known: &BTreeMap<u32, u64>,
    us: Option<&str>,
) -> Vec<&'l Listed> {
    let own = std::process::id();
    let mut within: Vec<&Listed> = listing
        .iter()
        .filter(|one| one.pid != own && one.pid > 1)
        .filter(|one| {
            let marked = one.marked == Marked::Carries
                && us.is_some()
                && one.user.as_deref() == us
                && one.started + SLACK >= leader.started;
            let started = |at: u64| at_once(at, one.started);
            (one.pid == leader.pid && started(leader.started))
                || known.get(&one.pid).copied().is_some_and(started)
                || marked
        })
        .collect();
    let mut from = 0;
    while let Some((parent, since)) = within.get(from).map(|one| (one.pid, one.started)) {
        for one in listing {
            let started_by = one.parent == Some(parent)
                && one.started + SLACK >= since
                && one.pid != own
                && one.pid > 1;
            if started_by && !within.iter().any(|held| held.pid == one.pid) {
                within.push(one);
            }
        }
        from += 1;
    }
    within
}

/// `listed` as it is said to be left, on a machine that started when it says it was `booted`.
fn survivor(listed: &Listed, booted: u64) -> Survivor {
    Survivor {
        pid: listed.pid,
        started: listed.started,
        name: listed.name.clone(),
        booted,
    }
}

/// What is said to be left where the machine lists no processes: the program itself.
fn unlisted(leader: &Leader) -> Vec<Survivor> {
    vec![Survivor {
        pid: leader.pid,
        started: leader.started,
        name: leader.name.clone(),
        booted: booted(),
    }]
}

/// The user this process runs as.
fn us() -> Option<String> {
    process(std::process::id(), "")?.user
}

/// How many of the last looks end what is there, whether or not more was started since.
const LAST: usize = 10;

/// What one look at a program and what it started says.
struct Look {
    /// Whether the platform says that all of it has ended.
    over: bool,
    /// Every process on this machine, where it says.
    listing: Option<Vec<Listed>>,
}

/// End `held`, the program `leader`, and everything it started, and answer what may still run.
fn emptied(mut held: Held, leader: &Leader) -> Vec<Survivor> {
    cleared(leader, us().as_deref(), &mut || {
        let over = held.ended();
        let listing = (!over).then(|| processes(&leader.mark)).flatten();
        Look { over, listing }
    })
}

/// End everything the program `leader` of the user `us` started and itself, and answer what may
/// still run: at each `look` what is new is held still, and every one is ended once nothing new
/// is found, until none is left or [`LOOKS`] are over.
fn cleared(leader: &Leader, us: Option<&str>, look: &mut dyn FnMut() -> Look) -> Vec<Survivor> {
    let mut known = BTreeMap::new();
    let mut left = unlisted(leader);
    for nth in 0..LOOKS {
        let Look { over, listing } = look();
        let within = listing
            .as_deref()
            .map(|listing| belonging(listing, leader, &known, us));
        let none = !Held::WHOLE && within.as_ref().is_some_and(Vec::is_empty);
        if over || none {
            return Vec::new();
        }
        let within = within.unwrap_or_default();
        if !within.is_empty() {
            let booted = booted();
            left = within.iter().map(|one| survivor(one, booted)).collect();
        }
        end(&within, &mut known, nth + LAST >= LOOKS, &leader.mark);
        std::thread::sleep(BETWEEN);
    }
    left
}

/// Hold still each of `within` not `known` yet, and end every one where all were or it is one
/// of the `last` looks.
fn end(within: &[&Listed], known: &mut BTreeMap<u32, u64>, last: bool, mark: &str) {
    let mut every_one_held = true;
    for one in within {
        let before = known.insert(one.pid, one.started);
        if !before.is_some_and(|before| at_once(before, one.started)) {
            every_one_held = false;
            told(one.pid, Told::Still, &|| same(one, mark));
        }
    }
    if every_one_held || last {
        for one in within {
            told(one.pid, Told::End, &|| same(one, mark));
        }
    }
}

/// Whether the number of `one` is still its own, and it reads as it did.
fn same(one: &Listed, mark: &str) -> bool {
    process(one.pid, mark).is_some_and(|now| {
        at_once(now.started, one.started) && now.user == one.user && now.marked == one.marked
    })
}

#[cfg(test)]
mod tests;
