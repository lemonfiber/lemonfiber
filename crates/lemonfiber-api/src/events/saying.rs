//! What a long wait says, put on the stream everybody is already listening to.
//!
//! A browser that asked for a form to be started is answered with a name for the
//! work and nothing else, because the work outlives the request. Everything it
//! learns afterwards comes down this stream — so a wait that said nothing left a
//! dashboard showing the same figures for minutes, which is the browser's version
//! of a terminal that has gone quiet.
//!
//! Nothing is rendered here that the command line does not render the same way: the
//! words are the core's, and this only wraps them in the envelope every other event
//! arrives in.

use std::sync::Arc;

use async_trait::async_trait;
use lemonfiber_core::alert::Alert;
use lemonfiber_core::ports::{Arrival, Narrator};

use super::live::Live;
use super::wire::{EventKind, Rendered};
use crate::jobs::Jobs;

/// A wait, speaking onto the one stream this run keeps.
pub struct Saying {
    /// What is said, and everyone hearing it.
    live: Arc<Live>,
    /// The work this wait belongs to, by the name its accepting reply gave it.
    job: Option<String>,
    /// Where what that work waits for is written down, for whoever asks after it by name.
    jobs: Option<Jobs>,
}

impl Saying {
    /// Say onto this stream, for work no job names.
    #[must_use]
    pub const fn onto(live: Arc<Live>) -> Self {
        Self {
            live,
            job: None,
            jobs: None,
        }
    }

    /// Say onto this stream, for the work this job names.
    ///
    /// Every line it says carries the name, so a client that asked for the work
    /// ties what the wait says to the request it made.
    #[must_use]
    pub fn for_job(live: Arc<Live>, job: &str) -> Self {
        Self {
            live,
            job: Some(job.to_owned()),
            jobs: None,
        }
    }

    /// The same, writing down in `jobs` what the work waits for.
    #[must_use]
    pub fn noting(mut self, jobs: &Jobs) -> Self {
        self.jobs = Some(jobs.clone());
        self
    }
}

/// Write down what the work `saying` belongs to waits for, where it belongs to any whose
/// waits are written down.
async fn noted(saying: &Saying, waiting: Option<&str>) {
    if let (Some(jobs), Some(job)) = (&saying.jobs, &saying.job) {
        jobs.waits(job, waiting).await;
    }
}

#[async_trait]
impl Narrator for Saying {
    /// Say one line to every listener.
    async fn say(&self, said: &str) {
        said_to(&self.live, self.job.as_deref(), EventKind::Start, said).await;
    }

    /// Write down what the work this belongs to waits for, or that it waits no more.
    async fn waits(&self, waiting: Option<&str>) {
        noted(self, waiting).await;
    }

    /// Hand one line of a pull to every listener, as the terminal shows it.
    async fn pulled(&self, line: &str) {
        said_to(&self.live, self.job.as_deref(), EventKind::Pull, line).await;
    }

    /// Tell the member who asked, on their own stream alone, that what they asked for
    /// is here.
    async fn arrived(&self, arrival: &Arrival<'_>) {
        let ready = Alert::ready(arrival.ask, arrival.title);
        self.live
            .theirs(arrival.member)
            .await
            .say_if_rendered(Rendered::of(EventKind::Alert, &ready))
            .await;
    }

    /// Let go of the stream kept for a member who has been removed.
    async fn removed(&self, member: &str) {
        self.live.forget(member).await;
    }
}

/// One line, rendered and handed to the listeners — or dropped where it will not render.
///
/// The dropping is [`Live::say_if_rendered`]'s rather than a branch here, because a
/// payload that will not render is a case this cannot stage and that one is already
/// driven where it lives.
async fn said_to(live: &Live, job: Option<&str>, event: EventKind, said: &str) {
    live.say_if_rendered(Rendered::line(event, said, job)).await;
}
