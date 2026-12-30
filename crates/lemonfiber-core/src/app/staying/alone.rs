//! The service that holds the household's accounts, on older data, where this machine alone
//! reaches it: published on this machine's own interface, on no network another service is on,
//! and without what the operator's overlays say of either. Whoever does not belong in the
//! household is kept out of it there, before anybody else can reach it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use lemonfiber_contract::capabilities::{
    identity::source, proxy::front, request::gate, request::intake, stream::guard,
};
use lemonfiber_manifest::Manifest;
use serde::{Deserialize, Serialize};

use super::roles::{role_taken, taken_alone, Roles};
use super::{
    administers, came_back_reset, came_open, came_shut, came_untold, household, is_claimed,
    is_offered, left_bare, left_on, left_open, left_outside, left_unsure, switched_off, unlocked,
    Older, Openings, Out, Staying,
};
use crate::app::plugins::proving;
use crate::app::putting_back::Noted;
use crate::app::Ctx;
use crate::config::MEDIA_SERVER_ADMIN_USER;
use crate::model::RoleEnded;
use crate::plugin::Installed;
use crate::ports::service::{Failure, Member};

/// What each file a service is started from while only this machine may reach it ends with:
/// the project's, then each overlay's with its number before it.
pub(crate) const CLOSED: &str = ".lemonfiber-closed.yml";

/// The line each such file opens with.
const OURS: &str =
    "# lemonfiber starts a service from this while it brings older data back, then removes it";

/// How often a service that has not answered yet is asked again.
const POLL: Duration = Duration::from_millis(500);

/// What a service that leads the household to another fills.
const LEADING: [&str; 2] = [front::CAPABILITY, guard::CAPABILITY];

/// What a service that takes the household's requests, on the accounts of another, fills.
const REQUESTING: [&str; 2] = [intake::CAPABILITY, gate::CAPABILITY];

/// What brought the older data back, as what is said of whoever is kept out names it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Came {
    /// What happened, as a clause said after *when*.
    pub(crate) when: &'static str,
    /// What the older data is from before of, as it is said after *since*.
    pub(crate) since: &'static str,
}

/// Why the older data may not be let in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unkept {
    /// Whoever left could not be kept out of it.
    Somebody(String),
    /// These accounts of it could not be.
    Accounts(Vec<Stuck>),
    /// Whoever administers the service with it cannot sign in as they do now, whenever it comes
    /// back.
    Lasting(String),
}

/// One who could not be kept out of the older data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Stuck {
    /// The service's id for their account.
    pub(crate) id: String,
    /// The name it has.
    pub(crate) name: String,
    /// Why they could not be.
    pub(crate) why: String,
    /// Whether the service says that they administer it and are switched on still.
    #[serde(default)]
    pub(crate) is_administrator: bool,
    /// Whether they are to be kept out only since whether their account has a password could not be
    /// told.
    #[serde(default)]
    pub(crate) is_untold: bool,
}

/// Each of `stuck` with why, in words.
pub(crate) fn said_of(stuck: &[Stuck]) -> String {
    let each = stuck.iter().map(|one| format!("{}: {}", one.name, one.why));
    each.collect::<Vec<_>>().join("; ")
}

impl From<String> for Unkept {
    fn from(why: String) -> Self {
        Self::Somebody(why)
    }
}

/// What keeping people out of older data came to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    /// What is said of each who was kept out or stays though the older data says otherwise.
    pub(crate) said: Vec<Noted>,
    /// Each who is kept out, with why.
    pub(crate) out: Vec<(Member, Out)>,
    /// Each who is in the household now, where that is told, and has no account in that data.
    pub(crate) joined: Vec<Member>,
    /// Each who stays with an account that is switched on.
    pub(crate) back: Vec<Member>,
    /// Each whose role of administrator was taken since that data was copied.
    pub(crate) role_ended: Vec<RoleEnded>,
    /// Whose older password works again among them.
    pub(crate) older: Older,
    /// Whether the version that answers offers no way to try an account without a password.
    pub(crate) is_untried: bool,
}

