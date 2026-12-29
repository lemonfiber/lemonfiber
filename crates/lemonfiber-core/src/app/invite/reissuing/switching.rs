//! Keeping a lost device out where its person could not be given a new way in.
//!
//! Leaving everything as it was is right for an ordinary reset and wrong for this one: somebody
//! else may hold the device. So whatever kept the reset from being finished, everything that
//! keeps the device out is tried, each whatever became of the others, and the same command
//! finishes the rest once what was in the way is put right.

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use super::refusals::{again, of_keys, share_stays, still_on, switched_off, Here, Unswitched};
use super::{named, of_the_request_service};
use crate::accesses::{on_record, OnRecord};
use crate::app::invite::offering;
use crate::app::Ctx;
use crate::error::{codes, Problem, Remedy};
use crate::ports::service::{Member, TakenOut};

/// Whose device is lost.
enum Whose {
    /// This account's, which administers the media server where `runs_it`.
    Theirs {
        /// The account, no more than its id and name where the media server did not answer.
        account: Box<Member>,
        /// Whether it administers the media server, or is owed that right.
        runs_it: bool,
    },
    /// Nobody's: the media server holds no account by that name.
    Nobodys,
    /// It could not be told.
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
        if matches!(whose, Whose::Nobodys) {
            return why;
        }
        if self.rehearsed {
            return would(self.name, why);
        }
        let shut = match &whose {
            Whose::Theirs { account, runs_it } => {
                let shut = self.switched(ctx, &manifest, account, *runs_it).await;
                crate::screening::leaving(ctx, &manifest, &account.id).await;
                if shut.is_ok() {
                    crate::screening::grants::forgotten(ctx, &account.id);
                    offering::as_it_was(ctx, account, None);
                }
                shut
            }
            Whose::Nobodys | Whose::Untold => Err(Unswitched::Untold),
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
        let account = match &whose {
            Whose::Nobodys => return why,
            Whose::Theirs { account, .. } => Some(account),
            Whose::Untold => None,
        };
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
        let here = match account {
            Some(account) => Here::of(out_of_lemonfiber(ctx, manifest, account).await),
            None => Here::Untold,
        };
        let taken_out = account.map_or(TakenOut::NotKnown, |account| account.taken_out);
        let keys = keys_of(ctx, &whose).await;
        let requests = everybody_out(ctx, manifest, keys).await;
        share_stays(self.name, (host, taken_out), (here, requests))
    }

    /// Whose device it is: from the media server, or from what is on record of its accounts
    /// where it does not answer.
    async fn whose(&self, ctx: &Ctx) -> Whose {
        let record = on_record(ctx);
        let household = match self.server {
            Some(server) => server.household().await.ok(),
            None => None,
        };
        if let Some(household) = household {
            return named(&household, self.name).map_or(Whose::Nobodys, |account| {
                let owed = record
                    .of(&account.id)
                    .is_some_and(|held| held.owed.is_some());
                Whose::Theirs {
                    runs_it: account.access.administrator || owed,
                    account: Box::new(account.clone()),
                }
            });
        }
        let OnRecord::Read(held) = record else {
            return Whose::Untold;
        };
        let wanted = self.name.to_lowercase();
        held.accounts
            .into_iter()
            .find(|(_, access)| access.name.to_lowercase() == wanted)
            .map_or(Whose::Untold, |(id, access)| Whose::Theirs {
                runs_it: access.owed.is_some(),
                account: Box::new(Member {
                    id,
                    name: access.name,
                    ..Member::default()
                }),
            })
    }

    /// Switch `account` off, or where that is not to be done or does not happen sign every
    /// device out that the media server names for it.
    ///
    /// One that administers the media server, `runs_it`, is left on: switching it off would
    /// take that right from it.
    async fn switched(
        &self,
        ctx: &Ctx,
        manifest: &Manifest,
        account: &Member,
        runs_it: bool,
    ) -> Result<(), Unswitched> {
        let Some(server) = self.server else {
            return Err(Unswitched::Tried { devices: false });
        };
        if !runs_it && server.suspend(&account.id).await.is_ok() {
            return Ok(());
        }
        let devices = devices_out(ctx, server, manifest, &account.id).await;
        Err(if runs_it {
            Unswitched::RunsIt { devices }
        } else {
            Unswitched::Tried { devices }
        })
    }
}

/// End what `account` has open at lemonfiber: every session, live stream and grant. Whether the
/// sessions were ended, in this process and in any other on this machine.
async fn out_of_lemonfiber(ctx: &Ctx, manifest: &Manifest, account: &Member) -> bool {
    crate::screening::leaving(ctx, manifest, &account.id).await;
    crate::screening::grants::forgotten(ctx, &account.id);
    let now = ctx.stamp();
    crate::accesses::noted(ctx, account, &mut |access| access.ended = Some(now)).is_ok()
}

/// Revoke every key made for whoever `whose` names, and what is said of that. Nothing where it
/// names nobody. After their sessions ended, since an open one can make another key.
async fn keys_of(ctx: &Ctx, whose: &Whose) -> Option<&'static str> {
    let Whose::Theirs { account, .. } = whose else {
        return None;
    };
    let revoked = crate::keys::run::revoked_for(ctx, &account.id).await;
    Some(of_keys(revoked.is_ok()))
}

/// Sign everybody out of the request service, where there is one, and what that came to, said
/// after what was said of the `keys`.
async fn everybody_out(
    ctx: &Ctx,
    manifest: &Manifest,
    keys: Option<&'static str>,
) -> Option<String> {
    let requests = of_the_request_service(ctx, manifest, true).await;
    let said: Vec<String> = keys
        .map(str::to_owned)
        .into_iter()
        .chain(requests.map(|one| one.said))
        .collect();
    (!said.is_empty()).then(|| said.join(" "))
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
