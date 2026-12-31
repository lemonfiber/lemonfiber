//! Keeping a lost device out where its person could not be given a new way in.
//!
//! Leaving everything as it was is right for an ordinary reset and wrong for this one: somebody
//! else may hold the device. So whatever kept the reset from being finished, everything that
//! keeps the device out is tried, each whatever became of the others, and the same command
//! finishes the rest once what was in the way is put right.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use super::agreeing::{self, Agreed};
use super::reading::Kept;
use super::refusals::{
    again, of_keys, share_stays, still_on, switched_off, Ended, Here, Unswitched, NOBODYS_KEYS,
    SEVERAL_KEYS, WATCHING,
};
use super::{named, of_the_request_service, would_be_asked, Password};
use crate::accesses::{on_record, OnRecord};
use crate::app::invite::offering;
use crate::app::{Ctx, Reissuing};
use crate::error::{codes, Problem, Remedy};
use crate::model::{DeviceShutOut, ShutOutBy};
use crate::ports::service::{Member, TakenOut};

/// Whose device is lost.
enum Whose<'s> {
    /// This account's, which administers the media server where `runs_it`.
    Theirs {
        /// The media server that named it.
        server: &'s dyn source::Fills,
        /// The account.
        account: Box<Member>,
        /// Whether it administers the media server, or is owed that right.
        runs_it: bool,
    },
    /// Nobody's: the media server holds no account by that name.
    Nobodys,
    /// The media server did not say who is in the household, and lemonfiber's own record holds
    /// this account alone under that name, no more than its id and name. Its person may have been
    /// renamed since, so the media server is asked nothing about it.
    Remembered(Box<Member>),
    /// The media server did not say, and the record holds more than one account under that name.
    Several,
    /// The media server did not say, and the record names nobody or cannot be read.
    Untold,
}

/// A lost device to shut out, its person's reset not finished.
pub(super) struct Shutting<'s> {
    /// The media server, where it can be asked at all.
    pub(super) server: Option<&'s dyn source::Fills>,
    /// Whose device it is, as they were named.
    pub(super) name: &'s str,
    /// Whether nothing is to be done, only said.
    pub(super) rehearsed: bool,
    /// What became of the password they had, where the reset was agreed to and begun. A yes to
    /// that is a yes to this too, which its reading said.
    pub(super) password: Option<Password>,
}

/// A lost device something can still be done about.
struct Found<'s> {
    /// The stack.
    manifest: Manifest,
    /// The host outside the stack that holds the household's accounts, where one does.
    host: Option<String>,
    /// Whose device it is, never nobody's.
    whose: Whose<'s>,
}

impl Found<'_> {
    /// What can be done where no new way in can be made, and nothing for an administrator's
    /// device, which is dealt with on the command line alone.
    const fn does(&self) -> Option<ShutOutBy> {
        match (&self.whose, &self.host) {
            (Whose::Theirs { runs_it: true, .. }, None) => None,
            (Whose::Theirs { .. }, None) => Some(ShutOutBy::SwitchOff),
            _ => Some(ShutOutBy::EndHere),
        }
    }
}

