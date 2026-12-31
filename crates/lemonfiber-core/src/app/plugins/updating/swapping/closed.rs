//! Keeping out again whoever left the household since the data coming back was copied, before
//! the household can reach the service that holds the accounts.
//!
//! That service first comes on where this machine alone reaches it: published on this
//! machine's own interface, on no network another service is on, and without what the
//! operator's overlays say of either.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use super::super::super::aside::{self, Aside, Returning};
use super::super::super::conformance::{lifted, Lifted};
use super::super::super::going_back::cannot;
use super::super::super::proving;
use crate::app::engine::{came_up_within, Containers};
use crate::app::putting_back::Noted;
use crate::app::staying::alone::{
    answered, files, kept_out, leading, raised, said_of, Came, Kept, Stuck, Unkept,
};
use crate::app::staying::roles::unshut;
use crate::app::staying::{
    holds_accounts, own_refused, own_secured, own_shut_out, Changes, Staying,
};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::Unsettled;
use crate::plugin::Installed;
use crate::ports::service::Member;
use crate::stack::compose::Action;

pub(in crate::app::plugins) use crate::app::staying::alone::unlaid;

/// What brings the older data back, as what is said of whoever is kept out names it.
const UNDONE: Came = Came {
    when: "the update was undone",
    since: "the update",
};

/// What keeping people out came to, and what could not be told of what runs after it.
#[derive(Debug, Default)]
pub(in crate::app::plugins) struct KeptOut {
    /// Each service that leads the household on and is stopped still.
    pub(in crate::app::plugins) shut: Vec<String>,
    /// What is said of whoever was kept out, and of what could not be told.
    pub(super) said: Vec<Noted>,
    /// That which image runs could not be told, where it could not.
    pub(super) untold: Option<Unsettled>,
    /// Whether the older data itself is what stood in the way, so trying again ends the same.
    pub(in crate::app::plugins) is_lasting: bool,
    /// What was held against the version undone, lifted since the one coming back answers.
    pub(super) lifted: Option<Lifted>,
}

/// Who may stay in the household once the data `returning` holds is back: nothing where no
/// accounts come back with it.
///
/// # Errors
///
/// Where whoever was removed since cannot be told, or the version coming back cannot first be
/// started where nobody else reaches it, or accounts would come back in a service the stack
/// runs itself, with nothing changed.
pub(in crate::app::plugins) async fn staying(
    ctx: &Ctx,
    returning: &Returning<'_>,
    manifest: &Manifest,
) -> Result<Option<Staying>, Box<Problem>> {
    let aside = returning.aside;
    let plugin = aside.was.plugin.as_str();
    if aside::holds_the_stacks(aside) && holds_accounts(&aside.to) {
        return Err(cannot(
            plugin,
            "It would put older data of a service the stack runs itself back, which holds the \
             household's accounts, so whoever left the household since could come in again",
            "Leave it as it is, or restore a whole backup",
        ));
    }
    if !holds_accounts(&aside.was) || aside.state.is_empty() {
        return Ok(None);
    }
    let staying = Staying {
        changed: Some(Changes::asked(ctx, manifest, aside.stamp).await),
        ..Staying::asked(ctx, manifest, aside.withdrawn.clone()).await
    };
    if staying.now.is_none() && !aside::is_noted(returning.at) {
        return Err(cannot(
            plugin,
            &format!(
                "Its data of before the update may hold somebody removed from the household \
                 since: a removal could not be noted, and {plugin} does not say who is in the \
                 household now"
            ),
            format!("Start {plugin}, then undo the update again"),
        ));
    }
    let project = crate::app::project::held(ctx).unwrap_or_default();
    files(ctx, &aside.was, &project).map_err(|why| {
        cannot(
            plugin,
            &format!(
                "Its data of before the update may hold people who left the household since, so \
                 {plugin} first has to start where only this machine reaches it, and it cannot: \
                 {why}"
            ),
            "Take that out, undo the update, then put it back",
        )
    })?;
    Ok(Some(staying))
}

