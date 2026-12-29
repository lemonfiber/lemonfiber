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
use crate::app::putting_back::Noted;
use crate::app::staying::alone::{self, said_of, Came, Kept, Stuck, Unkept};
use crate::app::staying::{holds_accounts, is_own, removals, Staying};
use crate::app::{engine, project, quiesced, record, Ctx};
use crate::config::paths::Paths;
use crate::error::codes::restore::STILL_RUNNING;
use crate::error::{Diagnose as _, Problem};
use crate::instant::Instant;
use crate::model::{ComesBack, HouseholdRestored, HouseholdShut};
use crate::plugin::{Installed, Register};
use crate::ports::service::Member;

use super::copy::Copy;
use super::RESTORE;

mod administrator;
mod choosing;
mod foretelling;
mod last;
mod telling;

use administrator::Unrighted;
pub(crate) use choosing::chosen;
pub(super) use foretelling::{foretold, outside};
pub(crate) use last::reading;
use telling::{came, giving, said, stays_shut, stuck_in, unkept, unlocking, unread, untold};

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
    /// When the restore was.
    at: Instant,
    /// How far keeping them out is.
    phase: Phase,
    /// Each who comes back switched on, where who left could not be told.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    back: Vec<Back>,
}

/// How far keeping out whoever left is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Phase {
    /// Nobody is known to be out: what holds the accounts stays stopped.
    Owed,
    /// Whoever could be told is out, and a start named who comes back: that start leaves what
    /// holds the accounts stopped, and the next goes on.
    Naming,
    /// The same, and the restore's own answer named them: the next start goes on.
    Named,
}

/// One who comes back switched on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Back {
    /// The media server's id for their account.
    id: String,
    /// The name it has.
    name: String,
    /// Whether it administers the media server.
    administers: bool,
    /// Whether it is the account lemonfiber signs in with.
    is_own: bool,
}

/// Each of `back` as an answer names them, those that administer the media server first.
fn coming(back: &[Back]) -> Vec<ComesBack> {
    let (first, then): (Vec<&Back>, Vec<&Back>) = back.iter().partition(|one| one.administers);
    first
        .into_iter()
        .chain(then)
        .map(|one| ComesBack {
            name: one.name.clone(),
            administers: one.administers,
            may_keep_out: may_go(back, one),
        })
        .collect()
}

/// Whether `one` of `back` can be kept out: never lemonfiber's own account, nor the only one of
/// them that administers the media server.
fn may_go(back: &[Back], one: &Back) -> bool {
    let mut others = back.iter().filter(|other| other.id != one.id);
    !one.is_own && (!one.administers || others.any(|other| other.administers))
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
            at: ctx.stamp(),
            phase: Phase::Owed,
            back: Vec::new(),
        },
        stood,
    }))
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
        Ok(Some(owed)) => owed.holds() && is_here(ctx, &owed),
        Err(_) => true,
    }
}

impl Owed {
    /// Whether what holds the accounts stays stopped for it.
    fn holds(&self) -> bool {
        self.phase != Phase::Named || !self.staying.barred.is_empty()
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
        Ok(Some(owed)) if owed.holds() && is_here(ctx, &owed) => owed.services,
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
        stays_shut(HouseholdShut {
            why: "Whoever left the household since the backup is first kept out of the restored \
                  accounts, and only then does the media server start"
                .to_owned(),
            remedy: format!("Run {AGAIN}"),
            stuck: Vec::new(),
        })
    })
}

