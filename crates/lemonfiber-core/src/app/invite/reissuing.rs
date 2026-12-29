//! Giving somebody who has an account a new way in to it.
//!
//! The account holds a random password nobody is told from the moment this is asked, so every
//! earlier one is worthless and every session it had is over; what comes back is the
//! invitation to send, with a new personal link. Another administrator of the media server is
//! the exception: nobody becomes an administrator by holding a link, so theirs is shown to the
//! operator once, on the command line.

use lemonfiber_contract::capabilities::identity::source;

use super::{declining, handing, hosting, renewing, Hosted};
use crate::accesses::OnRecord;
use crate::app::{Ctx, Outcome, Reissuing};
use crate::error::Problem;
use crate::invitation::HOURS_TO_CLAIM;
use crate::model::{
    Invitation, InvitationEntry, InvitationStanding, Linked, ResetSignedOut, SignedOutHow,
    SignedOutOf,
};
use crate::ports::service::Member;

mod administering;
mod losing;
mod refusals;
mod switching;

pub(super) use refusals::would_not_reissue;
use refusals::{at_the_terminal, itself, nobody_here, unreadable};

/// Give somebody a new way in to the account they have, and hand back what to send them.
///
/// Asked for a lost device, everybody is signed out of the request service too: it can end no
/// one person's sessions, so that is said first and done only once it is agreed to.
///
/// # Errors
///
/// Returns a [`Problem`] where what is kept of offers and accounts cannot be read or written,
/// where the stack has no media server or it will not answer, where nobody is named or nobody
/// by that name is here, where the account is the one lemonfiber signs in as, where another
/// administrator's is asked for anywhere but at the command line, where nothing serves the page
/// a new password is chosen on, and where the media server would not take the reset. Each but
/// the last comes before anything is changed. Asked for a lost device, one that stops short of
/// a new way in leaves the account switched off instead, and says so.
pub(crate) async fn reissue(ctx: &Ctx, asked: Reissuing) -> Result<Outcome, Box<Problem>> {
    let name = asked.name.trim().to_owned();
    let Hosted {
        server,
        port,
        manifest,
    } = hosting(ctx, &name).await?;
    let server = server.as_ref();
    if crate::app::members::is_lemonfibers_own(&name) {
        return Err(Box::new(itself(&name)));
    }
    let held = super::standing::held(ctx, server).await?;
    let Some(household) = &held.household else {
        return Err(Box::new(unreadable()));
    };
    let wanted = name.to_lowercase();
    let member = household
        .iter()
        .find(|member| member.name.to_lowercase() == wanted)
        .cloned()
        .ok_or_else(|| Box::new(nobody_here(&name)))?;
    let owed = match crate::accesses::on_record(ctx) {
        OnRecord::Unreadable(problem) => return Err(problem),
        held => held.of(&member.id).and_then(|access| access.owed),
    };
    let rehearsed = ctx.dry_run || (asked.lost && !asked.confirm);
    if member.access.administrator || owed.is_some() {
        if !asked.at_the_terminal {
            return Err(Box::new(at_the_terminal(&member.name)));
        }
        super::speaks_passwords(ctx, &manifest)?;
        let reset = administering::Reset {
            server,
            manifest: &manifest,
            member,
            owed,
            lost: asked.lost,
        };
        return reset
            .run(ctx, rehearsed)
            .await
            .map(Outcome::AdministratorReset);
    }

    let renewing = Renewing {
        server,
        manifest: &manifest,
        held: &held,
        member: &member,
        port,
        asked: &asked,
    };
    match renewing.run(ctx, rehearsed).await {
        Err(why) if asked.lost && rehearsed => Err(Box::new(switching::would(&member.name, *why))),
        Err(why) if asked.lost => Err(Box::new(
            switching::off(ctx, server, &manifest, &member, *why).await,
        )),
        said => said.map(Outcome::Invitation),
    }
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
    /// The port a person opens the media server at.
    port: u16,
    /// What was asked.
    asked: &'r Reissuing,
}

