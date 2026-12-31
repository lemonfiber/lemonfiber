//! Every data location a watch guards, and what a look at each of them finds.

use std::path::{Path, PathBuf};

use crate::ports::filesystem::{Presence, Volume};

use super::super::engine::grounded::{self, Standing};
use super::super::Ctx;
use super::asking::Asking;
use super::held::{idle, used};
use super::over::{self, Over};
use super::{assess, recording, Availability, Loss};

/// A data location a watch guards, and the volume it is held to.
pub(super) struct Guarded<'a> {
    root: PathBuf,
    volume: u64,
    /// Whether it went while nothing ran over it, and is looked for again.
    absent: bool,
    looking: Asking<'a, Presence>,
}

impl Guarded<'_> {
    pub(super) const fn new(root: PathBuf, volume: u64) -> Self {
        Self {
            root,
            volume,
            absent: false,
            looking: Asking::new(),
        }
    }
}

/// Every data location a watch guards, over the drives it asks.
///
/// The one the settings name is guarded from the moment it is there. One guarded before it
/// stays guarded for as long as a running container mounts it.
pub(super) struct Guarding<'a> {
    pub(super) drives: &'a dyn Volume,
    pub(super) guarded: Vec<Guarded<'a>>,
    /// The location the settings name that is not guarded yet, as it is looked for.
    pub(super) coming: Asking<'a, (PathBuf, Presence)>,
}

/// What a look at every guarded location found.
pub(super) enum Look {
    Holding,
    /// This machine would not say of one of them whether it is there.
    Unsaid,
    /// One of them did not answer in time: the one the settings name, where `named`.
    Silent {
        named: bool,
    },
    /// One of them is not there, and nothing runs over it: it is looked for again.
    Absent,
    Lost(PathBuf, Loss),
}

/// What a look at one location that answered found of it.
enum Found {
    Holding,
    Unsaid,
    /// It is not there, and nothing runs over it.
    Absent,
    Lost(Loss),
}

impl Guarding<'_> {
    /// Look at every location, `services` being what the forms guarded come to, letting go of one
    /// that is lost where another has taken its place and nothing runs over it any more. Any other
    /// that goes while nothing runs over it is looked for again.
    pub(super) async fn look(&mut self, ctx: &Ctx, services: Option<Vec<String>>) -> Look {
        let named = ctx.settings.data_root.as_deref();
        let replaced = self.guards(named);
        let mut look = Look::Holding;
        let mut kept = Vec::new();
        for mut one in std::mem::take(&mut self.guarded) {
            let (drives, root) = (self.drives, one.root.clone());
            let presence = one
                .looking
                .answer(|| async move { drives.presence(&root).await })
                .await;
            let here = named.is_none_or(|named| named == one.root);
            let Some(presence) = presence else {
                let before = matches!(look, Look::Silent { named: true });
                look = Look::Silent {
                    named: here || before,
                };
                kept.push(one);
                continue;
            };
            match found(ctx, drives, (&mut one, presence), services.as_deref()).await {
                Found::Holding => {}
                Found::Absent if replaced && !here => continue,
                Found::Unsaid => {
                    if matches!(look, Look::Holding) {
                        look = Look::Unsaid;
                    }
                }
                Found::Absent => {
                    if !matches!(look, Look::Silent { .. }) {
                        look = Look::Absent;
                    }
                }
                Found::Lost(loss) => {
                    if replaced && !here && !used(ctx, &one.root).await {
                        continue;
                    }
                    return Look::Lost(one.root, loss);
                }
            }
            kept.push(one);
        }
        self.guarded = kept;
        look
    }

    /// Guard the location the settings name once it is there, and let go of each other one
    /// nothing runs over any more.
    pub(super) async fn follow(&mut self, ctx: &Ctx) {
        let Some(named) = ctx.settings.data_root.as_deref() else {
            return;
        };
        if !self.guards(Some(named)) {
            let (drives, root) = (self.drives, named.to_path_buf());
            let found = self.coming.answer(|| async move {
                let presence = drives.presence(&root).await;
                (root, presence)
            });
            match found.await {
                Some((root, Presence::On(volume))) if root == named => {
                    self.guarded.push(Guarded::new(root, volume));
                }
                _ => return,
            }
        }
        for one in std::mem::take(&mut self.guarded) {
            if one.root == named || used(ctx, &one.root).await {
                self.guarded.push(one);
            }
        }
    }

    pub(super) fn guards(&self, root: Option<&Path>) -> bool {
        self.guarded
            .iter()
            .any(|one| Some(one.root.as_path()) == root)
    }
}

/// What `presence` of the location `one` comes to, with `services` as [`Guarding::look`] has it.
/// One that is there again after it was not is held to the volume it is on now.
async fn found(
    ctx: &Ctx,
    drives: &dyn Volume,
    (one, presence): (&mut Guarded<'_>, Presence),
    services: Option<&[String]>,
) -> Found {
    if one.absent && matches!(presence, Presence::On(_)) {
        match over::looked(ctx, drives, &one.root).await {
            Some(Standing::On(volume)) => {
                one.volume = volume;
                one.absent = false;
                Over::services(
                    ctx,
                    &one.root,
                    services.map(<[String]>::to_vec),
                    recording::WATCH,
                )
                .restart_blind()
                .await;
                return Found::Holding;
            }
            Some(Standing::Away(_)) => return lost(ctx, one, Loss::Moved, services).await,
            Some(Standing::Unsaid) | None => return Found::Absent,
        }
    }
    match assess(one.volume, presence) {
        Availability::Lost(loss) => lost(ctx, one, loss, services).await,
        Availability::Holding if one.absent => Found::Absent,
        Availability::Holding if matches!(presence, Presence::Unknown) => Found::Unsaid,
        Availability::Holding => Found::Holding,
    }
}

/// `loss` of the location `one`, or that it is only absent, where nothing runs over it: an engine
/// that says nothing says that of one that was absent before, and of no other.
async fn lost(ctx: &Ctx, one: &mut Guarded<'_>, loss: Loss, services: Option<&[String]>) -> Found {
    if !idle(ctx, services, &one.root).await.unwrap_or(one.absent) {
        return Found::Lost(loss);
    }
    if !one.absent {
        one.absent = true;
        ctx.narrator
            .say(&format!(
                "nothing runs over it: {}",
                grounded::waiting_for(&one.root)
            ))
            .await;
    }
    Found::Absent
}
