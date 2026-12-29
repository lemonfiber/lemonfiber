//! Each wake a phone was sent, by the id it carried, and the phone's own word that it
//! arrived.

use std::path::Path;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;

use super::run::HELD_FOR;
use super::{Kept, Record, Said, Wake};
use crate::alert::Notification;
use crate::app::Ctx;
use crate::error::codes::notify::NO_SUCH_WAKE;
use crate::error::codes::push::NO_WAKE_TO_READ;
use crate::error::{Diagnose, Problem, Remedy, State};
use crate::instant::Instant;
use crate::model::{Delivery, DeliveryOutcome};

/// How many random bytes name one wake.
const ID_BYTES: usize = 16;

/// The most wakes kept waiting for their phone's word, and the most failures kept.
pub(super) const MOST_KEPT: usize = 20;

/// A fresh id for one wake, where the machine supplies the bytes for one.
pub(super) fn fresh(ctx: &Ctx) -> Option<String> {
    ctx.seams
        .random
        .bytes(ID_BYTES)
        .map(|bytes| URL_SAFE_NO_PAD.encode(bytes))
}

/// What a wake to `record` carries, as the account of its deliveries names it: that
/// something a member asked for is ready, on a member's own phone, and a problem with the
/// stack on the operator's.
const fn kind_of(record: &Record) -> Notification {
    if record.owner.is_some() {
        Notification::Ready
    } else {
        Notification::Problem
    }
}

/// Write down what became of the wake `said` records, sent to `name`: waiting for the
/// phone's word, and kept to be read back for a day, where its distributor took it; failed
/// where it did not.
pub(super) fn sent(path: &Path, name: &str, said: &Said, outcome: &DeliveryOutcome) {
    let _ = crate::settings::kept::changed(path, &mut |kept: &mut Kept| {
        for one in kept.endpoints.iter_mut().filter(|one| one.name == name) {
            let delivery = Delivery {
                at: said.at,
                kind: kind_of(one),
                outcome: outcome.clone(),
            };
            if matches!(outcome, DeliveryOutcome::Failed(_)) {
                one.failures.insert(0, delivery.clone());
                one.failures.truncate(MOST_KEPT);
            } else {
                one.wakes.push(said.id.clone());
                let over = one.wakes.len().saturating_sub(MOST_KEPT);
                one.wakes.drain(..over);
                one.said
                    .retain(|kept| kept.at.saturating_add(HELD_FOR) > said.at);
                one.said.push(said.clone());
                let over = one.said.len().saturating_sub(MOST_KEPT);
                one.said.drain(..over);
            }
            one.last = Some(delivery);
        }
        Ok(())
    });
}

/// What the wake `id` said, where it was sent in the last day to an endpoint `owner`
/// registered: the operator's own where nobody is named, and the member's where one is.
///
/// # Errors
///
/// A [`Problem`] where no such wake was, or the record cannot be read.
pub(crate) fn read(ctx: &Ctx, id: &str, owner: Option<&str>) -> Result<Wake, Box<Problem>> {
    let path = super::run::kept_at(ctx)?;
    let kept = super::run::read_kept(&path)?;
    let now = crate::notify::now(ctx);
    kept.endpoints
        .iter()
        .filter(|one| one.owner.as_deref() == owner)
        .flat_map(|one| &one.said)
        .find(|said| said.id == id && said.at.saturating_add(HELD_FOR) > now)
        .map(|said| Wake {
            id: said.id.clone(),
            title: said.title.clone(),
            says: said.says.as_str().to_owned(),
            sent: Instant::from_seconds(said.at),
        })
        .ok_or_else(|| {
            Box::new(
                Problem::new(
                    NO_WAKE_TO_READ,
                    "No wake by that id is there to read",
                    "Nothing was read.",
                    Remedy::new(
                        "Read a wake from the session that registered the endpoint it woke, \
                         within a day of it",
                    ),
                )
                .in_state(State::Guided),
            )
        })
}

/// Mark the wake `id` sent to the endpoint `name` confirmed, where `owner` registered it:
/// the operator's own where nobody is named, and the member's where one is.
///
/// # Errors
///
/// A [`Problem`] where no such wake was sent to an endpoint `owner` registered, or the
/// record cannot be read or written.
pub(crate) fn confirmed(
    ctx: &Ctx,
    name: &str,
    id: &str,
    owner: Option<&str>,
) -> Result<super::Listing, Box<Problem>> {
    let path = super::run::kept_at(ctx)?;
    let now = crate::notify::now(ctx);
    let mut found = false;
    let confirm = |kept: &mut Kept| {
        if let Some(one) = kept.endpoints.iter_mut().find(|one| {
            one.name == name && one.owner.as_deref() == owner && one.wakes.iter().any(|w| w == id)
        }) {
            one.wakes.retain(|w| w != id);
            one.last = Some(Delivery {
                at: now,
                kind: kind_of(one),
                outcome: DeliveryOutcome::Confirmed,
            });
            one.failures.clear();
            one.proven = Some(now);
            return true;
        }
        false
    };
    if ctx.dry_run {
        let mut kept = super::run::read_kept(&path)?;
        found = confirm(&mut kept);
    } else {
        crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
            found = confirm(kept);
            Ok(())
        })
        .map_err(|failure| Box::new(failure.problem()))?;
    }
    if !found {
        return Err(Box::new(
            Problem::new(
                NO_SUCH_WAKE,
                format!("No wake by that id was sent to {name}"),
                "Nothing was confirmed.",
                Remedy::new("Confirm the id the wake carried, from the phone it woke"),
            )
            .in_state(State::Guided),
        ));
    }
    super::run::listed_for(ctx, owner)
}

#[cfg(test)]
mod tests;