impl Shutting<'_> {
    /// Shut the device out as far as that goes, `why` being what kept the reset from being
    /// finished, and say what was done, what was not and what finishes it.
    ///
    /// `why` alone where there is nobody to shut out, or nothing is to be done yet.
    pub(super) async fn out(&self, ctx: &Ctx, why: Problem) -> Problem {
        match self.found(ctx, &why).await {
            None => why,
            Some(found) if self.rehearsed => self.would(ctx, &found, why),
            Some(found) => self.did(ctx, &found, why).await,
        }
    }

    /// The same as `asked` over the web API: what can be done, with the offer that agrees to it,
    /// or that it was done. Done at once where the reset was begun.
    ///
    /// # Errors
    ///
    /// `why` where nothing can be done or the account administers the media server, that another
    /// reading was agreed to, and where the media server did not say that it switched the
    /// account off, with what was done all the same.
    pub(super) async fn agreed_out(
        &self,
        ctx: &Ctx,
        asked: &Reissuing,
        why: Problem,
    ) -> Result<DeviceShutOut, Box<Problem>> {
        let Some(found) = self.found(ctx, &why).await else {
            return Err(Box::new(why));
        };
        let Some(does) = found.does() else {
            return Err(Box::new(why));
        };
        let kept = Kept {
            name: self.name,
            host: found.host.as_deref(),
        };
        let here = ends_here(ctx, self.name, &found.whose);
        let requests = would_be_asked(ctx, &found.manifest, true).map(|one| one.said);
        let report = DeviceShutOut {
            name: self.name.to_owned(),
            why: why.summary.clone(),
            does,
            said: kept.would(does, &here, requests),
            rehearsed: true,
            offer: None,
        };
        if self.password.is_none() {
            if let Agreed::Said(offer) = agreeing::to_shut_out(ctx, asked, &report)? {
                return Ok(DeviceShutOut { offer, ..report });
            }
        }
        let done = self.did(ctx, &found, why).await;
        if does == ShutOutBy::SwitchOff && done.code != codes::reissue::SWITCHED_OFF {
            return Err(Box::new(done));
        }
        Ok(DeviceShutOut {
            said: kept.did(does, &done),
            rehearsed: false,
            ..report
        })
    }

    /// What there is to shut out where `why` kept a new way in from being made, or nothing.
    async fn found(&self, ctx: &Ctx, why: &Problem) -> Option<Found<'_>> {
        let nothing_to_ask = [codes::invite::NOBODY_NAMED, codes::invite::NO_MEDIA_SERVER];
        if nothing_to_ask.contains(&why.code) {
            return None;
        }
        let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
        let host = crate::app::targets::accounts_at(ctx, &manifest);
        let whose = self.whose(ctx).await;
        (!matches!(whose, Whose::Nobodys)).then_some(Found {
            manifest,
            host,
            whose,
        })
    }

    /// `why`, with what running this for the lost device does all the same.
    fn would(&self, ctx: &Ctx, found: &Found<'_>, why: Problem) -> Problem {
        match (&found.whose, &found.host) {
            (Whose::Theirs { .. }, None) => would(self.name, why),
            (Whose::Theirs { .. }, Some(_)) => why.or_try(
                Remedy::new(format!(
                    "For the lost device, run this now: it signs {} out of lemonfiber, \
                     revokes every key made for them and asks the request service to sign \
                     everybody out, so where it does the whole household signs in there again, \
                     and says how to end the rest",
                    self.name
                ))
                .with_detail(again(self.name)),
            ),
            (whose, _) => would_here(ctx, self.name, whose, why),
        }
    }

    /// Do everything that keeps the device out, and say what came of each.
    async fn did(&self, ctx: &Ctx, found: &Found<'_>, why: Problem) -> Problem {
        let Found {
            manifest,
            host,
            whose,
        } = found;
        if let Some(host) = host {
            return self.held_outside(ctx, (manifest, host), whose).await;
        }
        let shut = match whose {
            Whose::Theirs {
                server,
                account,
                runs_it,
            } => {
                let shut = switched(ctx, *server, manifest, (account, *runs_it)).await;
                crate::screening::leaving(ctx, manifest, &account.id).await;
                if shut.is_ok() {
                    crate::screening::grants::forgotten(ctx, &account.id);
                    offering::as_it_was(ctx, account, None);
                }
                shut
            }
            Whose::Remembered(account) => Err(Unswitched::Remembered(ended_here(ctx, account))),
            Whose::Several => Err(Unswitched::Several),
            Whose::Nobodys | Whose::Untold => Err(Unswitched::Untold),
        };
        let keys = keys_of(ctx, whose).await;
        let mut requests = everybody_out(ctx, manifest, keys).await;
        if let Some(password) = self.password {
            requests = format!("{requests} {}", password.said());
        }
        match shut {
            Ok(()) => switched_off(self.name, why, requests),
            Err(how) => still_on(self.name, why, (how, requests)),
        }
    }

    /// End what can be ended for a device whose person has their account at `host`: nothing of
    /// that account, so the share stays, and that is said with the ways to end it.
    async fn held_outside(
        &self,
        ctx: &Ctx,
        (manifest, host): (&Manifest, &str),
        whose: &Whose<'_>,
    ) -> Problem {
        let (here, taken_out) = match whose {
            Whose::Theirs { account, .. } => (
                Here::of(out_of_lemonfiber(ctx, manifest, account).await),
                account.taken_out,
            ),
            Whose::Remembered(account) => (
                Here::Remembered(ended_here(ctx, account)),
                TakenOut::NotKnown,
            ),
            Whose::Several => (Here::Several, TakenOut::NotKnown),
            Whose::Nobodys | Whose::Untold => (Here::Untold, TakenOut::NotKnown),
        };
        let keys = keys_of(ctx, whose).await;
        let requests = everybody_out(ctx, manifest, keys).await;
        share_stays(self.name, (host, taken_out), (here, requests))
    }

    /// Whose device it is: as the media server says now, or by lemonfiber's own record where it
    /// does not say.
    async fn whose(&self, ctx: &Ctx) -> Whose<'_> {
        let Some(server) = self.server else {
            return remembered(ctx, self.name);
        };
        let Ok(household) = server.household().await else {
            return remembered(ctx, self.name);
        };
        named(&household, self.name).map_or(Whose::Nobodys, |account| {
            let owed = on_record(ctx)
                .of(&account.id)
                .is_some_and(|held| held.owed.is_some());
            Whose::Theirs {
                server,
                runs_it: account.access.administrator || owed,
                account: Box::new(account.clone()),
            }
        })
    }
}

