//! The ports a test needs standing in for but never asks a question of.
//!
//! A runner that spawns nothing, a clock that does not move, randomness a test chose. Each
//! was written out two or three times across these crates, differing in nothing but a
//! constant — two `Idle`s that were byte-identical, two clocks apart only in which second
//! they stopped at, and four ways of scripting the same randomness.
//!
//! They are here for the reason the transport and the filesystem are: a fake that exists
//! twice is two places for the semantics to drift, and the drift is invisible until a test
//! passes against one copy and would have failed against the other.

use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
pub use lemonfiber_manifest::TODAY;
use lemonfiber_ports::Instant;
use lemonfiber_ports::network::Site;
use lemonfiber_ports::process::{Failure as RunFailure, Output, Runner};
use lemonfiber_ports::random::Random;
use lemonfiber_ports::resolve::Resolver;
use lemonfiber_ports::time::{Clock, Stopwatch};

/// A runner that spawns nothing.
///
/// For a path that must not reach a program: it answers as though nothing is installed, so
/// a test that unexpectedly shells out fails saying so rather than running something.
pub struct Idle;

#[async_trait]
impl Runner for Idle {
    async fn run(&self, _argv: &[String]) -> Result<Output, RunFailure> {
        Err(RunFailure::NotFound {
            program: "unused".to_owned(),
        })
    }
}

/// A clock stopped at a fixed moment, so what a run stamps is the same every time.
pub struct Stopped(SystemTime);

/// An hour, in seconds.
pub const HOUR: i64 = 3_600;

/// A day, in seconds.
pub const DAY: i64 = 24 * HOUR;

/// An instant a test stamps a record with where which instant it is does not matter.
pub const STAMPED: Instant = Instant::from_seconds(1_786_924_800);

/// The instant `seconds` after [`TODAY`], or before it where negative.
#[must_use]
pub const fn moment(seconds: i64) -> Instant {
    Instant::from_seconds(TODAY.saturating_add_signed(seconds))
}

/// The moment `seconds` after [`TODAY`], or before it where negative, written
/// `YYYY-MM-DDTHH:MM:SS` in UTC.
#[must_use]
pub fn stamp(seconds: i64) -> String {
    moment(seconds).calendar().unwrap_or_default()
}

impl Stopped {
    /// Stopped this many seconds after the epoch.
    #[must_use]
    pub fn at(seconds: u64) -> Arc<Self> {
        Arc::new(Self(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)))
    }

    /// Stopped on a day the stack manifest is not ahead of.
    ///
    /// What a test wants when it needs *a* present rather than a particular moment
    /// — which is every test that builds a context over the real manifest.
    #[must_use]
    pub fn today() -> Arc<Self> {
        Self::at(TODAY)
    }

    /// Stopped this many seconds into the day [`Stopped::today`] is, for a test that
    /// moves the clock over the real manifest.
    #[must_use]
    pub fn into_today(seconds: u64) -> Arc<Self> {
        Self::at(TODAY + seconds)
    }

    /// Stopped this many seconds before the epoch, a reading nothing can be named for.
    #[must_use]
    pub fn before_the_epoch(seconds: u64) -> Arc<Self> {
        Arc::new(Self(SystemTime::UNIX_EPOCH - Duration::from_secs(seconds)))
    }
}

impl Clock for Stopped {
    fn now(&self) -> SystemTime {
        self.0
    }
}

/// A clock that moves with the runtime's own time, from the same day [`Stopped`] is.
///
/// Under a runtime started paused, time moves only when every task is waiting, and
/// then straight to the next thing due — so a wait whose deadline is read from this
/// clock and whose polls are the runtime's sleeps runs its whole budget in no time
/// at all, and says what it would have said at each point along the way.
pub struct Following {
    from: SystemTime,
    since: tokio::time::Instant,
}

impl Following {
    /// Started now, on the day [`Stopped::today`] is.
    #[must_use]
    pub fn started() -> Arc<Self> {
        Arc::new(Self {
            from: SystemTime::UNIX_EPOCH + Duration::from_secs(TODAY),
            since: tokio::time::Instant::now(),
        })
    }
}

impl Clock for Following {
    fn now(&self) -> SystemTime {
        self.from + self.since.elapsed()
    }
}

/// A clock that moves a step on every reading, from the day [`Stopped::today`] is.
pub struct Ticking {
    step: Duration,
    readings: AtomicU64,
}

impl Ticking {
    /// A clock moving `step` further on each reading.
    #[must_use]
    pub const fn by(step: Duration) -> Self {
        Self {
            step,
            readings: AtomicU64::new(0),
        }
    }
}

