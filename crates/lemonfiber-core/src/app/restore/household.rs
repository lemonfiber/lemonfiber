//! Keeping out of the household's accounts a restore brings back whoever left since the backup
//! was made: asked of the media server before anything is replaced, and settled on the restored
//! data before anybody but this machine reaches it.
//!
//! | Cut off | What stands | The next start |
//! |---------|-------------|----------------|
//! | while the media server is asked | nothing was replaced | starts everything as it was |
//! | once the restored data is in place | who is owed to be kept out | keeps them out first |
//! | once they are out | what it came to | starts everything |

use std::path::PathBuf;

use lemonfiber_manifest::Manifest;
use serde::{Deserialize, Serialize};

use crate::app::plugins::proving;
use crate::app::staying::alone::{self, said_of, Came, Kept, Stuck, Unkept};
use crate::app::staying::{elsewhere, held_elsewhere, holds_accounts, removals, Out, Staying};
use crate::app::{engine, project, quiesced, record, Ctx};
use crate::backup::Scope;
use crate::config::paths::Paths;
use crate::error::codes::restore::STILL_RUNNING;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::model::{
    HouseholdForetold, HouseholdRestored, HouseholdToldBy as ToldBy, KeptOut, KeptOutHow,
};
use crate::plugin::{Installed, Register};
use crate::ports::service::Untried;

use super::copy::Copy;
use super::RESTORE;

mod last;

pub(crate) use last::standing;

/// What brought the older data back, as what is said of whoever is kept out names it.
const RESTORED: Came = Came {
    when: "the backup was restored",
    since: "the backup",
};

/// The command that tries again to keep somebody out.
const AGAIN: &str = "lemonfiber up";

/// Whom a restore has to keep out, and where that is written down for as long as it has to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Leaving {
    /// Where.
    at: PathBuf,
    /// Whom.
    owed: Owed,
    /// Whether an earlier restore had somebody to keep out still.
    stood: bool,
}

impl Leaving {
    /// Write it down, before any of the accounts it is about is in place.
    ///
    /// # Errors
    ///
    /// Returns the refusal where it could not be written.
    pub(super) fn owed(&self) -> Result<(), Box<Problem>> {
        let _ = std::fs::remove_file(&self.at);
        record::keep(Some(&self.at), &Some(self.owed.clone()))
    }

    /// Take that back, everything being as it was before the restore: whom an earlier one had to
    /// keep out is kept out still.
    pub(super) fn returned(&self) {
        if !self.stood {
            let _ = std::fs::remove_file(&self.at);
        }
    }
}

/// Whom the restored accounts may not let in, and what tells it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Owed {
    /// The plugin whose data holds the accounts.
    plugin: String,
    /// Each of its services, which start only once whoever left is kept out.
    services: Vec<String>,
    /// Who was in the household before, and whom lemonfiber took out since the backup.
    staying: Staying,
    /// What could not be told of who left.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    untold: Option<String>,
    /// Each who could not be kept out when that was last tried.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    stuck: Vec<Stuck>,
}

/// Who is to be kept out of what `copy` brings back, from the media server as it is now: nothing
/// where no accounts come back with it.
///
/// The media server is started alone, where only this machine reaches it, and stopped again.
/// Where an earlier restore still has somebody to keep out it is not asked: whom it holds then
/// is that restore's, and who was in the household before that is known.
///
/// # Errors
///
/// Returns the refusal where whom an earlier restore has to keep out cannot be read, or where
/// the media server does not stop again, with nothing replaced.
pub(super) async fn asked(
    ctx: &Ctx,
    paths: &Paths,
    copy: &Copy,
    made: Instant,
) -> Result<Option<Leaving>, Box<Problem>> {
    let running = crate::app::plugins::read_or_empty(ctx);
    let restored = restored(paths, copy).unwrap_or_else(|| running.clone());
    let Some(would) = holding(&restored).filter(|would| comes_back(would, copy)) else {
        return Ok(None);
    };
    let noted = removals::noted(ctx).unwrap_or_default();
    let removed: Vec<String> = noted.since(made).map(|one| one.id.clone()).collect();
    let earlier = loaded(ctx)?;
    let stood = earlier.is_some();
    let still = earlier.as_ref().and_then(|earlier| earlier.untold.clone());
    let (staying, silent) = match (earlier, holding(&running)) {
        (Some(earlier), _) => (earlier.staying.since(removed), None),
        (None, Some(running)) => now(ctx, running, removed).await?,
        (None, None) => (
            Staying {
                removed,
                ..Staying::default()
            },
            Some("none is installed here".to_owned()),
        ),
    };
    let untold = silent.map(|why| untold(&would.plugin, &why, noted.reaches(made)));
    let untold = untold.or(still);
    Ok(Some(Leaving {
        at: paths.household_owed(),
        owed: Owed {
            plugin: would.plugin.clone(),
            services: would
                .services
                .iter()
                .map(|one| one.service.clone())
                .collect(),
            staying,
            untold,
            stuck: Vec::new(),
        },
        stood,
    }))
}