/// Whose device `name`'s is by lemonfiber's own record of accounts.
fn remembered(ctx: &Ctx, name: &str) -> Whose<'static> {
    let OnRecord::Read(held) = on_record(ctx) else {
        return Whose::Untold;
    };
    let wanted = name.to_lowercase();
    let mut theirs = held
        .accounts
        .into_iter()
        .filter(|(_, access)| access.name.to_lowercase() == wanted);
    match (theirs.next(), theirs.next()) {
        (Some(_), Some(_)) => Whose::Several,
        (Some((id, access)), None) => Whose::Remembered(Box::new(Member {
            id,
            name: access.name,
            ..Member::default()
        })),
        (None, _) => Whose::Untold,
    }
}

/// Switch `account` off, or where that is not to be done or does not happen sign every
/// device out that the media server names for it.
///
/// One that administers the media server, `runs_it`, is left on: switching it off would
/// take that right from it.
async fn switched(
    ctx: &Ctx,
    server: &dyn source::Fills,
    manifest: &Manifest,
    (account, runs_it): (&Member, bool),
) -> Result<(), Unswitched> {
    if !runs_it && server.suspend(&account.id).await.is_ok() {
        return Ok(());
    }
    let devices = devices_out(ctx, server, manifest, &account.id).await;
    let here = sessions_ended(ctx, account);
    Err(if runs_it {
        Unswitched::RunsIt { devices, here }
    } else {
        Unswitched::Tried { devices, here }
    })
}

/// End what `account` has open at lemonfiber: every session, live stream and grant. Whether the
/// sessions were ended, in this process and in any other on this machine.
async fn out_of_lemonfiber(ctx: &Ctx, manifest: &Manifest, account: &Member) -> bool {
    crate::screening::leaving(ctx, manifest, &account.id).await;
    ended_here(ctx, account).sessions
}

/// End what lemonfiber itself holds open for `account`, asking the media server nothing, and what
/// that came to, in this process and in any other on this machine.
fn ended_here(ctx: &Ctx, account: &Member) -> Ended {
    let watching = crate::screening::watching(ctx, &account.id);
    crate::screening::ending(ctx, &account.id);
    Ended {
        sessions: sessions_ended(ctx, account),
        watching,
    }
}