impl Renewing<'_> {
    /// Give the account its new way in, or where `rehearsed` say what would come of it.
    ///
    /// # Errors
    ///
    /// Where there is no address to send, where nothing serves the page a new password is
    /// chosen on, and where the account was not given one.
    async fn run(&self, ctx: &Ctx, rehearsed: bool) -> Result<Invitation, Box<Problem>> {
        let Self {
            server,
            manifest,
            held,
            member,
            port,
            asked,
        } = *self;
        let reachable = super::household_address(ctx, port)
            .await
            .ok_or_else(|| Box::new(super::refusals::nowhere_to_send()))?;
        let name = member.name.clone();
        let page = super::served(ctx, manifest).await?;
        if rehearsed {
            let entry = InvitationEntry {
                with_code: asked.with_code,
                signed_out: would_sign_out(ctx, manifest, asked.lost),
                ..InvitationEntry::default()
            };
            return Ok(renewed(name, reachable, (true, entry)));
        }
        let drawn = handing::drawn(ctx, asked.with_code)?;
        let opening = (&page, &drawn);
        crate::screening::leaving(ctx, manifest, &member.id).await;
        let secret = renewing::renewed(ctx, server, held, member, None, opening).await?;
        crate::screening::grants::forgotten(ctx, &member.id);
        let joining = super::joining::carrying(ctx, member, Some(&secret)).await;
        let entry = InvitationEntry {
            signed_out: signed_out(ctx, manifest, asked.lost).await,
            ..super::entered(opening, &secret)
        };
        Ok(Invitation {
            join: joining.join,
            unjoinable: joining.unjoinable,
            ..renewed(name, reachable, (false, entry))
        })
    }
}

/// Where a reset that went through signed its person out, everybody of the request service too
/// where a device is `lost`.
async fn signed_out(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    lost: bool,
) -> Vec<ResetSignedOut> {
    let mut places = here(ctx, manifest);
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let Some(filler) = crate::app::targets::request_service(&fillers) else {
        return places;
    };
    places.push(if lost {
        losing::ended(ctx, &fillers, filler).await
    } else {
        losing::left(fillers.fronted_by(filler).unwrap_or(filler))
    });
    places
}

/// What [`signed_out`] would answer, before anything is done.
fn would_sign_out(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    lost: bool,
) -> Vec<ResetSignedOut> {
    let mut places = here(ctx, manifest);
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    if let Some(filler) = crate::app::targets::request_service(&fillers) {
        let served = fillers.fronted_by(filler).unwrap_or(filler);
        places.push(if lost {
            losing::would_end(filler, served)
        } else {
            losing::left(served)
        });
    }
    places
}

/// The two places a reset always signs its person out of: the media server, and lemonfiber,
/// which asks the media server on their own session.
fn here(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> Vec<ResetSignedOut> {
    let server = crate::app::targets::server_named(ctx, manifest)
        .unwrap_or_else(|| "the media server".to_owned());
    vec![
        ResetSignedOut {
            place: SignedOutOf::MediaServer,
            how: SignedOutHow::SignedOut,
            said: format!("Every device of theirs is signed out of {server}."),
        },
        ResetSignedOut {
            place: SignedOutOf::Lemonfiber,
            how: SignedOutHow::SignedOut,
            said: "Every device of theirs is signed out of lemonfiber.".to_owned(),
        },
    ]
}

/// The invitation a reset account is sent with, `rehearsed` or not.
///
/// `Reset` rather than `Made`, because what the person needs to hear is different: nobody
/// is being invited, and the news is that the password they had has stopped working. The
/// window is the offer's: at the end of it the account is switched off, and kept for another
/// reset rather than removed.
fn renewed(
    name: String,
    reachable: crate::door::Address,
    (rehearsed, entry): (bool, InvitationEntry),
) -> Invitation {
    Invitation {
        name,
        address: reachable.url,
        decline: None,
        join: None,
        unjoinable: None,
        caution: reachable.caution,
        hours: HOURS_TO_CLAIM,
        withdrawn: Vec::new(),
        suspended: Vec::new(),
        rehearsed,
        standing: InvitationStanding::Reset,
        // Whoever it is was already known to the request service, or was never known to
        // it; a new password changes neither.
        linked: Linked::NotTried,
        // A reset changes none of the access somebody already chose for the account.
        applied: None,
        entry,
    }
}
