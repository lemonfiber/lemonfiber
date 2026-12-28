//! Keeping out again whoever left the household since the data coming back was copied, before
//! the household can reach the service that holds the accounts.
//!
//! That service first comes on where this machine alone reaches it: published on this
//! machine's own interface, on no network another service is on, and without what the
//! operator's overlays say of either.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::capabilities::{identity::source, proxy::front, stream::guard};
use lemonfiber_manifest::Manifest;

use super::super::super::aside::{self, Aside, Returning};
use super::super::super::going_back::cannot;
use super::super::super::proving;
use crate::app::putting_back::Noted;
use crate::app::staying::{household, Out, Staying};
use crate::app::Ctx;
use crate::error::Problem;
use crate::plugin::Installed;
use crate::ports::service::Member;

/// What each file a service is started from while only this machine may reach it ends with:
/// the project's, then each overlay's with its number before it.
const CLOSED: &str = "closed.yml";

/// How often a service that has not answered yet is asked again.
const POLL: Duration = Duration::from_millis(500);

/// What a service that leads the household to another fills.
const LEADING: [&str; 2] = [front::CAPABILITY, guard::CAPABILITY];

/// What keeping people out came to.
#[derive(Debug, Default)]
pub(super) struct KeptOut {
    /// Each service that leads the household on and is stopped still.
    pub(super) shut: Vec<String>,
    /// What is said of whoever was kept out, and of what could not be told.
    pub(super) said: Vec<Noted>,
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
    if !staying.tells_nobody_apart() {
        files(ctx, &aside.was).map_err(|why| {
            cannot(
                plugin,
                &format!(
                    "Its data of before the update may hold people who left the household \
                     since, so {plugin} first has to start where only this machine reaches it, \
                     and it cannot: {why}"
                ),
                "Take that out, undo the update, then put it back",
            )
        })?;
    }
    Ok(Some(staying))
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
                      only whoever lemonfiber removed since is kept out of it"
                .to_owned(),
        });
    }
    if staying.tells_nobody_apart() {
        return Ok(());
    }
    let unremoved = |why: String| {
        format!(
            "people who left the household since this data was copied may be in it again, and \
             they could not be removed from it: {why}"
        )
    };
    let files = files(ctx, would).map_err(unremoved)?;
    let installed = crate::app::plugins::read_or_empty(ctx);
    let leading = leading(manifest, installed.installed());
    out.shut = crate::settings::running(ctx, &leading).await?;
    if !out.shut.is_empty() {
        aside::shutting(ctx, coming, &out.shut).map_err(|why| why.meaning)?;
        crate::settings::paused(ctx, &out.shut).await?;
    }
    let at = laid(stack, files.len());
    let removed = removed(
        ctx,
        (would, stack, held),
        (&at, &files),
        manifest,
        (staying, noted),
    )
    .await;
    for at in &at {
        let _ = std::fs::remove_file(at);
    }
    out.said.extend(removed.map_err(unremoved)?);
    let _ = opened(ctx, &out.shut).await;
    out.shut.clear();
    Ok(())
}

/// The project and each of the operator's overlays, with every service of `would` where this
/// machine alone reaches it.
///
/// # Errors
///
/// Naming what stands in the way.
fn files(ctx: &Ctx, would: &Installed) -> Result<Vec<String>, String> {
    let (names, _) = proving::addressing(ctx, would, &[]);
    let project = crate::app::project::held(ctx).unwrap_or_default();
    let (project, own) = crate::project::document::closed(&project, &names)?;
    let mut files = vec![project];
    for overlay in &ctx.settings.overlays {
        let closed = std::fs::read_to_string(overlay)
            .map_err(|why| format!("it cannot be read: {why}"))
            .and_then(|text| crate::project::overlay::closed(&text, &names, &own))
            .map_err(|why| format!("{}: {why}", overlay.display()))?;
        files.push(closed);
    }
    Ok(files)
}

/// Where each of `count` such files is written beneath `stack`.
fn laid(stack: &Path, count: usize) -> Vec<PathBuf> {
    (0..count)
        .map(|number| match number {
            0 => stack.join(CLOSED),
            number => stack.join(format!("{number}.{CLOSED}")),
        })
        .collect()
}