/// [`staying`], with each account the service holds now tried once without a password: asked
/// just before that service stops, and never by a rehearsal.
pub(super) async fn tried(
    ctx: &Ctx,
    returning: &Returning<'_>,
    manifest: &Manifest,
) -> Result<Option<Staying>, Box<Problem>> {
    Ok(match staying(ctx, returning, manifest).await? {
        Some(staying) => Some(staying.trying(ctx, manifest, &returning.aside.to).await),
        None => None,
    })
}

/// What undoing the update `returning` was kept for stops of what leads the household to the
/// service that holds its accounts, and whose accounts it switches off: nothing where no
/// accounts come back with it.
pub(in crate::app::plugins) async fn closing(
    ctx: &Ctx,
    returning: &Returning<'_>,
    (manifest, installed): (&Manifest, &[Installed]),
) -> Vec<Noted> {
    let was = &returning.aside.was;
    if !holds_accounts(was) || returning.aside.state.is_empty() {
        return Vec::new();
    }
    let leading = leading(manifest, installed);
    let running = crate::settings::running(ctx, &leading).await;
    let shut = running.unwrap_or(leading);
    let doors = (!shut.is_empty()).then(|| Noted {
        target: shut.join(", "),
        because: format!(
            "{}: stopped until nobody who must stay out is left in the data of {} that comes \
             back, and nobody reaches anything through it until then",
            shut.join(", "),
            was.plugin
        )
        .into(),
    });
    let accounts = Noted {
        target: was.plugin.clone(),
        because: format!(
            "accounts in {} are switched off, each named in the answer with what lets them in \
             again: of whoever is not in the household now, and of whoever lost their password or \
             chose their first one since. Whoever has stopped administering it since comes back \
             without that role, or switched off where it cannot be taken alone",
            was.plugin
        )
        .into(),
    };
    doors.into_iter().chain([accounts]).collect()
}

/// Keep out again everybody of the older data who is not in the household as `staying`
/// says, `noted` being whether every removal since that data was copied could be noted and
/// `would` holding its accounts: started where this machine alone reaches it, with
/// whatever leads the household there stopped until nobody of them is left in. Where they
/// could not all be kept out, what stopped is in `out`, for [`opened`]; it is noted with
/// `coming`, the version kept meanwhile, before it stops.
///
/// # Errors
///
/// Why somebody could not be kept out again, in the operator's words.
pub(super) async fn withdrawn(
    ctx: &Ctx,
    (staying, noted): (&Staying, bool),
    (would, stack, held): (&Installed, &Path, &[String]),
    (manifest, coming, out): (&Manifest, &Aside, &mut KeptOut),
) -> Result<(), String> {
    if staying.now.is_none() {
        out.said.push(Noted {
            target: would.plugin.clone(),
            because: "it did not say who was in the household before the update was undone, so \
                      only whoever lemonfiber removed since, and whoever had no password when \
                      its data was copied, is kept out of it, and nobody who has stopped \
                      administering it since could be told, so they do so again"
                .into(),
        });
    }
    let unremoved = |why: String| {
        format!(
            "people who left the household since this data was copied may be in it again, and \
             they could not be removed from it: {why}"
        )
    };
    let project = crate::app::project::held(ctx).unwrap_or_default();
    let files = files(ctx, would, &project).map_err(unremoved)?;
    let installed = crate::app::plugins::read_or_empty(ctx);
    let leading = leading(manifest, installed.installed());
    out.shut = crate::settings::running(ctx, &leading).await?;
    if !out.shut.is_empty() {
        aside::shutting(ctx, coming, &out.shut).map_err(|why| why.meaning)?;
        proving::as_it_lies(ctx, stack, &out.shut, Action::Stop).await?;
    }
    let setting = crate::app::targets::hosted(ctx, manifest).map(|server| server.setting);
    out.lifted = Some(lifted(ctx, &would.plugin, setting));
    let removed = removed(
        ctx,
        (would, stack, held),
        &files,
        manifest,
        (staying, noted),
    )
    .await;
    out.is_lasting = matches!(removed, Err(Unkept::Lasting(_)));
    let kept = removed.map_err(|why| match why {
        Unkept::Somebody(why) => unremoved(why),
        Unkept::Accounts(left) => unremoved(said_of(&left)),
        Unkept::Lasting(why) => why,
    })?;
    out.said.extend(kept.said);
    if !out.shut.is_empty() {
        let before = Containers::read(ctx).await;
        let let_go = crate::app::project::let_go(ctx, &out.shut).await;
        let_go.map_err(|why| why.summary)?;
        proving::as_it_lies(ctx, stack, &out.shut, Action::Start).await?;
        let (shut, patience) = (&out.shut, crate::patience::RESTART);
        came_up_within(ctx, manifest, &before, shut, patience, &BTreeSet::new()).await;
        out.shut.clear();
    }
    Ok(())
}