impl Clock for Ticking {
    fn now(&self) -> SystemTime {
        let taken = self.readings.fetch_add(1, Ordering::Relaxed);
        SystemTime::UNIX_EPOCH
            + Duration::from_secs(TODAY)
            + self.step * u32::try_from(taken).unwrap_or(u32::MAX)
    }
}

/// How a test scripts the randomness it is given.
/// A stopwatch that stands still until it is waited on, and then moves on by exactly the wait.
#[derive(Debug, Default)]
pub struct Waited(Mutex<Duration>);

impl Waited {
    /// A stopwatch at nothing elapsed.
    #[must_use]
    pub fn started() -> Arc<Self> {
        Arc::default()
    }

    /// Move it on by `span`, as time spent writing rather than waiting.
    pub fn pass(&self, span: Duration) {
        if let Ok(mut elapsed) = self.0.lock() {
            *elapsed += span;
        }
    }
}

impl Stopwatch for Waited {
    fn elapsed(&self) -> Duration {
        self.0.lock().map(|elapsed| *elapsed).unwrap_or_default()
    }

    fn wait(&self, span: Duration) {
        self.pass(span);
    }
}

enum Given {
    /// Exactly these bytes, however many were asked for — or nothing at all.
    Exactly(Option<Vec<u8>>),
    /// Letters cycled to the length asked for: a credential-shaped value built rather
    /// than written, which is how every credential fixture in this repository is made.
    Cycling,
    /// These bytes repeated to the length asked for.
    Repeating(Vec<u8>),
    /// One byte repeated to the length asked for, a different byte on every ask.
    Turning(AtomicU8),
    /// Exactly these bytes, once what is given beside them has been done.
    Meanwhile(Vec<u8>, Box<dyn Fn() + Send + Sync>),
}

/// Randomness a test chose, rather than any that varies between runs.
///
/// Named for what it is rather than for the port, because the port is already called
/// `Random` and a fake wearing the same name reads as the thing itself.
pub struct Chance(Given);

impl Chance {
    /// Exactly these bytes, or nothing at all where a test is about a source that cannot
    /// draw — which is a thing every caller has to survive.
    #[must_use]
    pub const fn exactly(bytes: Option<Vec<u8>>) -> Self {
        Self(Given::Exactly(bytes))
    }

    /// Letters cycled to whatever length is asked for.
    #[must_use]
    pub const fn cycling() -> Self {
        Self(Given::Cycling)
    }

    /// These bytes repeated to whatever length is asked for.
    #[must_use]
    pub const fn repeating(bytes: Vec<u8>) -> Self {
        Self(Given::Repeating(bytes))
    }

    /// A different byte on every ask, starting from `first`, so two values drawn one after
    /// the other differ.
    #[must_use]
    pub const fn turning(first: u8) -> Self {
        Self(Given::Turning(AtomicU8::new(first)))
    }

    /// Exactly these bytes, `done` first on every ask: what happens on the machine between
    /// one step of a run and the next.
    #[must_use]
    pub fn meanwhile(bytes: Vec<u8>, done: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Given::Meanwhile(bytes, Box::new(done)))
    }
}

impl Random for Chance {
    fn bytes(&self, n: usize) -> Option<Vec<u8>> {
        match &self.0 {
            Given::Exactly(bytes) => bytes.clone(),
            Given::Cycling => Some(
                ('a'..='p')
                    .map(|letter| letter as u8)
                    .cycle()
                    .take(n)
                    .collect(),
            ),
            Given::Repeating(bytes) => Some(bytes.iter().copied().cycle().take(n).collect()),
            Given::Turning(next) => Some(vec![next.fetch_add(1, Ordering::SeqCst); n]),
            Given::Meanwhile(bytes, done) => {
                done();
                Some(bytes.clone())
            }
        }
    }
}

/// A machine that says what it is called, and can be made to say something else
/// next time.
///
/// The name varies with the machine, so a test written against the real one would
/// pass where it was written and nowhere else. The second answer is what makes a
/// renamed machine testable: a reader that remembered the first would go on giving
/// it after this one has changed.
pub struct Renamed {
    /// The answers, in the order they are given. The last is repeated once the rest
    /// have been handed out, so a caller asking a third time is not answered with an
    /// absence nobody scripted.
    answers: Vec<Option<String>>,
    /// How many have been asked for.
    asked: AtomicUsize,
}

impl Renamed {
    /// A machine that answers the same way however often it is asked.
    #[must_use]
    pub fn called(name: Option<&str>) -> Arc<Self> {
        Arc::new(Self {
            answers: vec![name.map(str::to_owned)],
            asked: AtomicUsize::new(0),
        })
    }

    /// A machine that answers this way once and that way afterwards.
    #[must_use]
    pub fn then(self: &Arc<Self>, name: Option<&str>) -> Arc<Self> {
        let mut answers = self.answers.clone();
        answers.push(name.map(str::to_owned));
        Arc::new(Self {
            answers,
            asked: AtomicUsize::new(0),
        })
    }

