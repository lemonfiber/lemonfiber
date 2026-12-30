//! What a restore says beforehand of how it will tell who left the household, and of accounts
//! that are held outside the stack.

use super::{comes_back, holding, restored};
use crate::app::restore::copy::Copy;
use crate::app::staying::{elsewhere, held_elsewhere, is_offered, removals, untold};
use crate::app::Ctx;
use crate::backup::Scope;
use crate::config::paths::Paths;
use crate::instant::Instant;
use crate::model::{HouseholdForetold, HouseholdRestored, HouseholdToldBy as ToldBy};
use crate::plugin::{Installed, Register};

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
        untried: (!is_offered(would))
            .then(|| untried(would, matches!(scope, Scope::Service { .. }))),
    })
}

/// Said where the plugin of `would`, as it comes back, offers no way to tell which accounts have a password,
/// `is_alone` being whether the media server alone comes back, under the plugin installed now.
fn untried(would: &Installed, is_alone: bool) -> String {
    let plugin = &would.plugin;
    let first = if is_alone {
        format!("Update {plugin} first and they can come back, or let each in by name afterwards")
    } else {
        "Let each in by name afterwards".to_owned()
    };
    format!(
        "{}. Who that is can be named only once the restored accounts can be read, so the answer \
         of the restore names them, and the media server stays stopped until you have said yes to \
         that list. {first} with lemonfiber reissue <name>. Where somebody \
         else alone administers the media server, only this machine reaches it until they have a \
         new password",
        untold(would)
    )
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

/// What is said of a service of `register` whose accounts are held outside the stack, where the
/// data of one comes back with `copy`.
pub(in crate::app::restore) fn outside(
    ctx: &Ctx,
    paths: &Paths,
    copy: &Copy,
) -> Option<HouseholdRestored> {
    let register = restored(paths, copy).unwrap_or_else(|| crate::app::plugins::read_or_empty(ctx));
    let mut installed = register.installed().iter();
    let said = installed.find_map(|one| {
        let host = held_elsewhere(one).filter(|_| comes_back(one, copy))?;
        Some(elsewhere(&one.plugin, host))
    })?;
    Some(HouseholdRestored {
        household_noted: vec![said],
        ..HouseholdRestored::default()
    })
}
