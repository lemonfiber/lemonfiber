//! What a restore says beforehand of how it will tell who left the household.

use super::holding;
use crate::app::staying::removals;
use crate::app::Ctx;
use crate::backup::Scope;
use crate::instant::Instant;
use crate::model::{HouseholdForetold, HouseholdToldBy as ToldBy};
use crate::plugin::Register;

/// How a restore of `scope` is to tell who left the household, where the backup, made at `made`,
/// brings its accounts back: `then` being what the backup says is installed, where it holds that.
pub(in crate::app::restore) fn foretold(
    ctx: &Ctx,
    scope: &Scope,
    then: Option<&[u8]>,
    made: Instant,
) -> Option<HouseholdForetold> {
    let running = crate::app::plugins::read_or_empty(ctx);
    let then = then
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(|text| Register::parse(text).ok());
    let restored = then.as_ref().unwrap_or(&running);
    let would = holding(restored)?;
    let is_it = |name: &String| would.services.iter().any(|one| one.service == *name);
    let comes_back = match scope {
        Scope::WholeStack => true,
        Scope::Service { name } => is_it(name),
        Scope::Existing { .. } => false,
    };
    if !comes_back {
        return None;
    }
    let noted = removals::noted(ctx).unwrap_or_default();
    let (kept_out, why) = if holding(&running).is_some() {
        (ToldBy::Asked, None)
    } else if noted.reaches(made) {
        (ToldBy::Noted, Some(NOBODY_TO_ASK.to_owned()))
    } else {
        (
            ToldBy::Untold,
            Some(format!(
                "{NOBODY_TO_ASK}, and this computer doesn't know who was removed after this \
                 backup was made"
            )),
        )
    };
    Some(HouseholdForetold {
        kept_out,
        noted: noted.since(made).map(|one| one.name.clone()).collect(),
        why,
        administrator: matches!(scope, Scope::Service { .. }).then(|| ADMINISTRATOR.to_owned()),
    })
}

/// Said of a restore of the media server alone, whose data takes the password lemonfiber's own
/// account had then.
const ADMINISTRATOR: &str = "The password of lemonfiber's own account on the media server stays \
                             the one of today. Where this computer does not hold the one from the \
                             backup any more, lemonfiber cannot sign in to what comes back, and \
                             the media server stays stopped";

/// Said where no media server is installed that could say who is in the household.
pub(super) const NOBODY_TO_ASK: &str =
    "no media server is installed here that says who is in the household";
