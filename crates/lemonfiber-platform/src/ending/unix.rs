//! The signals that tell a process to end.

use std::task::Poll;

use tokio::signal::unix::{signal, Signal, SignalKind};

/// What a shell adds to the number of the signal a program ended by.
const BY_A_SIGNAL: i32 = 128;

/// Where Linux says what a process does with each signal.
const STATUS: &str = "/proc/self/status";

/// What begins the line of [`STATUS`] that says which are ignored, a bit for each.
const IGNORED: &str = "SigIgn:";

/// Which signals `status` says are ignored, where it does.
pub(super) fn ignored(status: &str) -> Option<u64> {
    let line = status.lines().find_map(|line| line.strip_prefix(IGNORED))?;
    u64::from_str_radix(line.trim(), 16).ok()
}

/// The signal this process was told to end with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ending(pub(super) i32);

impl Ending {
    /// End this process as the signal does where nothing listens for it, so that whoever sent
    /// it sees what they sent; returns only where the signal ends no process.
    pub fn take(self) {
        let _ = signal_hook::low_level::emulate_default_handler(self.0);
    }

    /// Whether told so again, this process is to end at once. A terminal that goes away tells it
    /// more than once: the system does, and the shell passes it on.
    #[must_use]
    pub const fn insists(self) -> bool {
        self.0 != SignalKind::hangup().as_raw_value()
    }

    /// The code it ends with where it goes on after [`Self::take`].
    #[must_use]
    pub fn code(self) -> u8 {
        u8::try_from(BY_A_SIGNAL + self.0).unwrap_or(u8::MAX)
    }
}

/// Each signal listened for.
#[derive(Debug)]
pub struct Listening(Vec<(Signal, i32)>);

impl Listening {
    /// Listen for an interrupt, a request to end and the terminal going away, but for what this
    /// process was started to ignore. Where the platform does not say what that is, one that is
    /// not `attached` to a terminal was started to outlive it.
    #[must_use]
    pub fn begun(attached: bool) -> Self {
        let status = std::fs::read_to_string(STATUS).unwrap_or_default();
        Self::but(ignored(&status), attached)
    }

    /// Listen for each but those `ignored`, or, where that is not known, for the terminal only
    /// where this process is `attached` to it.
    pub(super) fn but(ignored: Option<u64>, attached: bool) -> Self {
        let heeded = |kind: SignalKind| {
            let bit = 1 << (kind.as_raw_value() - 1);
            ignored.is_none_or(|ignored| ignored & bit == 0)
        };
        let listened = [
            Some(SignalKind::interrupt()),
            Some(SignalKind::terminate()),
            (attached || ignored.is_some()).then(SignalKind::hangup),
        ]
        .map(|kind| kind.filter(|kind| heeded(*kind)));
        let heard = listened.into_iter().flatten().filter_map(|kind| {
            let number = kind.as_raw_value();
            signal(kind).ok().map(|heard| (heard, number))
        });
        Self(heard.collect())
    }

    /// The next one that arrives.
    pub async fn told(&mut self) -> Ending {
        let ending = std::future::poll_fn(|context| {
            let arrived = self
                .0
                .iter_mut()
                .find_map(|(heard, number)| heard.poll_recv(context).is_ready().then_some(*number));
            arrived.map_or(Poll::Pending, |number| Poll::Ready(Ending(number)))
        })
        .await;
        super::note();
        ending
    }
}
