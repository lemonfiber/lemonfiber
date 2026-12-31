//! Giving somebody who has an account a new way in to it.
//!
//! The account holds a random password nobody is told from the moment this is asked, so every
//! earlier one is worthless and every session it had is over; what comes back is the
//! invitation to send, with a new personal link. Another administrator of the media server is
//! the exception: nobody becomes an administrator by holding a link, so theirs is shown to the
//! operator once, on the command line.

use lemonfiber_contract::capabilities::identity::source;

use super::renewing::{Password, Unfinished};
use super::{declining, handing, hosting, renewing, Hosted};
use crate::accesses::{Last, OnRecord};
use crate::app::{AskedWhere, Ctx, Outcome, Reissuing};
use crate::error::{codes, Problem};
use crate::invitation::HOURS_TO_CLAIM;
use crate::model::{
    Invitation, InvitationEntry, InvitationStanding, Linked, ResetSignedOut, SignedOutHow,
    SignedOutOf,
};
use crate::ports::service::Member;

mod administering;
mod agreeing;
mod losing;
mod reading;
mod refusals;
mod switching;

pub(super) use agreeing::given_since;
use agreeing::{Agreed, Read};
pub(super) use refusals::would_not_reissue;
use refusals::{at_the_terminal, held_outside, itself, nobody_here, of_keys, unreadable};

/// Give somebody a new way in to the account they have, and hand back what to send them.
///
/// Asked for a lost device, everybody is signed out of the request service too: it can end no
/// one person's sessions, so that is said first and done only once it is agreed to.
///
/// Asked over the web API nothing is done at all until the offer of a reading comes back: what
/// the reset comes to is answered with that offer, and where nothing can be reset and a lost device
/// can still be kept out, what that comes to is answered with an offer of its own.
///
/// # Errors
///
/// Returns a [`Problem`] where what is kept of offers and accounts cannot be read or written,
/// where the stack has no media server or it will not answer, where nobody is named or nobody
/// by that name is here, where the account is the one lemonfiber signs in as, where a service
/// outside the stack holds it, where another
/// administrator's is asked for anywhere but at the command line, where nothing serves the page
/// a new password is chosen on, and where the media server would not take the reset. Each but
/// the last comes before anything is changed. Asked for a lost device, one that stops short of
/// a new way in keeps the device out by everything else there is instead, and says what of it was
/// done and what became of the password they had: a yes to the reset is a yes to that too, which
/// its reading says.
pub(crate) async fn reissue(ctx: &Ctx, asked: Reissuing) -> Result<Outcome, Box<Problem>> {
    let name = asked.name.trim().to_owned();
    let hosted = hosting(ctx, &name).await;
    if crate::app::members::is_lemonfibers_own(&name) {
        return Err(Box::new(itself(&name)));
    }
    let (server, stopped) = match hosted {
        Ok(hosted) => match attempted(ctx, &hosted, (&name, &asked)).await {
            Ok(outcome) => return Ok(outcome),
            Err(stopped) => (Some(hosted.server), stopped),
        },
        Err(why) => (None, Stopped::from(why)),
    };
    let Stopped { why, password } = stopped;
    if !asked.lost || why.code == codes::reissue::REISSUE_MOVED {
        return Err(why);
    }
    let shutting = |rehearsed| switching::Shutting {
        server: server.as_deref(),
        name: &name,
        rehearsed,
        password,
    };
    if asked.asked == AskedWhere::Terminal {
        let rehearsed = agreeing::at_the_terminal(ctx, &asked) != Agreed::Yes;
        return Err(Box::new(shutting(rehearsed).out(ctx, *why).await));
    }
    let shut = shutting(false).agreed_out(ctx, &asked, *why).await;
    shut.map(Outcome::DeviceShutOut)
}

/// A reset that was not finished.
struct Stopped {
    /// Why.
    why: Box<Problem>,
    /// What became of the password the account had, where the reset was agreed to and begun.
    password: Option<Password>,
}

impl From<Box<Problem>> for Stopped {
    fn from(why: Box<Problem>) -> Self {
        Self {
            why,
            password: None,
        }
    }
}

impl From<Unfinished> for Stopped {
    fn from(unfinished: Unfinished) -> Self {
        Self {
            why: unfinished.why,
            password: Some(unfinished.password),
        }
    }
}