/// What is said where the media server of now could not say who is in the household, for `why`,
/// `reaches` being whether whoever lemonfiber took out since the backup is known.
fn untold(plugin: &str, why: &str, reaches: bool) -> String {
    let noted = if reaches {
        "whoever lemonfiber removed since the backup is kept out"
    } else {
        "whoever lemonfiber removed since the backup is kept out as far as this machine noted it, \
         which began after the backup was made"
    };
    format!(
        "the media server here could not say who is in the household now ({why}), so only {noted}, \
         and whoever had no password in {plugin} when the backup was made. Look through \
         lemonfiber household for anybody else who left"
    )
}

/// The record of what is installed that `copy` puts in place, where it holds one.
fn restored(paths: &Paths, copy: &Copy) -> Option<Register> {
    let ours = copy.ours();
    let (_, staged) = ours
        .iter()
        .find(|(target, _)| target == paths.config_dir())?;
    let text = std::fs::read_to_string(staged.join(crate::config::paths::PLUGINS)).ok()?;
    Register::parse(&text).ok()
}

/// The plugin of `register` whose own data holds the household's accounts.
pub(super) fn holding(register: &Register) -> Option<&Installed> {
    register.installed().iter().find(|one| holds_accounts(one))
}

/// Whether `copy` puts back files of a service of `would`.
fn comes_back(would: &Installed, copy: &Copy) -> bool {
    let mut services = would.services.iter();
    services.any(|one| copy.serves(&one.service))
}

/// Who is in the household as `running`, the version installed, says once it is started alone,
/// `removed` being whom lemonfiber took out since the backup; and why it did not say, where it
/// did not.
///
/// # Errors
///
/// Returns the refusal where it does not stop again.
async fn now(
    ctx: &Ctx,
    running: &Installed,
    removed: Vec<String>,
) -> Result<(Staying, Option<String>), Box<Problem>> {
    let manifest = manifest(ctx)?;
    let silent = |removed: Vec<String>, why: String| {
        let staying = Staying {
            removed,
            ..Staying::default()
        };
        (staying, Some(why))
    };
    let told = match opened(ctx, running, &manifest).await {
        Err(why) => silent(removed, why),
        Ok(()) => {
            let staying = Staying::asked(ctx, &manifest, removed).await;
            match staying.now {
                None => silent(
                    staying.removed,
                    "it named nobody who administers it".to_owned(),
                ),
                Some(_) => (staying.trying(ctx, &manifest, running).await, None),
            }
        }
    };
    closed(ctx, running).await;
    quiesced::required(ctx, STILL_RUNNING, RESTORE).await?;
    Ok(told)
}

/// Start `would` where only this machine reaches it, until it answers.
async fn opened(ctx: &Ctx, would: &Installed, manifest: &Manifest) -> Result<(), String> {
    let (files, stack) = (files(ctx, would, manifest).await?, stack(ctx)?);
    alone::reached(ctx, (would, &stack, &[]), &files, manifest)
        .await
        .map(|_| ())
}

/// The project as a start would write it from `manifest` and what is installed, and each of the
/// operator's overlays, with `would` where only this machine reaches it; each network of the
/// project is there then, which a stack that was taken down has none of.
///
/// # Errors
///
/// Why it cannot be started there, in the operator's words.
async fn files(ctx: &Ctx, would: &Installed, manifest: &Manifest) -> Result<Vec<String>, String> {
    grounded(ctx).await?;
    let topology = project::topology(ctx, manifest).map_err(|why| why.summary)?;
    let networks = project::networks_ensured(ctx, &topology).await;
    networks.map_err(|why| why.summary)?;
    let register = crate::app::plugins::read(ctx).map_err(|why| why.summary)?;
    let project = project::current(ctx, manifest, register.installed());
    alone::files(ctx, would, &project.text)
}

/// Nothing where the library is where the settings say, which the service that holds the
/// accounts mounts: the engine makes a directory in its place where it is not.
///
/// # Errors
///
/// Why not, in the operator's words.
async fn grounded(ctx: &Ctx) -> Result<(), String> {
    let up = crate::stack::compose::Action::Up;
    let grounded = engine::grounded(ctx, &up).await;
    grounded.map_err(|why| why.summary)
}