/// Each service that leads the household to another: of the stack's own, and every service
/// of a plugin one of whose services does, each once.
fn leading(manifest: &Manifest, installed: &[Installed]) -> Vec<String> {
    let leads = |provides: &[String]| provides.iter().any(|one| LEADING.contains(&one.as_str()));
    let own = manifest.services.iter().filter(|one| leads(&one.provides));
    let brought = installed
        .iter()
        .filter(|one| one.services.iter().any(|placed| leads(&placed.provides)))
        .flat_map(|one| &one.services);
    own.map(|one| one.id.clone())
        .chain(brought.map(|placed| placed.service.clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Start each of `shut` again, what it leads to being on: what does not run of them, with
/// why.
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

/// Whether a service of `installed` holds the household's accounts.
pub(in crate::app::plugins) fn holds_accounts(installed: &Installed) -> bool {
    let provided = |capability: &String| capability == source::CAPABILITY;
    let mut services = installed.services.iter();
    services.any(|placed| placed.provides.iter().any(provided))
}

/// Start `would` from the project `files` write, each at its own of `at`, and keep out
/// everybody in it who does not belong in the household as `staying` says: what is said of each whose account was
/// not taken away.
///
/// # Errors
///
/// Why not all of them are out.
async fn removed(
    ctx: &Ctx,
    (would, stack, held): (&Installed, &Path, &[String]),
    (at, files): (&[PathBuf], &[String]),
    manifest: &Manifest,
    (staying, noted): (&Staying, bool),
) -> Result<Vec<Noted>, String> {
    for (at, text) in at.iter().zip(files) {
        crate::config::store::write(at, text).map_err(|why| why.to_string())?;
    }
    let read: Vec<String> = at.iter().map(|at| at.display().to_string()).collect();
    if let Some(why) = proving::up_from(ctx, would, stack, held, Some(&read)).await {
        return Err(why);
    }
    let (server, all) = answering(ctx, manifest)
        .await
        .ok_or("the service that holds the accounts did not answer")?;
    let mut said = Vec::new();
    let among = staying.among(&all);
    if staying.now.is_some() && !among.is_told {
        said.push(set_up_anew(&would.plugin, noted)?);
    }
    said.extend(among.last.map(|last| left_on(last, &would.plugin)));
    for (member, out) in among.out {
        let kept_out = match out {
            Out::Removed => server.withdraw(&member.id).await,
            Out::Gone | Out::Off => server.suspend(&member.id).await,
        };
        kept_out.map_err(|why| format!("{}: {why}", member.name))?;
        if out == Out::Gone {
            said.push(switched_off(member, &would.plugin));
        }
    }
    Ok(said)
}

/// What is said of `plugin`, set up anew since the older data was copied, `noted` being whether
/// every removal since could be noted.
///
/// # Errors
///
/// Where one could not be, so somebody removed might be let in unsaid.
fn set_up_anew(plugin: &str, noted: bool) -> Result<Noted, String> {
    if !noted {
        return Err(format!(
            "{plugin} was set up anew since, so who left before that cannot be told, and a \
             removal could not be noted"
        ));
    }
    Ok(Noted {
        target: plugin.to_owned(),
        because: "it had been set up anew since the update and held none of the accounts that \
                  came back, so only whoever lemonfiber removed since is kept out of it"
            .to_owned(),
    })
}

/// What is said of `member`, whose account in `plugin` is switched off since nothing says why
/// they had left, with the one step that switches it on again.
fn switched_off(member: &Member, plugin: &str) -> Noted {
    let name = &member.name;
    let again = if member.access.administrator {
        format!("switch it on again in {plugin}, since they administer it")
    } else {
        format!(
            "run lemonfiber reissue {name} to switch it on again with everything in it, and \
             they choose a new password"
        )
    };
    Noted {
        target: name.clone(),
        because: format!(
            "they were not in the household any more when the update was undone, and the data \
             that came back holds their account, so it is switched off. Where that is a mistake, \
             {again}"
        ),
    }
}

/// What is said of `member`, whose account stays on as the last that administers `plugin`.
fn left_on(member: &Member, plugin: &str) -> Noted {
    Noted {
        target: member.name.clone(),
        because: format!(
            "they were not in the household any more when the update was undone, or were \
             switched off in it, and theirs is the last account that administers {plugin}, so \
             it stays on. To keep them out, let somebody else administer {plugin}, then switch \
             it off there"
        ),
    }
}

/// The service that holds the accounts, once it answers, with who it holds; nothing where it
/// did not within the time a start waits.
async fn answering(
    ctx: &Ctx,
    manifest: &Manifest,
) -> Option<(Arc<dyn source::Fills>, Vec<Member>)> {
    let mut waited = Duration::ZERO;
    loop {
        if let Some(answered) = household(ctx, manifest).await {
            return Some(answered);
        }
        if waited >= ctx.patience {
            return None;
        }
        tokio::time::sleep(POLL).await;
        waited += POLL;
    }
}

#[cfg(test)]
mod tests;
