//! Keeping a lost device out where its person could not be given a new way in.
//!
//! Leaving everything as it was is right for an ordinary reset and wrong for this one: somebody
//! else may hold the device. So whatever kept the reset from being finished, everything that
//! keeps the device out is tried, each whatever became of the others, and the same command
//! finishes the rest once what was in the way is put right.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use super::refusals::{
    again, of_keys, share_stays, still_on, switched_off, Ended, Here, Unswitched, NOBODYS_KEYS,
    SEVERAL_KEYS, WATCHING,
};
use super::{named, of_the_request_service};
use crate::accesses::{on_record, OnRecord};
use crate::app::invite::offering;
use crate::app::invite::standing::{closed, Back};
use crate::app::Ctx;
use crate::error::{codes, Problem, Remedy};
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
}

impl Shutting<'_> {
    /// Shut the device out as far as that goes, `why` being what kept the reset from being
    /// finished, and say what was done, what was not and what finishes it.
    ///
    /// `why` alone where there is nobody to shut out, or nothing is to be done yet.
    pub(super) async fn out(&self, ctx: &Ctx, why: Problem) -> Problem {
        let nothing_to_ask = [codes::invite::NOBODY_NAMED, codes::invite::NO_MEDIA_SERVER];
        if nothing_to_ask.contains(&why.code) {
            return why;
        }
        let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
            return why;
        };
        if let Some(host) = crate::app::targets::accounts_at(ctx, &manifest) {
            return self.held_outside(ctx, &manifest, &host, why).await;
        }
        let whose = self.whose(ctx).await;
        let shut = match &whose {
            Whose::Nobodys => return why,
            Whose::Theirs { .. } if self.rehearsed => return would(self.name, why),
            _ if self.rehearsed => return would_here(ctx, self.name, &whose, why),
            Whose::Theirs {
                server,
                account,
                runs_it,
            } => {
                let shut = switched(ctx, *server, &manifest, (account, *runs_it)).await;
                crate::screening::leaving(ctx, &manifest, &account.id).await;
                if shut.is_ok() {
                    crate::screening::grants::forgotten(ctx, &account.id);
                    offering::as_it_was(ctx, account, None);
                }
                shut
            }
            Whose::Remembered(account) => Err(Unswitched::Remembered(ended_here(ctx, account))),
            Whose::Several => Err(Unswitched::Several),
            Whose::Untold => Err(Unswitched::Untold),
        };
        let keys = keys_of(ctx, &whose).await;
        let requests = everybody_out(ctx, &manifest, keys).await;
        match shut {
            Ok(()) => switched_off(self.name, why, requests),
            Err(how) => still_on(self.name, why, (how, requests)),
        }
    }

    /// End what can be ended for a device whose person has their account at `host`: nothing of
    /// that account, so the share stays, and that is said with the ways to end it.
    ///
    /// `why` alone where nobody by that name is here.
    async fn held_outside(
        &self,
        ctx: &Ctx,
        manifest: &Manifest,
        host: &str,
        why: Problem,
    ) -> Problem {
        let whose = self.whose(ctx).await;
        let theirs = match &whose {
            Whose::Nobodys => return why,
            Whose::Theirs { .. } => true,
            _ => false,
        };
        if self.rehearsed && !theirs {
            return would_here(ctx, self.name, &whose, why);
        }
        if self.rehearsed {
            return why.or_try(
                Remedy::new(format!(
                    "For the lost device, run this now: it signs {} out of lemonfiber, \
                     revokes every key made for them and asks the request service to sign \
                     everybody out, so where it does the whole household signs in there again, \
                     and says how to end the rest",
                    self.name
                ))
                .with_detail(again(self.name)),
            );
        }
        let (here, taken_out) = match &whose {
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
        let keys = keys_of(ctx, &whose).await;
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

/// Switch `account` off, or where that is not to be done, or the media server does not hold it
/// as switched off afterwards, sign every device out that it names for it.
///
/// One that administers the media server, `runs_it`, is left on: switching it off would
/// take that right from it.
async fn switched(
    ctx: &Ctx,
    server: &dyn source::Fills,
    manifest: &Manifest,
    (account, runs_it): (&Member, bool),
) -> Result<(), Unswitched> {
    if !runs_it {
        let closing = vec![(account.clone(), Back::SwitchedOff)];
        if closed(server, closing).await.left.is_empty() {
            return Ok(());
        }
    }
    let devices = devices_out(ctx, server, manifest, &account.id).await;
    Err(if runs_it {
        Unswitched::RunsIt { devices }
    } else {
        Unswitched::Tried { devices }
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
    let now = ctx.stamp();
    let noted = crate::accesses::noted(ctx, account, &mut |access| access.ended = Some(now));
    Ended {
        sessions: noted.is_ok(),
        watching,
    }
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

/// The same where the media server does not say who is in the household: agreeing ends no more
/// than what lemonfiber's own record holds for `whose` alone, and what the request service holds.
fn would_here(ctx: &Ctx, name: &str, whose: &Whose<'_>, why: Problem) -> Problem {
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
    why.or_try(
        Remedy::new(format!(
            "For the lost device, run this now. The media server does not say who is in the \
             household, so {here}. It asks the request service to sign everybody out, so where it \
             does the whole household signs in there again. It does nothing at the media server{watching}",
        ))
        .with_detail(again(name)),
    )
}