/// The `project` and each of the operator's overlays, with every service of `would` where this
/// machine alone reaches it.
///
/// # Errors
///
/// Naming what stands in the way.
pub(crate) fn files(ctx: &Ctx, would: &Installed, project: &str) -> Result<Vec<String>, String> {
    let (names, _) = proving::addressing(ctx, would, &[]);
    let (project, own) = crate::project::document::closed(project, &names)?;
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
pub(crate) fn unlaid(stack: &Path) {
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
pub(crate) fn leading(manifest: &Manifest, installed: &[Installed]) -> Vec<String> {
    filling(&LEADING, manifest, installed)
}

/// The same of each service that takes the household's requests.
pub(crate) fn requesting(manifest: &Manifest, installed: &[Installed]) -> Vec<String> {
    filling(&REQUESTING, manifest, installed)
}

/// Each service that fills one of `asks`: of the stack's own, and every service of a plugin one
/// of whose services does, each once.
fn filling(asks: &[&str], manifest: &Manifest, installed: &[Installed]) -> Vec<String> {
    let leads = |provides: &[String]| provides.iter().any(|one| asks.contains(&one.as_str()));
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

/// Start `would` from `files`, the project and each overlay as [`files`] gives them, and answer
/// the service that holds the accounts with who it holds.
///
/// # Errors
///
/// Why it could not be started there, or that it did not answer.
pub(crate) async fn reached(
    ctx: &Ctx,
    (would, stack, held): (&Installed, &Path, &[String]),
    files: &[String],
    manifest: &Manifest,
) -> Result<(Arc<dyn source::Fills>, Vec<Member>), String> {
    raised(ctx, (would, stack, held), files).await?;
    answered(ctx, manifest).await
}

/// Start `would` from `files`, and leave none of them behind.
///
/// # Errors
///
/// Why it could not be started there.
pub(crate) async fn raised(
    ctx: &Ctx,
    on: (&Installed, &Path, &[String]),
    files: &[String],
) -> Result<(), String> {
    let up = started(ctx, on, files).await;
    unlaid(on.1);
    up
}

/// The service that holds the accounts with who it holds, once it answers.
///
/// # Errors
///
/// That it did not answer.
pub(crate) async fn answered(
    ctx: &Ctx,
    manifest: &Manifest,
) -> Result<(Arc<dyn source::Fills>, Vec<Member>), String> {
    answering(ctx, manifest)
        .await
        .ok_or_else(|| "the service that holds the accounts did not answer".to_owned())
}

/// Start `would` from `files`, each written at a place of its own beneath `stack`.
async fn started(
    ctx: &Ctx,
    (would, stack, held): (&Installed, &Path, &[String]),
    files: &[String],
) -> Result<(), String> {
    let at = laid(stack, files.len());
    for (at, text) in at.iter().zip(files) {
        crate::config::store::write(at, &format!("{OURS}\n{text}"))
            .map_err(|why| why.to_string())?;
    }
    let read: Vec<String> = at.iter().map(|at| at.display().to_string()).collect();
    let refused = proving::up_from(ctx, would, stack, held, Some(&read)).await;
    refused.map_or(Ok(()), Err)
}

/// Keep everybody of `all`, the accounts `server` holds on the older data of `would`, out who
/// does not belong in the household as `staying` says, `noted` being whether every removal since
/// that data was copied could be noted.
///
/// # Errors
///
/// Why not all of them are out.
pub(crate) async fn kept_out(
    ctx: &Ctx,
    (would, server, all): (&Installed, &dyn source::Fills, &[Member]),
    (staying, noted): (&Staying, bool),
    came: &Came,
) -> Result<Kept, Unkept> {
    let (plugin, when) = (would.plugin.as_str(), came.when);
    if is_claimed(would) && !is_offered(would) && is_held_outside(plugin, server).await? {
        return Ok(Kept {
            said: vec![unsaid_outside(plugin)],
            ..Kept::default()
        });
    }
    let mut said = Vec::new();
    let opens = Openings::tried(ctx, (would, server), staying.asks_of(all)).await;
    let among = staying.among(all, &opens);
    if staying.now.is_some() && !among.is_told {
        said.push(set_up_anew(plugin, noted, came)?);
    }
    said.extend(among.last.map(|last| left_on(last, plugin, when)));
    said.extend(among.bare.iter().map(|one| left_bare(one, plugin)));
    said.extend(
        among
            .unsure
            .iter()
            .map(|one| left_unsure(one, plugin, when)),
    );
    said.extend(among.open.iter().map(|one| left_open(one, plugin)));
    let outside = among.outside.iter();
    said.extend(outside.map(|(one, by)| left_outside(one, plugin, when, by)));
    if !among.unlocked.is_empty() {
        return Err(Unkept::Lasting(unlocked(&among.unlocked, plugin)));
    }
    let mut put = put_all(server, &among.out, (staying, plugin)).await?;
    let roles = Roles::read(server, &put.out).await?;
    let mut kept = Vec::new();
    for (one, out) in put.out {
        let is_in = if out == Out::Demoted {
            let (noted, is_in) = roles.let_in(server, one, plugin).await;
            said.push(noted);
            is_in
        } else {
            said.extend(told_out(&roles.named(staying, one), &out, (plugin, when)));
            said.extend(
                (out != Out::Removed)
                    .then(|| roles.said(staying, one, plugin))
                    .flatten(),
            );
            false
        };
        if staying.ended_role(one) {
            put.role_ended.push(RoleEnded {
                name: one.name.clone(),
                kept_out: !is_in,
            });
        }
        if is_in {
            put.members.push(one);
        } else {
            kept.push((one.clone(), out));
        }
    }
    said.extend(put.said);
    let is_member = |one: &Member| put.members.iter().any(|member| member.id == one.id);
    let is_out = |one: &Member| among.out.iter().any(|(out, _)| out.id == one.id);
    let back = all
        .iter()
        .filter(|one| !one.access.disabled && (!is_out(one) || is_member(one)))
        .cloned()
        .map(|mut one| {
            one.access.administrator &= !is_member(&one);
            one
        });
    let back: Vec<Member> = back.collect();
    let older = staying.reopened(among.is_told, &back, plugin);
    said.extend(older.said(plugin, when));
    let now = staying.now.iter().flatten().filter(|_| among.is_told);
    Ok(Kept {
        said,
        back,
        role_ended: put.role_ended,
        older,
        is_untried: !is_offered(would),
        joined: now
            .filter(|now| !all.iter().any(|one| one.id == now.id))
            .cloned()
            .collect(),
        out: kept,
    })
}

/// Whether `server`, claimed against an account of its own, signs nobody in by a password, which is
/// how one answers whose accounts a host outside the stack holds.
///
/// # Errors
///
/// That it did not say, so switching somebody off might change an account outside the stack.
async fn is_held_outside(plugin: &str, server: &dyn source::Fills) -> Result<bool, Unkept> {
    let signed = server.whoever(MEDIA_SERVER_ADMIN_USER, "", crate::PRODUCT);
    match signed.await {
        Ok(_) => Ok(false),
        Err(Failure::Unsupported { .. }) => Ok(true),
        Err(why) => Err(Unkept::Somebody(format!(
            "{plugin} did not say whether its accounts are held outside this computer: {why}"
        ))),
    }
}

/// What is said of `plugin`, whose accounts are held outside the stack though it does not say so.
fn unsaid_outside(plugin: &str) -> Noted {
    Noted {
        target: plugin.to_owned(),
        because: format!(
            "it signs nobody in by a password, so the household's accounts are held outside this \
             computer: they stay as they are and nobody is kept out. Update {plugin} with \
             lemonfiber plugin update {plugin} {plugin}, so that this is known beforehand"
        ),
    }
}

/// Everybody of older data who was to be kept out, once `server` was asked for each of them.
#[derive(Default)]
struct Put<'a> {
    /// Each who is out, as far as it says.
    out: Vec<(&'a Member, Out)>,
    /// Each who is in as a member, a role they do not have any more being gone.
    members: Vec<&'a Member>,
    /// Each whose role was taken since.
    role_ended: Vec<RoleEnded>,
    /// What is said of each of `members`.
    said: Vec<Noted>,
}

/// Take each of `out` out of `server`, which `plugin` runs, or switch them off there.
///
/// # Errors
///
/// Naming each who could not be.
async fn put_all<'a>(
    server: &dyn source::Fills,
    out: &[(&'a Member, Out)],
    (staying, plugin): (&Staying, &str),
) -> Result<Put<'a>, Unkept> {
    let (mut put, mut stuck) = (Put::default(), Vec::new());
    for (member, out) in out {
        match put_out(server, member, out).await {
            Ok(Became::Out) => put.out.push((*member, out.clone())),
            Ok(Became::Gone) => {}
            Ok(Became::Member) => {
                put.members.push(*member);
                put.said.push(taken_alone(member, plugin));
                put.role_ended.push(RoleEnded {
                    name: member.name.clone(),
                    kept_out: false,
                });
            }
            Err(why) => stuck.push(Stuck {
                is_untold: matches!(out, Out::Untold(_)) && !staying.ended_role(member),
                ..why
            }),
        }
    }
    if stuck.is_empty() {
        Ok(put)
    } else {
        Err(Unkept::Accounts(stuck))
    }
}

/// What is said of `member`, kept out of `plugin` for `out` when the older data came back as
/// `when` says; nothing where they were removed again.
fn told_out(member: &Member, out: &Out, (plugin, when): (&str, &str)) -> Option<Noted> {
    match out {
        Out::Gone => Some(switched_off(member, plugin, when)),
        Out::Open => Some(came_open(member, plugin, when)),
        Out::Reset => Some(came_back_reset(member, plugin, when)),
        Out::Shut => Some(came_shut(member, plugin, when)),
        Out::Untold(why) => Some(came_untold(member, plugin, when, why)),
        Out::Off => role_taken(member, plugin),
        Out::Removed | Out::Demoted => None,
    }
}

/// What became of somebody who was to be kept out.
enum Became {
    /// They are out.
    Out,
    /// They had no account there any more.
    Gone,
    /// They are switched on, and administer the service no more, which is all there was to take.
    Member,
}

/// Take `member` out of `server` or switch them off there, as `out` says, and what became of them.
/// Where it refuses, what it then says of them counts.
///
/// # Errors
///
/// That they are not out, and why.
async fn put_out(server: &dyn source::Fills, member: &Member, out: &Out) -> Result<Became, Stuck> {
    let kept_out = if *out == Out::Removed {
        server.withdraw(&member.id).await
    } else {
        server.suspend(&member.id).await
    };
    let Err(why) = kept_out else {
        return Ok(Became::Out);
    };
    let left = server.household().await.unwrap_or_default();
    let is_told = left.iter().any(|one| one.access.administrator);
    let now = left.iter().find(|one| one.id == member.id);
    let is_member = now.is_some_and(|now| !now.access.administrator && !now.access.disabled);
    match now {
        None if is_told => Ok(Became::Gone),
        Some(_) if *out == Out::Demoted && is_member => Ok(Became::Member),
        _ => Err(Stuck {
            id: member.id.clone(),
            name: member.name.clone(),
            why: why.to_string(),
            is_administrator: now.is_some_and(administers),
            is_untold: false,
        }),
    }
}

/// What is said of `plugin`, set up anew since the older data was copied, `noted` being whether
/// every removal since could be noted.
///
/// # Errors
///
/// Where one could not be, so somebody removed might be let in unsaid.
fn set_up_anew(plugin: &str, noted: bool, came: &Came) -> Result<Noted, String> {
    if !noted {
        return Err(format!(
            "{plugin} was set up anew since, so who left before that cannot be told, and a \
             removal could not be noted"
        ));
    }
    Ok(Noted {
        target: plugin.to_owned(),
        because: format!(
            "it had been set up anew since {} and held none of the accounts that came back, so \
             only whoever lemonfiber removed since, and whoever had no password when its data was \
             copied, is kept out of it, and nobody who has stopped administering it since could be \
             told, so they do so again",
            came.since
        ),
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
