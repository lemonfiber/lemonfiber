//! Taking back out of the indexer search each indexer the core registered there and no
//! longer offers: a source held back, a source whose plugin was removed or that no longer
//! fills `indexer.source`, and the operator's own indexer at a host the settings no longer
//! name.
//!
//! The core knows what it registered by the fingerprint it keeps for each, and asks about
//! nothing else, so an indexer the operator added to the indexer search by hand is never
//! asked about, whatever it is named. The fingerprint is forgotten once the indexer search
//! says the indexer is gone or was never there; a rehearsal keeps it.

use lemonfiber_contract::capabilities::indexer::{SOURCE_TAG, search};

use super::{Ctx, SOURCE_KEY, field};
use crate::app::needing::Needed;
use crate::app::targets::{Spoken, spoken};
use crate::baseline::Baseline;
use crate::ports::service::{Failure, IndexerRemoval, IndexerRemoved, RemovesIndexers as _};
use crate::seed::{State, Wiring};
use crate::wiring::{Filler, Fillers};

/// Taking an indexer back out, which the indexer search's contract gained after its first
/// minor.
const REMOVING: Needed = Needed {
    capability: search::CAPABILITY,
    major: search::MAJOR,
    operation: "remove_indexer",
};

/// Ask `indexer` to take back out each indexer the core registered there and does not
/// name among `offered`, each reported on its own.
pub(super) async fn taken_back(
    ctx: &Ctx,
    fillers: &Fillers,
    (indexer, baseline): (&Filler, &mut Baseline),
    offered: &[&str],
) -> Vec<Wiring> {
    let gone: Vec<String> = baseline
        .named(&indexer.id, SOURCE_KEY)
        .into_iter()
        .filter(|name| !offered.iter().any(|one| one.eq_ignore_ascii_case(name)))
        .collect();
    if gone.is_empty() {
        return Vec::new();
    }
    let searching = fillers.fronting(indexer).unwrap_or(indexer);
    if !REMOVING.reached_at(searching.declares(REMOVING.capability, REMOVING.major)) {
        let why = format!("it does not declare {}", REMOVING.named());
        return gone
            .iter()
            .map(|name| still_held(name, &indexer.name, (&why, true)))
            .collect();
    }
    let Spoken::Over(asked) = spoken(ctx, searching, search::CAPABILITY, search::MAJOR).await
    else {
        return gone
            .iter()
            .map(|name| {
                Wiring::settled(
                    out_of(name, &indexer.name),
                    State::Skipped {
                        reason: format!(
                            "{} cannot be asked over {} yet; a later run takes {name:?} back out",
                            indexer.name,
                            search::CAPABILITY
                        ),
                    },
                )
            })
            .collect();
    };
    let removing = search::Adapter(asked);
    let mut wirings = Vec::new();
    for name in gone {
        let removal = IndexerRemoval {
            dry_run: ctx.dry_run,
            name: name.clone(),
            tag: SOURCE_TAG.to_owned(),
        };
        let removed = removing.remove_indexer(&removal).await;
        if !ctx.dry_run
            && matches!(
                removed,
                Ok(IndexerRemoved::Removed | IndexerRemoved::Absent)
            )
        {
            baseline.forget(&indexer.id, &field(&name));
        }
        wirings.push(match removed {
            Ok(IndexerRemoved::Removed) if ctx.dry_run => {
                Wiring::settled(out_of(&name, &indexer.name), State::WouldTakeBack)
            }
            Ok(IndexerRemoved::Removed) => {
                Wiring::settled(out_of(&name, &indexer.name), State::TakenBack)
            }
            Ok(IndexerRemoved::Absent) => {
                Wiring::settled(out_of(&name, &indexer.name), State::AlreadyWired)
            }
            Ok(IndexerRemoved::Untagged) => Wiring::settled(
                out_of(&name, &indexer.name),
                State::Unmatched {
                    reason: format!(
                        "{} holds an indexer named {name:?} that lemonfiber did not add, left as \
                         it is",
                        indexer.name
                    ),
                },
            ),
            Err(Failure::Unsupported { detail, behind, .. }) => {
                still_held(&name, &indexer.name, (&detail, behind.is_some()))
            }
            Err(failure) => Wiring::settled(
                out_of(&name, &indexer.name),
                crate::seed::unreached(&failure),
            ),
        });
    }
    wirings
}

/// The connection taking `name` out of the indexer search `search` is reported as.
fn out_of(name: &str, search: &str) -> String {
    format!("{name} out of {search}")
}

/// The indexer search `search` still holding `name`, which the core no longer offers,
/// since it cannot take it out for `why`: a warning naming the cure, which is an update of its
/// plugin only where that `updates` it to what can.
fn still_held(name: &str, search: &str, (why, updates): (&str, bool)) -> Wiring {
    let mut wiring = Wiring::settled(
        out_of(name, search),
        State::Skipped {
            reason: format!(
                "{search} still holds {name:?}, which lemonfiber no longer offers, and cannot \
                 take it out: {why}"
            ),
        },
    );
    wiring.escalate(
        format!("{search} still searches {name:?}, which lemonfiber no longer offers"),
        if updates {
            format!("update the {search} plugin, then run lemonfiber seed")
        } else {
            format!("take {name:?} out in {search} itself")
        },
    );
    wiring
}