/// End every session `account` has at lemonfiber, in this process and in any other on this
/// machine, and whether they were.
fn sessions_ended(ctx: &Ctx, account: &Member) -> bool {
    let now = ctx.stamp();
    crate::accesses::noted(ctx, account, &mut |access| access.ended = Some(now)).is_ok()
}

/// Revoke every key made for whoever `whose` names, and what is said of that, or that none was.
/// After their sessions ended, since an open one can make another key.
async fn keys_of(ctx: &Ctx, whose: &Whose<'_>) -> &'static str {
    let account = match whose {
        Whose::Theirs { account, .. } | Whose::Remembered(account) => account,
        Whose::Several => return SEVERAL_KEYS,
        Whose::Nobodys | Whose::Untold => return NOBODYS_KEYS,
    };
    let revoked = crate::keys::run::revoked_for(ctx, &account.id).await;
    of_keys(revoked.is_ok())
}

/// Sign everybody out of the request service, where there is one, and what that came to, said
/// after what was said of the `keys`.
async fn everybody_out(ctx: &Ctx, manifest: &Manifest, keys: &str) -> String {
    let mut said = vec![keys.to_owned()];
    said.extend(
        of_the_request_service(ctx, manifest, true)
            .await
            .map(|one| one.said),
    );
    said.join(" ")
}

/// End the sessions of every device the media server names for account `id`; whether it named
/// them and confirmed each.
async fn devices_out(ctx: &Ctx, server: &dyn source::Fills, manifest: &Manifest, id: &str) -> bool {
    let Ok(sessions) = server.sessions(id).await else {
        return false;
    };
    let Some(serving) = crate::app::targets::serving(ctx, manifest).await else {
        return false;
    };
    let mut every = true;
    for session in sessions {
        every &= serving.sign_out(&session.device_id).await.is_ok();
    }
    every
}

/// `why` nothing would be reset, said before it is agreed to, with what agreeing does all the
/// same.
fn would(name: &str, why: Problem) -> Problem {
    why.or_try(
        Remedy::new(
            "To keep the lost device out until then, run this now: it switches the account off, \
             or signs its devices out where it administers the media server",
        )
        .with_detail(again(name)),
    )
}

/// What of `name`'s, whose account `whose` tells, is ended at lemonfiber alone, as a reading says
/// it.
fn ends_here(ctx: &Ctx, name: &str, whose: &Whose<'_>) -> String {
    if let Whose::Theirs { .. } = whose {
        return format!(
            "{name} is signed out of lemonfiber, and every key made for them is revoked."
        );
    }
    let (here, watching) = held_here(ctx, whose);
    format!("The media server does not say who is in the household, so {here}{watching}.")
}

/// What agreeing ends at lemonfiber where the media server does not say who is in the household,
/// and what of a live stream goes on.
fn held_here(ctx: &Ctx, whose: &Whose<'_>) -> (&'static str, String) {
    let watching = match whose {
        Whose::Remembered(account) if crate::screening::watching(ctx, &account.id) => {
            format!(". {WATCHING}")
        }
        _ => String::new(),
    };
    let here = match whose {
        Whose::Remembered(_) => {
            "it ends every session, live stream, grant and key that lemonfiber's own record holds \
             under that name, and somebody renamed since may have to sign in again"
        }
        Whose::Several => {
            "it ends nothing at lemonfiber, because more than one person is on record under that \
             name"
        }
        _ => {
            "it ends nothing at lemonfiber, because nobody can be found on record \
              under that name"
        }
    };
    (here, watching)
}

/// The same where the media server does not say who is in the household: agreeing ends no more
/// than what lemonfiber's own record holds for `whose` alone, and what the request service holds.
fn would_here(ctx: &Ctx, name: &str, whose: &Whose<'_>, why: Problem) -> Problem {
    let (here, watching) = held_here(ctx, whose);
    why.or_try(
        Remedy::new(format!(
            "For the lost device, run this now. The media server does not say who is in the \
             household, so {here}. It asks the request service to sign everybody out, so where it \
             does the whole household signs in there again. It does nothing at the media server{watching}",
        ))
        .with_detail(again(name)),
    )
}
