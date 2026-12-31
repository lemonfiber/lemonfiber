//! Keeping out again whoever left the household since the data coming back was copied, before
//! the household can reach the service that holds the accounts.
//!
//! That service first comes on where this machine alone reaches it: published on this
//! machine's own interface, on no network another service is on, and without what the
//! operator's overlays say of either.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::capabilities::{identity::source, proxy::front, stream::guard};
use lemonfiber_manifest::Manifest;

use super::super::super::aside::{self, Aside, Returning};
use super::super::super::conformance::{lifted, Lifted};
use super::super::super::going_back::cannot;
use super::super::super::proving;
use crate::app::engine::{came_up_within, Containers};
use crate::app::putting_back::Noted;
use crate::app::staying::roles::{unshut, Roles, Standing};
use crate::app::staying::{
    came_back_reset, came_open, came_shut, holds_accounts, household, left_bare, left_on,
    own_refused, own_shut_out, role_taken, switched_off, unlocked, Out, Staying,
};
use crate::app::Ctx;
use crate::error::Problem;
use crate::model::Unsettled;
use crate::plugin::Installed;
use crate::ports::service::Member;
use crate::stack::compose::Action;

/// What each file a service is started from while only this machine may reach it ends with:
/// the project's, then each overlay's with its number before it.
const CLOSED: &str = ".lemonfiber-closed.yml";

/// The line each such file opens with.
const OURS: &str =
    "# lemonfiber starts a service from this while it undoes an update, then removes it";

/// What brings the older data back, as what is said of whoever is kept out names it.
const UNDONE: &str = "the update was undone";

/// How often a service that has not answered yet is asked again.
const POLL: Duration = Duration::from_millis(500);

/// What a service that leads the household to another fills.
const LEADING: [&str; 2] = [front::CAPABILITY, guard::CAPABILITY];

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

/// Why the older data may not be let in.
enum Unkept {
    /// Somebody of it could not be kept out.
    Somebody(String),
    /// Whoever administers the service with it cannot sign in as they do now, whenever it
    /// comes back.
    Lasting(String),
}

impl From<String> for Unkept {
    fn from(why: String) -> Self {
        Self::Somebody(why)
    }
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
    files(ctx, &aside.was).map_err(|why| {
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
    let files = files(ctx, would).map_err(unremoved)?;
    let installed = crate::app::plugins::read_or_empty(ctx);
    let leading = leading(manifest, installed.installed());
    out.shut = crate::settings::running(ctx, &leading).await?;
    if !out.shut.is_empty() {
        aside::shutting(ctx, coming, &out.shut).map_err(|why| why.meaning)?;
        proving::as_it_lies(ctx, stack, &out.shut, Action::Stop).await?;
    }
    let setting = crate::app::targets::hosted(ctx, manifest).map(|server| server.setting);
    out.lifted = Some(lifted(ctx, &would.plugin, setting));
    let at = laid(stack, files.len());
    let removed = removed(
        ctx,
        (would, stack, held),
        (&at, &files),
        manifest,
        (staying, noted),
    )
    .await;
    unlaid(stack);
    out.is_lasting = matches!(removed, Err(Unkept::Lasting(_)));
    out.said.extend(removed.map_err(|why| match why {
        Unkept::Somebody(why) => unremoved(why),
        Unkept::Lasting(why) => why,
    })?);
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
            number => stack.join(format!("{number}{CLOSED}")),
        })
        .collect()
}

/// Take each such file beneath `stack` away: what goes by its name, is a file and opens with
/// [`OURS`].
pub(in crate::app::plugins) fn unlaid(stack: &Path) {
    let laid = |one: &std::fs::DirEntry| {
        let name = one.file_name().to_string_lossy().into_owned();
        name.strip_suffix(CLOSED)
            .is_some_and(|before| before.chars().all(|one| one.is_ascii_digit()))
            && one.file_type().is_ok_and(|kind| kind.is_file())
            && std::fs::read_to_string(one.path())
                .is_ok_and(|text| text.lines().next() == Some(OURS))
    };
    let entries = std::fs::read_dir(stack).into_iter().flatten().flatten();
    for one in entries.filter(laid) {
        let _ = std::fs::remove_file(one.path());
    }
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
) -> Result<Vec<Noted>, Unkept> {
    for (at, text) in at.iter().zip(files) {
        crate::config::store::write(at, &format!("{OURS}\n{text}"))
            .map_err(|why| why.to_string())?;
    }
    let read: Vec<String> = at.iter().map(|at| at.display().to_string()).collect();
    if let Some(why) = proving::up_from(ctx, would, stack, held, Some(&read)).await {
        return Err(why.into());
    }
    let Some((server, all)) = answering(ctx, manifest).await else {
        return Err(if own_refused(ctx, manifest).await {
            Unkept::Lasting(own_shut_out(&would.plugin))
        } else {
            Unkept::Somebody("the service that holds the accounts did not answer".to_owned())
        });
    };
    let mut said = Vec::new();
    let among = staying.among(&all);
    if staying.now.is_some() && !among.is_told {
        said.push(set_up_anew(&would.plugin, noted)?);
    }
    said.extend(among.last.map(|last| left_on(last, &would.plugin, UNDONE)));
    let bare = among.bare.iter();
    said.extend(bare.map(|one| left_bare(one, &would.plugin)));
    if !among.unlocked.is_empty() {
        let why = unlocked(&among.unlocked, &would.plugin);
        return Err(Unkept::Lasting(why));
    }
    let mut refused = BTreeMap::new();
    for (member, out) in &among.out {
        let kept_out = match out {
            Out::Removed => server.withdraw(&member.id).await,
            Out::Gone | Out::Off | Out::Shut | Out::Open | Out::Reset | Out::Demoted => {
                server.suspend(&member.id).await
            }
        };
        match kept_out {
            Err(why) if member.access.administrator && *out != Out::Removed => {
                refused.insert(member.id.clone(), why.to_string());
            }
            kept_out => kept_out.map_err(|why| format!("{}: {why}", member.name))?,
        }
    }
    let (server, plugin) = (server.as_ref(), would.plugin.as_str());
    let roles = Roles::read(server, &among.out, &refused).await;
    let roles = roles.map_err(|standing| match standing {
        Standing::Unread(why) => Unkept::Somebody(why),
        Standing::Refused(name, why) => Unkept::Lasting(unshut(&name, plugin, &why)),
    })?;
    for (one, out) in among.out {
        let member = &roles.named(staying, one);
        match out {
            Out::Gone => said.push(switched_off(member, plugin, UNDONE)),
            Out::Open => said.push(came_open(member, plugin, UNDONE)),
            Out::Reset => said.push(came_back_reset(member, plugin, UNDONE)),
            Out::Shut => said.push(came_shut(member, plugin, UNDONE)),
            Out::Off => said.extend(role_taken(member, plugin)),
            Out::Demoted => said.push(roles.let_in(server, one, plugin).await),
            Out::Removed => {}
        }
        if !matches!(out, Out::Demoted | Out::Removed) {
            said.extend(roles.said(staying, one, plugin));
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
                  came back, so only whoever lemonfiber removed since, and whoever had no \
                  password when its data was copied, is kept out of it, and nobody who has \
                  stopped administering it since could be told, so they do so again"
            .into(),
    })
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
