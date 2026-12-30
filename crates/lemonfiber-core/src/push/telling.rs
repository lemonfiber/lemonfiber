//! Each phone as the account of where alerts go reads it, and what a member's own phone
//! is owed.

use crate::alert::Outside;
use crate::app::Ctx;

use super::{Kept, Record, Saying};

/// Whether `member` has registered a phone of their own.
pub(crate) fn owns_one(ctx: &Ctx, member: &str) -> bool {
    super::run::kept_at(ctx)
        .ok()
        .and_then(|path| super::run::read_kept(&path).ok())
        .is_some_and(|kept| {
            kept.endpoints
                .iter()
                .any(|one| one.owner.as_deref() == Some(member))
        })
}

/// Owe `member`'s own phones one wake, that something they asked for is ready.
pub(crate) fn ready(ctx: &Ctx, member: &str) {
    let ready = [Saying {
        title: crate::notify::sending::HOUSEHOLD_TITLE.to_owned(),
        says: Outside::written(crate::notify::fanning::READY),
    }];
    let browsers = crate::settings::browser_push(ctx);
    if let Some(path) = super::run::waiting_at(ctx) {
        let _ = crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
            for one in kept
                .endpoints
                .iter_mut()
                .filter(|one| one.owner.as_deref() == Some(member))
            {
                super::waking::owed(one, &ready, browsers);
            }
            Ok(())
        });
    }
}

/// Take away each phone `member`, by their account's id, registered, with what it is still
/// owed, as they leave the household; whether nothing of it is kept any more.
pub(crate) fn forgotten(ctx: &Ctx, member: &str) -> bool {
    let Ok(path) = super::run::kept_at(ctx) else {
        return true;
    };
    if super::run::read_kept(&path).is_ok() && !owns_one(ctx, member) {
        return true;
    }
    crate::settings::kept::changed(&path, &mut |kept: &mut Kept| {
        kept.endpoints
            .retain(|one| one.owner.as_deref() != Some(member));
        Ok(())
    })
    .is_ok()
}

/// Every endpoint as a back-end the stack delivers to, by the host its distributor is on.
pub(crate) fn as_backends(ctx: &Ctx) -> Vec<crate::model::BackendReport> {
    super::run::kept_at(ctx)
        .ok()
        .and_then(|path| super::run::read_kept(&path).ok())
        .map(|kept| kept.endpoints.iter().map(as_backend).collect())
        .unwrap_or_default()
}

/// One endpoint as a back-end.
fn as_backend(record: &Record) -> crate::model::BackendReport {
    crate::model::BackendReport {
        id: record.name.clone(),
        kind: crate::model::BackendKind::Unifiedpush,
        reaches: super::host_of(&record.endpoint),
        chosen_by: record.owner.clone().map_or(
            crate::model::ChosenBy::Operator,
            crate::model::ChosenBy::Member,
        ),
        hosted: None,
        proof: record.proven.map_or(
            crate::model::BackendProof::Unproven,
            crate::model::BackendProof::Proven,
        ),
        last: record.last.clone(),
        failures: record.failures.clone(),
        retry: None,
    }
}