/// The reset `asked` for `name`, or what kept it from being finished.
///
/// # Errors
///
/// As [`reissue`], before anything is done for a lost device.
async fn attempted(
    ctx: &Ctx,
    hosted: &Hosted,
    (name, asked): (&str, &Reissuing),
) -> Result<Outcome, Stopped> {
    let Hosted {
        server,
        port,
        manifest,
    } = hosted;
    let server = server.as_ref();
    let held = super::standing::held(ctx, server).await?;
    let Some(household) = &held.household else {
        return Err(Box::new(unreadable()).into());
    };
    let member = named(household, name)
        .cloned()
        .ok_or_else(|| Box::new(nobody_here(name)))?;
    if let Some(host) = crate::app::targets::accounts_at(ctx, manifest) {
        return Err(Box::new(held_outside(&member, &host)).into());
    }
    let access = match crate::accesses::on_record(ctx) {
        OnRecord::Unreadable(problem) => return Err(problem.into()),
        held => held.of(&member.id).cloned().unwrap_or_default(),
    };
    let (owed, last) = (access.owed, access.last());
    if member.access.administrator || owed.is_some() {
        if asked.asked != AskedWhere::Terminal {
            return Err(Box::new(at_the_terminal(&member.name)).into());
        }
        super::speaks_passwords(ctx, manifest)?;
        let rehearsed = agreeing::at_the_terminal(ctx, asked) != Agreed::Yes;
        let reset = administering::Reset {
            server,
            manifest,
            member,
            owed,
            lost: asked.lost,
        };
        return reset
            .run(ctx, rehearsed)
            .await
            .map(Outcome::AdministratorReset)
            .map_err(Stopped::from);
    }
    let renewing = Renewing {
        server,
        manifest,
        held: &held,
        member: &member,
        last,
        port: *port,
        asked,
    };
    renewing.run(ctx).await.map(Outcome::Invitation)
}

/// Whoever of `household` is called `name`, however either is capitalised.
fn named<'h>(household: &'h [Member], name: &str) -> Option<&'h Member> {
    let wanted = name.to_lowercase();
    household
        .iter()
        .find(|member| member.name.to_lowercase() == wanted)
}

/// A reset that ends in a personal link, everything about its person read and nothing changed.
struct Renewing<'r> {
    /// The media server.
    server: &'r dyn source::Fills,
    /// The stack.
    manifest: &'r lemonfiber_manifest::Manifest,
    /// What the media server and the record of offers hold.
    held: &'r super::standing::Held,
    /// Whose account.
    member: &'r Member,
    /// When it was last given a password.
    last: Last,
    /// The port a person opens the media server at.
    port: u16,
    /// What was asked.
    asked: &'r Reissuing,
}

impl Renewing<'_> {
    /// Give the account its new way in, or where that is not agreed to say what would come of
    /// it.
    ///
    /// # Errors
    ///
    /// Where there is no address to send, where nothing serves the page a new password is
    /// chosen on, where another reading than this one was agreed to, and where the account was
    /// not given one, with what became of the password it had.
    async fn run(&self, ctx: &Ctx) -> Result<Invitation, Stopped> {
        let Self {
            server,
            manifest,
            held,
            member,
            last,
            port,
            asked,
        } = *self;
        let reachable = super::sendable(ctx, port).await?;
        let name = member.name.clone();
        let page = super::served(ctx, manifest, held.offers.keeps(Some(member))).await?;
        let places = would_sign_out(ctx, manifest, (asked.lost, false));
        let read = Read {
            member,
            last,
            offer: held.offers.get(&member.id),
            places: &places,
        };
        let agreed = agreeing::to_reset(ctx, asked, read)?;
        if let Agreed::Said(offer) = agreed {
            let entry = InvitationEntry {
                with_code: asked.with_code,
                reach_unknown: page.reach_unknown,
                signed_out: places,
                ..InvitationEntry::default()
            };
            return Ok(Invitation {
                offer,
                ..renewed(name, reachable, (true, entry))
            });
        }
        let drawn =
            handing::drawn(ctx, asked.with_code).map_err(|why| Password::Kept.after(why))?;
        let opening = (&page, &drawn);
        crate::screening::leaving(ctx, manifest, &member.id).await;
        let secret =
            renewing::renewed(ctx, server, held, member, None, opening, Some(last)).await?;
        crate::screening::grants::forgotten(ctx, &member.id);
        let joining = super::joining::carrying(ctx, member, Some(&secret)).await;
        let entry = InvitationEntry {
            signed_out: signed_out(ctx, manifest, &member.id, asked.lost).await,
            ..super::entered(opening, &secret)
        };
        Ok(Invitation {
            join: joining.join,
            unjoinable: joining.unjoinable,
            ..renewed(name, reachable, (false, entry))
        })
    }
}