/// Stop `would` again. That it stopped is asked by whoever needs it to have.
async fn closed(ctx: &Ctx, would: &Installed) {
    let (services, _) = proving::addressing(ctx, would, &[]);
    let _ = crate::settings::paused(ctx, &services).await;
}

/// The directory the stack is run from.
fn stack(ctx: &Ctx) -> Result<PathBuf, String> {
    crate::app::project::directory(ctx).ok_or_else(|| "nowhere is configured to run it".to_owned())
}

/// What the stack declares.
///
/// # Errors
///
/// Returns the refusal where it cannot be read.
fn manifest(ctx: &Ctx) -> Result<Manifest, Box<Problem>> {
    let read = ctx.stack.checked_manifest(ctx.today());
    read.map_err(|why| Box::new(why.problem()))
}

/// Whom the last restore still has to keep out, where it has.
///
/// # Errors
///
/// Returns the refusal where that is there and cannot be read.
fn loaded(ctx: &Ctx) -> Result<Option<Owed>, Box<Problem>> {
    let at = ctx
        .archives
        .as_ref()
        .map(|kept| kept.paths.household_owed());
    record::read(at.as_deref())
}

/// Whether somebody may still have to be kept out of the household's accounts: also where what
/// says so cannot be read. What holds those accounts not being installed, nobody is let in.
pub(crate) fn stands(ctx: &Ctx) -> bool {
    match loaded(ctx) {
        Ok(None) => false,
        Ok(Some(owed)) => is_here(ctx, &owed),
        Err(_) => true,
    }
}

/// Whether what holds the accounts `owed` is about is installed, or that cannot be told.
fn is_here(ctx: &Ctx, owed: &Owed) -> bool {
    let register = crate::app::plugins::read(ctx);
    register.map_or(true, |register| register.holds(&owed.plugin).is_some())
}

/// Each service that does not start before whoever left is kept out, of `manifest` and
/// `installed`: those that hold the accounts, and those that lead the household to them.
pub(crate) fn shut(ctx: &Ctx, manifest: &Manifest, installed: &[Installed]) -> Vec<String> {
    let mut shut = match loaded(ctx) {
        Ok(Some(owed)) if is_here(ctx, &owed) => owed.services,
        Ok(_) => return Vec::new(),
        Err(_) => {
            let holding = installed.iter().filter(|one| holds_accounts(one));
            let services = holding.flat_map(|one| &one.services);
            services.map(|one| one.service.clone()).collect()
        }
    };
    shut.extend(alone::leading(manifest, installed));
    shut.sort();
    shut.dedup();
    shut
}

/// What is said of a start that is only rehearsed, where somebody is still to be kept out.
pub(crate) fn rehearsed(ctx: &Ctx) -> Option<HouseholdRestored> {
    stands(ctx).then(|| {
        stays_shut(
            "Whoever left the household since the backup is first kept out of the restored \
             accounts, and only then does the media server start."
                .to_owned(),
        )
    })
}

/// Keep out whom the last restore has to, with the stack held, and say what that came to;
/// nothing where it has nobody to keep out, or what holds the accounts is not installed now,
/// which leaves it to be done once it is. The media server is stopped afterwards, but where
/// the account that administers it has to be given a password first: then it stays on where only
/// this machine reaches it.
pub(crate) async fn settled(ctx: &Ctx, _claim: &engine::Claim) -> Option<HouseholdRestored> {
    let owed = match loaded(ctx) {
        Ok(owed) => owed?,
        Err(why) => return Some(unkept(format!("{}: {}", why.summary, why.meaning))),
    };
    let register = match crate::app::plugins::read(ctx) {
        Ok(register) => register,
        Err(why) => return Some(unkept(why.summary.clone())),
    };
    let would = register.holds(&owed.plugin)?;
    let kept = kept(ctx, would, &owed.staying).await;
    if !matches!(kept, Err(Unkept::Unlocked(_))) {
        closed(ctx, would).await;
    }
    Some(match kept {
        Ok(kept) => {
            let came = came(owed.untold, &kept);
            last::kept(ctx, &kept, came.household_untold.clone());
            forgotten(ctx);
            came
        }
        Err(Unkept::Somebody(why)) => unkept(why),
        Err(Unkept::Accounts(stuck)) => {
            let why = said_of(&stuck);
            remembered(ctx, Owed { stuck, ..owed });
            unkept(why)
        }
        Err(Unkept::Unlocked(why)) => stays_shut(format!("{why}. {}", unlocking(ctx, would))),
    })
}