    /// How many times it has been asked.
    #[must_use]
    pub fn times(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}

#[async_trait]
impl Site for Renamed {
    async fn name(&self) -> Option<String> {
        let asked = self.asked.fetch_add(1, Ordering::Relaxed);
        // The last answer stands once the rest have been handed out, so a caller
        // asking once more than a test scripted is not answered with an absence
        // nobody chose.
        let last = self.answers.len().saturating_sub(1);
        self.answers.get(asked.min(last)).cloned().flatten()
    }

    /// A machine scripted for its name is holding nothing, which is what every test
    /// that reaches for one is saying about it.
    async fn answering_on(&self, _ports: &[u16]) -> Vec<u16> {
        Vec::new()
    }
}

/// A machine with something already listening on these ports.
///
/// What is listening on a machine varies with the machine and with the minute, so a
/// test written against the real one would pass where it was written and nowhere
/// else — and would pass or fail differently depending on what the person running it
/// happened to have open.
///
/// It has no name, because nothing that asks what is bound here also asks what this
/// machine is called, and a fixture that answered both would be inviting a test to
/// depend on an answer it never scripted.
pub struct Bound {
    /// The ports something is answering on.
    held: Vec<u16>,
}

impl Bound {
    /// A machine holding these ports and no others.
    #[must_use]
    pub fn holding(ports: &[u16]) -> Arc<Self> {
        Arc::new(Self {
            held: ports.to_vec(),
        })
    }
}

#[async_trait]
impl Site for Bound {
    async fn name(&self) -> Option<String> {
        None
    }

    async fn answering_on(&self, ports: &[u16]) -> Vec<u16> {
        let mut found: Vec<u16> = ports
            .iter()
            .copied()
            .filter(|port| self.held.contains(port))
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// Where every name stands when a test has not said: an address out on the internet that
/// nothing answers on — in `192.88.99.0/24`, the 6to4 relay range RFC 7526 retired,
/// which no rule here refuses and nobody routes any more.
pub const ANYWHERE: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 88, 99, 10));

/// A resolver that answers every name alike, and remembers each name it was asked.
///
/// A test chooses what a name stands for, because the real answer differs by machine and
/// by hour, and a decision taken over an address can only be tested against the address
/// that decides it.
pub struct Resolving {
    /// What every name stands for, or why none could be told.
    answer: Result<Vec<IpAddr>, String>,
    /// What every name stands for from the second time it is asked, where that differs:
    /// a name rebound between a check and a connection.
    then: Option<Vec<IpAddr>>,
    /// Every name asked, with its port, in order.
    asked: Mutex<Vec<(String, u16)>>,
}

impl Resolving {
    /// Every name standing for these addresses.
    #[must_use]
    pub fn standing_for(addresses: &[IpAddr]) -> Arc<Self> {
        Arc::new(Self {
            answer: Ok(addresses.to_vec()),
            then: None,
            asked: Mutex::new(Vec::new()),
        })
    }

    /// Every name standing for `first` the first time it is asked and for `then` every
    /// time after.
    #[must_use]
    pub fn rebinding(first: &[IpAddr], then: &[IpAddr]) -> Arc<Self> {
        Arc::new(Self {
            answer: Ok(first.to_vec()),
            then: Some(then.to_vec()),
            asked: Mutex::new(Vec::new()),
        })
    }

    /// Every name standing for [`ANYWHERE`].
    #[must_use]
    pub fn anywhere() -> Arc<Self> {
        Self::standing_for(&[ANYWHERE])
    }

    /// No name standing for anything, for the reason given.
    #[must_use]
    pub fn failing(why: &str) -> Arc<Self> {
        Arc::new(Self {
            answer: Err(why.to_owned()),
            then: None,
            asked: Mutex::new(Vec::new()),
        })
    }

    /// Every name asked so far, with its port.
    #[must_use]
    pub fn asked(&self) -> Vec<(String, u16)> {
        self.asked
            .lock()
            .map(|asked| asked.clone())
            .unwrap_or_default()
    }

    /// Remember `host` was asked, and answer it as every name is answered.
    fn answering(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, String> {
        let before = self.asked.lock().map_or(0, |mut asked| {
            asked.push((host.to_owned(), port));
            asked.len() - 1
        });
        match &self.then {
            Some(then) if before > 0 => Ok(then.clone()),
            _ => self.answer.clone(),
        }
    }
}

#[async_trait]
impl Resolver for Resolving {
    async fn addresses(&self, host: &str, port: u16) -> Result<Vec<IpAddr>, String> {
        self.answering(host, port)
    }
}

#[cfg(test)]
mod tests;