/// Where a reset that went through signed `member` out, everybody of the request service too
/// where a device is `lost`. Every key made for them is revoked here.
async fn signed_out(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    member: &str,
    lost: bool,
) -> Vec<ResetSignedOut> {
    let revoked = crate::keys::run::revoked_for(ctx, member).await.is_ok();
    let mut places = here(ctx, manifest, revoked);
    places.extend(of_the_request_service(ctx, manifest, lost).await);
    places
}

/// What became of the sessions at the request service, where there is one: everybody's are ended
/// where a device is `lost`.
async fn of_the_request_service(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    lost: bool,
) -> Option<ResetSignedOut> {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let filler = crate::app::targets::request_service(&fillers)?;
    Some(if lost {
        losing::ended(ctx, &fillers, filler).await
    } else {
        losing::left(fillers.fronted_by(filler).unwrap_or(filler))
    })
}

/// What [`signed_out`] would answer, before anything is done, and where a device is `lost` what
/// keeps it out should the reset not be finished: an account that `administers` the media server
/// is never switched off.
fn would_sign_out(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    (lost, administers): (bool, bool),
) -> Vec<ResetSignedOut> {
    let mut places = here(ctx, manifest, true);
    let otherwise = if administers {
        " If the reset cannot be finished, that is still tried."
    } else {
        " If the reset cannot be finished, their account is switched off instead, so the lost \
         device is kept out."
    };
    if let Some(first) = places.first_mut().filter(|_| lost) {
        first.said.push_str(otherwise);
    }
    places.extend(would_be_asked(ctx, manifest, lost));
    places
}

/// What the request service would come to, where there is one: asked to sign everybody out where a
/// device is `lost`, and left as it is otherwise.
fn would_be_asked(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    lost: bool,
) -> Option<ResetSignedOut> {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let filler = crate::app::targets::request_service(&fillers)?;
    let served = fillers.fronted_by(filler).unwrap_or(filler);
    Some(if lost {
        losing::would_end(filler, served)
    } else {
        losing::left(served)
    })
}

/// The two places a reset always signs its person out of: the media server, and lemonfiber,
/// which asks the media server on their own session and where every key made for them is
/// `revoked`.
fn here(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest, revoked: bool) -> Vec<ResetSignedOut> {
    let named = crate::app::targets::server_named(ctx, manifest);
    let server = named.as_deref().unwrap_or("the media server");
    let sessions = if revoked {
        "Every device of theirs is signed out of lemonfiber."
    } else {
        "Every session of theirs at lemonfiber is ended."
    };
    vec![
        ResetSignedOut {
            place: SignedOutOf::MediaServer,
            how: SignedOutHow::SignedOut,
            said: format!("Every device of theirs is signed out of {server}."),
        },
        ResetSignedOut {
            place: SignedOutOf::Lemonfiber,
            how: if revoked {
                SignedOutHow::SignedOut
            } else {
                SignedOutHow::StillSignedIn
            },
            said: format!("{sessions} {}", of_keys(revoked)),
        },
    ]
}

/// The invitation a reset account is sent with, `rehearsed` or not.
///
/// `Reset` rather than `Made`, because what the person needs to hear is different: nobody
/// is being invited, and the news is that the password they had has stopped working. The
/// window is the offer's: at the end of it the account is switched off, and kept for another
/// reset, save one lemonfiber made that nobody was ever in, which is removed.
fn renewed(
    name: String,
    reachable: crate::door::Address,
    (rehearsed, entry): (bool, InvitationEntry),
) -> Invitation {
    Invitation {
        name,
        address: reachable.url,
        join: None,
        unjoinable: None,
        caution: reachable.caution,
        hours: HOURS_TO_CLAIM,
        withdrawn: Vec::new(),
        suspended: Vec::new(),
        rehearsed,
        offer: None,
        standing: InvitationStanding::Reset,
        // Whoever it is was already known to the request service, or was never known to
        // it; a new password changes neither.
        linked: Linked::NotTried,
        // A reset changes none of the access somebody already chose for the account.
        applied: None,
        entry,
    }
}
