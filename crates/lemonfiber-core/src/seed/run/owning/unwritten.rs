//! A part that says nobody owns it and is recorded as open to the household all the same, since
//! that could not be written down.

use super::opening::turning;
use super::unsure::said_unchecked;
use super::{connection, Ctx};
use crate::error::codes::life::UNCLAIMED_RUNNING;
use crate::error::{Problem, Remedy};
use crate::seed::{State, Wiring};

/// One such part, open until something says otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unwritten {
    /// The part, by its id.
    pub(crate) part: String,
    /// What it is called.
    pub(super) name: String,
    /// Why the record could not be written.
    pub(super) why: String,
}

impl Unwritten {
    /// What was not written down, and why.
    pub(crate) fn because(&self) -> String {
        format!(
            "that nobody owns it could not be written down: {}",
            self.why
        )
    }

    /// It said, as a part that was to be closed.
    pub(crate) fn said(&self) -> Wiring {
        self.left(self.because())
    }

    /// It said, left as `detail` says.
    fn left(&self, detail: String) -> Wiring {
        Wiring::settled(turning(&self.name, true), State::Failed { detail })
    }

    /// Whether `wiring` says it is left as the record says, which holds it no longer.
    pub(crate) fn outdates(&self, wiring: &Wiring) -> bool {
        wiring.connection == connection(&self.name) && said_unchecked(wiring)
    }
}

/// Each of `open` stopped at once, as a start stops a part nobody holds, whatever it answers from
/// then on; how each stands.
///
/// # Errors
///
/// [`UNCLAIMED_RUNNING`], naming each that would not stop and that the household can reach it.
pub(crate) async fn stopped(ctx: &Ctx, open: &[Unwritten]) -> Result<Vec<Wiring>, Box<Problem>> {
    let (mut said, mut running) = (Vec::new(), Vec::new());
    for one in open {
        let because = one.because();
        let stopping = crate::app::engine::first::stopped_open(ctx, &one.part, &because);
        let (_, left) = Box::pin(stopping).await;
        if left.is_empty() {
            said.push(one.left(format!(
                "{}. It was stopped, so nobody in the household reaches it. Let lemonfiber write \
                 that file, then start it again with lemonfiber up",
                one.because()
            )));
            continue;
        }
        let failed: Vec<String> = left.into_iter().map(|one| one.because).collect();
        running.push((one, failed.join("; ")));
    }
    if running.is_empty() {
        return Ok(said);
    }
    Err(Box::new(reachable(&running)))
}

/// Each of `running` nobody owns, that the household can reach and that would not stop, with why.
fn reachable(running: &[(&Unwritten, String)]) -> Problem {
    let names: Vec<&str> = running.iter().map(|(one, _)| one.name.as_str()).collect();
    let stopping: Vec<String> = running
        .iter()
        .map(|(one, _)| format!("lemonfiber down --service {}", one.part))
        .collect();
    let why: Vec<String> = running
        .iter()
        .map(|(one, failed)| {
            format!(
                "{}: {}; stopping it failed: {failed}",
                one.name,
                one.because()
            )
        })
        .collect();
    Problem::new(
        UNCLAIMED_RUNNING,
        format!(
            "Nobody owns {}, and the household can still reach it",
            names.join(", ")
        ),
        "Whoever signs in first becomes the owner of a part nobody owns. lemonfiber could neither \
         write down that it is to be closed nor stop it. Nothing after that was seeded.",
        Remedy::new("Stop it yourself, then let lemonfiber write its record and seed again")
            .with_detail(stopping.join(" and ")),
    )
    .with_detail(why.join("; "))
}