/// Keep out whom the last restore has to, with the stack held, and say what that came to;
/// nothing where it has nobody to keep out, or what holds the accounts is not installed now,
/// which leaves it to be done once it is. The media server is stopped afterwards, but where
/// the account that administers it has to be given a password first: then it stays on where only
/// this machine reaches it.
///
/// Where who left could not be told, everybody who comes back is named, and what holds the
/// accounts does not start with `is_starting`, the start this is part of, which nobody could have
/// read them before.
pub(crate) async fn settled(
    ctx: &Ctx,
    _claim: &engine::Claim,
    is_starting: bool,
) -> Option<HouseholdRestored> {
    let owed = match loaded(ctx) {
        Ok(owed) => owed?,
        Err(why) => return Some(unkept(format!("{}: {}", why.summary, why.meaning), &[])),
    };
    let register = match crate::app::plugins::read(ctx) {
        Ok(register) => register,
        Err(why) => return Some(unkept(why.summary.clone(), &[])),
    };
    let would = register.holds(&owed.plugin)?;
    if owed.phase != Phase::Owed && owed.staying.barred.is_empty() {
        let phase = Phase::Named;
        remembered(ctx, Owed { phase, ..owed });
        return None;
    }
    let kept = kept(ctx, would, &owed.staying).await;
    if !matches!(kept, Err(Unsettled::Unlocked(_) | Unsettled::Bare { .. })) {
        closed(ctx, would).await;
    }
    Some(match kept {
        Ok(kept) => {
            let mut came = came(owed.untold.clone(), &kept);
            last::kept(ctx, (&kept, owed.at), came.household_untold.clone());
            if owed.untold.is_none() || owed.phase != Phase::Owed {
                forgotten(ctx);
                return Some(came);
            }
            let back: Vec<Back> = kept.back.iter().map(Back::of).collect();
            came.household_back = coming(&back);
            let phase = if is_starting {
                came.household_shut = Some(unread());
                Phase::Naming
            } else {
                Phase::Named
            };
            let stuck = Vec::new();
            remembered(
                ctx,
                Owed {
                    back,
                    phase,
                    stuck,
                    ..owed
                },
            );
            came
        }
        Err(Unsettled::Somebody(why)) => unkept(why, &[]),
        Err(Unsettled::Accounts(stuck)) => {
            let shut = unkept(said_of(&stuck), &stuck);
            remembered(ctx, Owed { stuck, ..owed });
            shut
        }
        Err(Unsettled::Unlocked(why)) => stays_shut(HouseholdShut {
            why,
            remedy: unlocking(ctx, would),
            stuck: Vec::new(),
        }),
        Err(Unsettled::Bare { why, held_as }) => stays_shut(HouseholdShut {
            why,
            remedy: giving(ctx, would, &held_as),
            stuck: Vec::new(),
        }),
    })
}

/// Let go of who comes back once what holds the accounts runs: from then on somebody is taken
/// out there.
pub(crate) async fn begun(ctx: &Ctx) {
    let Ok(Some(owed)) = loaded(ctx) else {
        return;
    };
    let is_on = |one: &crate::ports::docker::Container| {
        owed.services.contains(&one.service)
            && one.lifecycle == crate::ports::docker::Lifecycle::Running
    };
    let running = ctx.seams.engine.list(&ctx.settings.project).await;
    if !owed.holds() && running.is_ok_and(|all| all.iter().any(is_on)) {
        forgotten(ctx);
    }
}

impl Back {
    /// `member`, who comes back switched on.
    fn of(member: &Member) -> Self {
        Self {
            id: member.id.clone(),
            name: member.name.clone(),
            administers: member.access.administrator,
            is_own: is_own(member),
        }
    }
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

/// Why the household does not reach the restored accounts yet.
enum Unsettled {
    /// Whoever left could not be kept out of them.
    Somebody(String),
    /// These accounts of them could not be.
    Accounts(Vec<Stuck>),
    /// Whoever administers the media server with them has lost the password they had.
    Unlocked(String),
    /// Lemonfiber's own account opens without a password and could not be given one.
    Bare {
        /// Why it could not be.
        why: String,
        /// The setting the password it is to have is kept under.
        held_as: String,
    },
}

impl From<String> for Unsettled {
    fn from(why: String) -> Self {
        Self::Somebody(why)
    }
}

impl From<Unkept> for Unsettled {
    fn from(why: Unkept) -> Self {
        match why {
            Unkept::Somebody(why) => Self::Somebody(why),
            Unkept::Accounts(stuck) => Self::Accounts(stuck),
            Unkept::Unlocked(why) => Self::Unlocked(why),
        }
    }
}

impl From<Unrighted> for Unsettled {
    fn from(why: Unrighted) -> Self {
        match why {
            Unrighted::Shut(why) => Self::Somebody(why),
            Unrighted::Open { why, held_as } => Self::Bare { why, held_as },
        }
    }
}

/// Start `would` on the restored data where only this machine reaches it, and keep out of it
/// whoever does not belong in the household as `staying` says.
async fn kept(ctx: &Ctx, would: &Installed, staying: &Staying) -> Result<Kept, Unsettled> {
    let manifest = manifest(ctx).map_err(|why| why.summary)?;
    let (files, stack) = (files(ctx, would, &manifest).await?, stack(ctx)?);
    alone::raised(ctx, (would, &stack, &[]), &files).await?;
    let still_open = administrator::righted(ctx, &manifest).await?;
    let (server, all) = alone::answered(ctx, &manifest).await?;
    let accounts = (would, server.as_ref(), all.as_slice());
    let mut kept = alone::kept_out(ctx, accounts, (staying, true), &RESTORED).await?;
    kept.said.extend(still_open.map(|because| Noted {
        target: would.plugin.clone(),
        because,
    }));
    Ok(kept)
}

#[cfg(test)]
mod tests;
