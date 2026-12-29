//! Keeping out again whoever left the household since the data coming back was copied, before
//! the household can reach the service that holds the accounts.
//!
//! That service first comes on where this machine alone reaches it: published on this
//! machine's own interface, on no network another service is on, and without what the
//! operator's overlays say of either.

use std::collections::BTreeSet;
use std::path::Path;

use lemonfiber_manifest::Manifest;

use super::super::super::aside::{self, Aside, Returning};
use super::super::super::going_back::cannot;
use super::super::super::proving;
use crate::app::engine::{came_up_within, Containers};
use crate::app::putting_back::Noted;
use crate::app::staying::alone::{files, kept_out, leading, reached, said_of, Came, Kept, Unkept};
use crate::app::staying::{holds_accounts, Staying};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::Unsettled;
use crate::plugin::Installed;
use crate::stack::compose::Action;

pub(in crate::app::plugins) use crate::app::staying::alone::unlaid;

/// What brings the older data back, as what is said of whoever is kept out names it.
const UNDONE: Came = Came {
    when: "the update was undone",
    since: "the update",
};

/// What keeping people out came to, and what could not be told of what runs after it.
#[derive(Debug, Default)]
pub(super) struct KeptOut {
    /// Each service that leads the household on and is stopped still.
    pub(super) shut: Vec<String>,
    /// What is said of whoever was kept out, and of what could not be told.
    pub(super) said: Vec<Noted>,
    /// That which image runs could not be told, where it could not.
    pub(super) untold: Option<Unsettled>,
}

/// Who may stay in the household once the data `returning` holds is back: nothing where no
/// accounts come back with it.
///
/// # Errors
///
/// Where whoever was removed since cannot be told, or the version coming back cannot first be
/// started where nobody else reaches it, with nothing changed.
pub(in crate::app::plugins) async fn staying(
    ctx: &Ctx,
    returning: &Returning<'_>,
    manifest: &Manifest,
) -> Result<Option<Staying>, Box<Problem>> {
    let aside = returning.aside;
    let plugin = aside.was.plugin.as_str();
    if !holds_accounts(&aside.was) || aside.state.is_empty() {
        return Ok(None);
    }
    let staying = Staying::asked(ctx, manifest, aside.withdrawn.clone()).await;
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
                      its data was copied, is kept out of it"
                .to_owned(),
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
    let removed = removed(
        ctx,
        (would, stack, held),
        &files,
        manifest,
        (staying, noted),
    )
    .await;
    let kept = removed.map_err(|why| match why {
        Unkept::Somebody(why) => unremoved(why),
        Unkept::Accounts(stuck) => unremoved(said_of(&stuck)),
        Unkept::Unlocked(why) => why,
    })?;
    out.said.extend(kept.said);
    if !out.shut.is_empty() {
        let before = Containers::read(ctx).await;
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
        .iter()
        .map(|(service, why)| format!("{service}: {}", crate::settings::unrisen(service, why)))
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
    let (server, all) = reached(ctx, (would, stack, held), files, manifest).await?;
    kept_out(ctx, (would, server.as_ref(), &all), staying, &UNDONE).await
}

#[cfg(test)]
mod tests;