/// Write `owed` down in place of what is there, so each surface says who could not be kept out:
/// one that cannot be written keeps them owed as before.
fn remembered(ctx: &Ctx, owed: Owed) {
    let at = ctx
        .archives
        .as_ref()
        .map(|kept| kept.paths.household_owed());
    let _ = record::keep(at.as_deref(), &Some(owed));
}

/// Who could not be kept out when that was last tried, and why, where somebody could not.
pub(crate) fn unkept_of(ctx: &Ctx) -> Option<String> {
    let owed = loaded(ctx).ok().flatten()?;
    (!owed.stuck.is_empty()).then(|| said_of(&owed.stuck))
}

/// Let go of whom the last restore had to keep out.
fn forgotten(ctx: &Ctx) {
    if let Some(archives) = &ctx.archives {
        let _ = std::fs::remove_file(archives.paths.household_owed());
    }
}

/// Start `would` on the restored data where only this machine reaches it, and keep out of it
/// whoever does not belong in the household as `staying` says.
async fn kept(ctx: &Ctx, would: &Installed, staying: &Staying) -> Result<Kept, Unkept> {
    let manifest = manifest(ctx).map_err(|why| why.summary)?;
    let (files, stack) = (files(ctx, would, &manifest).await?, stack(ctx)?);
    let (server, all) = alone::reached(ctx, (would, &stack, &[]), &files, &manifest).await?;
    let accounts = (would, server.as_ref(), all.as_slice());
    alone::kept_out(ctx, accounts, (staying, true), &RESTORED).await
}

/// How whoever administers `would` gets a password while only this machine reaches it, and what
/// goes on after.
fn unlocking(ctx: &Ctx, would: &Installed) -> String {
    let moved = ctx.settings.env_file.as_deref();
    let moved = moved.and_then(|file| crate::config::store::read(file).ok());
    let moved = moved.map(|file| crate::app::beside::moved(&file));
    let port = |one: &crate::plugin::Placed| {
        let port = one.reached.as_ref()?.port();
        let to = moved.iter().flatten().find(|to| to.service == one.service);
        Some(to.map_or(port, |to| to.to))
    };
    let at = would.services.iter().find_map(port).map_or_else(
        || would.plugin.clone(),
        |port| format!("http://{}:{port}", crate::project::entry::LOOPBACK),
    );
    format!(
        "It runs where only this machine reaches it: open {at} here and set a password on that \
         account, then run {AGAIN}, which looks again first. Until then nobody else reaches it"
    )
}

/// What is said where somebody could not be kept out, for `why`.
fn unkept(why: String) -> HouseholdRestored {
    let why = why.trim_end_matches('.');
    stays_shut(format!(
        "People who left the household since the backup may be in it again, so the media server \
         and what leads there stay stopped: {why}. Run {AGAIN} to try again, or lemonfiber \
         restore <archive> to put another backup back"
    ))
}

/// What is said where the household does not reach the media server, `said` saying why.
fn stays_shut(said: String) -> HouseholdRestored {
    HouseholdRestored {
        household_shut: Some(said),
        ..HouseholdRestored::default()
    }
}

/// What `kept` came to, `untold` being what could not be told of who left.
fn came(untold: Option<String>, kept: &Kept) -> HouseholdRestored {
    HouseholdRestored {
        kept_out: kept
            .out
            .iter()
            .map(|(who, out)| said(&who.name, out))
            .collect(),
        invite_again: kept.joined.iter().map(|one| one.name.clone()).collect(),
        household_untold: untold,
        household_noted: kept.said.clone(),
        household_shut: None,
    }
}

/// What was done with the account `name` was kept out of for `out`.
fn said(name: &str, out: &Out) -> KeptOut {
    let (how, again) = match out {
        Out::Removed => (KeptOutHow::Removed, None),
        Out::Untold(Untried::Outside { .. }) => (KeptOutHow::SwitchedOff, None),
        _ => (
            KeptOutHow::SwitchedOff,
            Some(format!("lemonfiber reissue {name}")),
        ),
    };
    KeptOut {
        name: name.to_owned(),
        how,
        again,
    }
}

/// How a restore of `scope` is to tell who left the household, where the backup, made at `made`,
/// brings its accounts back: `then` being what the backup says is installed, where it holds that.
pub(super) fn foretold(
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
    })
}

/// Said where no media server is installed that could say who is in the household.
const NOBODY_TO_ASK: &str = "no media server is installed here that says who is in the household";

/// What is said of a service of `register` whose accounts are held outside the stack, where the
/// data of one comes back with `copy`.
pub(super) fn outside(ctx: &Ctx, paths: &Paths, copy: &Copy) -> Option<HouseholdRestored> {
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

#[cfg(test)]
mod tests;
