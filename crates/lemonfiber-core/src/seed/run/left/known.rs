//! What the baseline records of a media server the household left while keys may still open it,
//! and who says so until none is known to be left.

use super::{Baseline, Ctx, State, Wiring};
use crate::app::engine::Containers;
use crate::doctor::keys_left::{Keys, Leaves};
use crate::instant::Instant;
use crate::PRODUCT;

/// The field of the baseline that records the keys left at a media server.
pub(super) const FIELD: &str = "keys-left";

/// The keys that may be left at one media server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Left {
    /// What the server is called.
    server: String,
    /// Each name keys are filed under there.
    names: Vec<String>,
}

impl Left {
    /// Those `baseline` records at the server `id`, or none.
    pub(super) fn at(baseline: &Baseline, id: &str) -> Self {
        let mut lines = baseline
            .expected(id, FIELD)
            .into_iter()
            .flat_map(str::lines)
            .map(str::to_owned);
        Self {
            server: lines.next().unwrap_or_default(),
            names: lines.collect(),
        }
    }

    /// These, at the server called `server`, with those filed as each of `names`.
    pub(super) fn beside(mut self, server: &str, names: &[String]) -> Self {
        server.clone_into(&mut self.server);
        for name in names {
            if !self.names.contains(name) {
                self.names.push(name.clone());
            }
        }
        self
    }

    /// Each name keys are filed under.
    pub(super) fn names(&self) -> &[String] {
        &self.names
    }

    /// Record at `at`, in `baseline`, that these may be left at the server `id`.
    pub(super) fn recorded(&self, baseline: &mut Baseline, id: &str, at: Instant) {
        let lines: Vec<&str> = std::iter::once(&self.server)
            .chain(&self.names)
            .map(String::as_str)
            .collect();
        baseline.record(id, FIELD, &lines.join("\n"), at);
    }

    /// Record in `baseline` that no key is left at the server `id`.
    pub(super) fn none(baseline: &mut Baseline, id: &str) {
        baseline.forget(id, FIELD);
    }
}

/// Each media server the baseline of `ctx` records keys left at, by its service.
fn recorded(ctx: &Ctx) -> Vec<(String, Left)> {
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    baseline
        .recording(FIELD)
        .into_iter()
        .map(|id| {
            let left = Left::at(&baseline, &id);
            (id, left)
        })
        .collect()
}

/// Each media server keys may be left at that runs now and did not `before` a start, named with
/// what revokes them.
pub(crate) async fn brought_up(ctx: &Ctx, before: &Containers) -> Vec<Wiring> {
    let recorded = recorded(ctx);
    if recorded.is_empty() {
        return Vec::new();
    }
    let now = Containers::read(ctx).await;
    recorded
        .into_iter()
        .filter(|(id, _)| now.live(id) && !before.live(id))
        .map(|(_, Left { server, names })| {
            let reason = format!(
                "{server} runs again, so any key filed there as {} opens it. {PRODUCT} seed \
                 revokes them, or delete them in {server} itself, under its API keys",
                names.join(" or ")
            );
            Wiring::settled(super::called(&server), State::LeftOff { reason })
        })
        .collect()
}

/// The media servers lemonfiber's own record says keys may be left at.
pub(crate) struct Known(Ctx);

impl Known {
    /// Those the baseline of `ctx` records.
    pub(crate) fn of(ctx: &Ctx) -> Self {
        Self(ctx.clone())
    }
}

impl Leaves for Known {
    fn left(&self) -> Vec<Keys> {
        recorded(&self.0)
            .into_iter()
            .map(|(_, Left { server, names })| Keys { server, names })
            .collect()
    }
}