/// Start each of `shut` again, what it leads to being on and the record naming it: what does
/// not run of them, with why.
pub(in crate::app::plugins) async fn opened(ctx: &Ctx, shut: &[String]) -> Option<String> {
    if shut.is_empty() {
        return None;
    }
    let unrisen: Vec<String> = crate::settings::resumed(ctx, shut, shut)
        .await
        .into_iter()
        .map(|(service, why)| {
            let why = crate::settings::unrisen(&service, why).why();
            format!("{service}: {why}")
        })
        .collect();
    (!unrisen.is_empty()).then(|| unrisen.join("; "))
}

/// Start `would` from `files`, and keep out everybody in it who does not belong in the household
/// as `staying` says.
///
/// # Errors
///
/// Why not all of them are out.
async fn removed(
    ctx: &Ctx,
    (would, stack, held): (&Installed, &Path, &[String]),
    files: &[String],
    manifest: &Manifest,
    staying: (&Staying, bool),
) -> Result<Kept, Unkept> {
    raised(ctx, (would, stack, held), files).await?;
    let (server, all) = match answered(ctx, manifest).await {
        Ok(answered) => answered,
        Err(silent) => secured(ctx, manifest, &would.plugin, silent).await?,
    };
    let kept = kept_out(ctx, (would, server.as_ref(), &all), staying, &UNDONE).await;
    kept.map_err(|why| lasting(why, &would.plugin))
}

/// `why`, for good where nobody but administrators whom `plugin` does not switch off is left in
/// it: its adapter comes back with the older data, so another try ends the same.
fn lasting(why: Unkept, plugin: &str) -> Unkept {
    let is_kept = |one: &Stuck| one.is_administrator && !one.is_removed;
    match why {
        Unkept::Accounts(left) if left.iter().all(is_kept) => {
            let each = left.iter().map(|one| unshut(&one.name, plugin, &one.why));
            Unkept::Lasting(each.collect::<Vec<_>>().join(". "))
        }
        why => why,
    }
}

/// The service of `plugin` that holds the accounts with who it holds, where it told neither, for
/// `silent`, since lemonfiber's own account came back without the password held for it, once that
/// account was given it.
///
/// # Errors
///
/// Why it tells neither still.
async fn secured(
    ctx: &Ctx,
    manifest: &Manifest,
    plugin: &str,
    silent: String,
) -> Result<(Arc<dyn source::Fills>, Vec<Member>), Unkept> {
    if !own_refused(ctx, manifest).await {
        return Err(silent.into());
    }
    if let Err(why) = own_secured(ctx, manifest).await {
        let why = why.why();
        return Err(Unkept::Lasting(format!("{}. {why}", own_shut_out(plugin))));
    }
    Ok(answered(ctx, manifest).await?)
}

#[cfg(test)]
mod tests;
