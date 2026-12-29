//! Offering somebody an account, taking back the ones nobody took up, and giving somebody a
//! new way in to theirs.
//!
//! All three are the same errand seen from different sides, which is why they are one
//! file: an invitation is an account that holds **a password nobody was told**, and a personal
//! link where its person chooses their own. Both commands here end in an [`Invitation`] for
//! the operator to pass on, and both read where to send it through [`reaching`] — an address
//! derived twice is an address the two can disagree about.
//!
//! The link opens a page a service of the stack serves, whether or not a lemonfiber process
//! runs: something only a command could answer would stop working the moment the operator
//! closed the terminal, which is exactly when somebody reads the message they were sent. **No
//! page, no invitation**: that service is also what takes the app's claim and ends a one-time
//! code, so without it whoever was invited could not get in.
//!
//! **Every offer is written down before its account is touched**, with when it runs out. What
//! is written down is the whole of what a sweep takes back: an account it does not name was
//! never an invitation — see [`crate::invitation`].

mod allowing;
pub(crate) mod declining;
mod handing;
pub(crate) mod joining;
mod linking;
mod making;
mod offering;
mod refusals;
mod reissuing;
mod renewing;
mod sharing;
pub(crate) mod standing;

pub(crate) use reissuing::reissue;

use lemonfiber_contract::capabilities::identity::source;

use crate::app::members::{stands, Stands};
use crate::app::{Allowance, Ctx};
use crate::invitation::{Spent, HOURS_TO_CLAIM};
use crate::model::{Applied, Invitation, InvitationEntry, InvitationStanding, Linked};
use crate::ports::service::{Allowed, Member};

use allowing::{allowing, would_not_allow};
use declining::Page;
use handing::Drawn;
use joining::Secret;
use linking::{to_link, told, would_hold, Told};
use refusals::{
    no_code_outside, no_credential, no_media_server, nobody_named, not_told, nowhere_to_send,
    runs_the_server, silent,
};
use standing::{already_here, held, take_back};

/// How somebody is being invited, beside who they are and what they may watch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    /// Whether it was agreed to: a rehearsal of it otherwise.
    pub(crate) confirm: bool,
    /// Whether the operator asked for a one-time code beside the link.
    pub(crate) with_code: bool,
}

/// Offer somebody an account, and withdraw any nobody claimed in time.
///
/// What they may watch is chosen here rather than left for somebody to go and set in
/// the media server afterwards: an account made open and narrowed later is open for as
/// long as it takes anybody to remember, and the person most likely to be given a limit
/// is a child who has been handed the address already.
///
/// Unconfirmed, it is the rehearsal: what the invitation would grant and for how long,
/// with nothing made and nothing taken back. What is being decided is what the person
/// will be able to see, so it is shown before the account exists rather than found
/// out afterwards from what they can see.
///
/// # Errors
///
/// Returns a [`Problem`](crate::error::Problem) where the stack has no media server
/// to hold the account, where it will not answer, where the name is the account that
/// administers it, or where no library goes by a name that was given.
pub(crate) async fn offer(
    ctx: &Ctx,
    name: String,
    allowance: Allowance,
    asked: Asked,
) -> Result<Invitation, Box<crate::error::Problem>> {
    // Trimmed, because the media server keeps the spaces and treats the result as a
    // different person: offering `ana ` beside `ana` makes a second account that
    // reads identically in every list either of them appears in.
    let name = name.trim().to_owned();
    let Reaching {
        server,
        reachable,
        manifest,
    } = reaching(ctx, &name).await?;
    let server = server.as_ref();

    let held = held(ctx, server).await?;
    let already = already_here(&held, &name).cloned();
    // Refused before anything else, a rehearsal included. This is the account the program
    // signs in as, and an offer would write a household member's limits on it.
    if let Some(member) = already
        .as_ref()
        .filter(|member| member.access.administrator)
    {
        return Err(Box::new(runs_the_server(&member.name)));
    }
    let going = going(ctx, &manifest, already, asked.with_code).await?;
    // The one being offered again is not among the ones taken back. This is the account
    // the offer is *for* — so the sweep goes around it, and everybody else's expired
    // invitation is taken as before.
    let sweeping = around(&held.spent, going.member());
    let standing = going.standing();
    // Resolved before the account is made, and in a rehearsal too. A library named
    // wrong is a refusal the operator is owed instead of an account, not after one —
    // and a rehearsal that skipped the check would say an invitation would be made
    // that the real run then refuses.
    let allowed = allowing(server, &allowance).await?;

    // A rehearsal makes no account and takes none back. Both halves of this command
    // change the household, and the one that removes accounts is the half nobody
    // would want rehearsed by doing it. What it can still do is say exactly what
    // would happen, because every part of the answer is known before anything is
    // written: who it is for, the address, what has run out, and what is already
    // there under that name.
    if ctx.dry_run || !asked.confirm {
        return Ok(Invitation {
            name: going.member().map_or(name, |member| member.name.clone()),
            address: reachable.url,
            join: None,
            unjoinable: None,
            caution: reachable.caution,
            hours: HOURS_TO_CLAIM,
            withdrawn: names(&sweeping.withdrawn),
            suspended: names(&sweeping.suspended),
            rehearsed: true,
            standing,
            linked: Linked::NotTried,
            // A rehearsal mints no secret, so there is nothing yet that would open it.
            entry: InvitationEntry {
                with_code: asked.with_code,
                own_account: going.outside().map(str::to_owned),
                ..InvitationEntry::default()
            },
            // Said in full on a rehearsal, because every part of it is known without
            // writing anything: the certificates are a read, and what would be written
            // has already been decided.
            applied: applied(
                server,
                &allowance,
                allowed.as_ref(),
                would_hold(ctx, &manifest, allowed.as_ref()).await,
            )
            .await,
        });
    }

    let taken = take_back(ctx, server, &sweeping).await;

    // The account comes back from whichever this is about, so the operator is told
    // the name somebody signs in as rather than the one they typed — those differ by
    // case whenever an account was already here.
    let (member, secret, entry) = match going {
        Going::Joined(member) => {
            narrowed(server, &member, allowed.as_ref()).await?;
            (member, None, InvitationEntry::default())
        }
        Going::Shared { host, already, .. } => {
            let whom = (name.as_str(), already);
            let member = sharing::shared(ctx, server, &held, whom, allowed.as_ref()).await?;
            (member, None, sharing::entry(host))
        }
        Going::Offered { page, already, .. } => {
            let drawn = handing::drawn(ctx, asked.with_code)?;
            let opening = (&page, &drawn);
            let allowed = allowed.as_ref();
            let (member, secret) = match already {
                Some(member) => {
                    let secret =
                        renewing::renewed(ctx, server, &held, &member, allowed, opening).await?;
                    (member, secret)
                }
                None => making::made(ctx, server, &held, &name, allowed, opening).await?,
            };
            let entry = entered(opening, &secret);
            (member, Some(secret), entry)
        }
    };
    let joining = joining::carrying(ctx, &member, secret.as_ref()).await;

    // The account being narrowed is named only where something was written on it: an
    // offer that says nothing about access must not quietly take a permission off
    // somebody's account one service along.
    let narrowed = allowed.as_ref().map(|_| member.id.as_str());
    let Told { linked, requesting } =
        told(ctx, &manifest, &to_link(&held, &member), narrowed).await;
    let applied = applied(server, &allowance, allowed.as_ref(), requesting).await;

    Ok(Invitation {
        name: member.name,
        address: reachable.url,
        join: joining.join,
        unjoinable: joining.unjoinable,
        caution: reachable.caution,
        hours: HOURS_TO_CLAIM,
        withdrawn: taken.withdrawn,
        suspended: taken.suspended,
        rehearsed: false,
        standing,
        linked,
        applied,
        entry,
    })
}

/// What an invitation hands out of what was `drawn` for it, with the `secret` its link opens by.
fn entered((page, drawn): (&Page, &Drawn), secret: &Secret) -> InvitationEntry {
    let code = drawn.code();
    InvitationEntry {
        link: Some(page.link(&secret.value)),
        link_until: Some(secret.until),
        with_code: code.is_some(),
        code,
        encrypted: Some(page.encrypted),
        signed_out: Vec::new(),
        own_account: None,
    }
}

/// Where an offer is going.
enum Going {
    /// To somebody already in the household, who is only told the house's address.
    Joined(Member),
    /// To somebody who is offered an account.
    Offered {
        /// The page they answer it on.
        page: Page,
        /// The account they have, where they have one.
        already: Option<Member>,
        /// What was found there.
        standing: InvitationStanding,
    },
    /// To somebody the media server is shared with, whose account a service outside the stack
    /// holds.
    Shared {
        /// The host of that service.
        host: String,
        /// The share there is already, where one is.
        already: Option<Member>,
        /// What was found there.
        standing: InvitationStanding,
    },
}

impl Going {
    /// The account that is there, where one is.
    const fn member(&self) -> Option<&Member> {
        match self {
            Self::Joined(member) => Some(member),
            Self::Offered { already, .. } | Self::Shared { already, .. } => already.as_ref(),
        }
    }

    /// What was found where the offer is going.
    const fn standing(&self) -> InvitationStanding {
        match self {
            Self::Joined(_) => InvitationStanding::Joined,
            Self::Offered { standing, .. } | Self::Shared { standing, .. } => *standing,
        }
    }

    /// The host outside the stack that holds the account of whoever is shared with.
    fn outside(&self) -> Option<&str> {
        match self {
            Self::Shared { host, .. } => Some(host),
            Self::Joined(_) | Self::Offered { .. } => None,
        }
    }
}

/// The minor of `identity.source` an account can be offered with a password from.
const PASSWORDS_FROM: u32 = 3;

/// The page an invitation is answered on, where the media server's adapter can give an account
/// the password it starts with. Asked before anything is made or reset.
async fn served(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Result<Page, Box<crate::error::Problem>> {
    speaks_passwords(ctx, manifest)?;
    declining::page(ctx, manifest).await
}

/// Whether the media server's adapter can give an account a password.
///
/// # Errors
///
/// Where it speaks a contract from before that, naming the service.
fn speaks_passwords(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Result<(), Box<crate::error::Problem>> {
    let fillers = super::targets::fillers_here(ctx, manifest);
    let speaks = super::targets::declared(&fillers, source::CAPABILITY, source::MAJOR);
    if speaks.is_some_and(|minor| minor < PASSWORDS_FROM) {
        let name = fillers.filling(source::CAPABILITY).map_or_else(
            || "the media server".to_owned(),
            |(filler, _)| filler.name.clone(),
        );
        return Err(Box::new(declining::before_links(&name)));
    }
    Ok(())
}

/// Where an offer on the account that is `already` there is going, with the page it is answered
/// on. Read before anything is made or reset.
///
/// An account no offer is recorded of is somebody's own, save one that opens to anybody without
/// a password: offering it closes it. Whether somebody took up an
/// invitation is told by what is on record of it and never by the account alone.
///
/// # Errors
///
/// Where that cannot be told, because offering the account again would put somebody out of it,
/// where no page answers an invitation, and where a code `with_code` is asked for an account
/// a service outside the stack holds.
async fn going(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    already: Option<Member>,
    with_code: bool,
) -> Result<Going, Box<crate::error::Problem>> {
    if let Some(host) = super::targets::accounts_at(ctx, manifest) {
        if with_code {
            return Err(Box::new(no_code_outside(&host)));
        }
        return Ok(sharing_with(ctx, host, already).await);
    }
    let standing = match &already {
        None => InvitationStanding::Made,
        Some(member) => {
            let again = if member.last_seen.is_some() {
                InvitationStanding::Reset
            } else {
                InvitationStanding::Made
            };
            match stands(ctx, &member.id).await {
                Stands::In if !member.claimed => again,
                Stands::In => return Ok(Going::Joined(member.clone())),
                Stands::OnlyInvited if member.last_seen.is_some() => again,
                Stands::OnlyInvited => InvitationStanding::Waiting,
                Stands::RanOut => again,
                Stands::NotKnown => return Err(Box::new(not_told(&member.name))),
            }
        }
    };
    Ok(Going::Offered {
        page: served(ctx, manifest).await?,
        already,
        standing,
    })
}

/// Where an offer is going whose person has their account at `host`, `already` shared with or not.
async fn sharing_with(ctx: &Ctx, host: String, already: Option<Member>) -> Going {
    let standing = match already {
        Some(member) if member.claimed => return Going::Joined(member),
        Some(ref member) if stands(ctx, &member.id).await == Stands::OnlyInvited => {
            InvitationStanding::Waiting
        }
        _ => InvitationStanding::Made,
    };
    Going::Shared {
        host,
        already,
        standing,
    }
}

/// What has run out, leaving out the account this offer is for.
fn around(spent: &Spent, already: Option<&Member>) -> Spent {
    let not_this = |gone: &&crate::invitation::Offered| {
        already.is_none_or(|member| member.id != gone.member.id)
    };
    Spent {
        withdrawn: spent.withdrawn.iter().filter(not_this).cloned().collect(),
        suspended: spent.suspended.iter().filter(not_this).cloned().collect(),
    }
}

/// The names of the accounts a sweep reaches.
fn names(spent: &[crate::invitation::Offered]) -> Vec<String> {
    spent.iter().map(|gone| gone.member.name.clone()).collect()
}

/// Hold somebody already in the household to what was chosen, where anything was: an offer that
/// named nothing leaves what they are allowed exactly as their household set it.
async fn narrowed(
    server: &dyn source::Fills,
    member: &Member,
    allowed: Option<&Allowed>,
) -> Result<(), Box<crate::error::Problem>> {
    let Some(allowed) = allowed else {
        return Ok(());
    };
    server
        .allow(&member.id, allowed)
        .await
        .map_err(|_| Box::new(would_not_allow(&member.name, false)))
}

/// What was written on the account, said back in the household's own words.
///
/// **Said so an absence later is explicable.** A restricted member who cannot find half
/// the library is either this setting working or a defect, and an operator with nothing
/// on record cannot tell which — so what was applied travels back on the answer that
/// applied it, including what happened to content the server has no rating for.
///
/// The certificates come off the media server, because the table is the operator's
/// country's rather than this product's. A server that will not answer costs the names
/// and not the limit: the words for the number still read, and what stands in for the
/// names says it stood in.
async fn applied(
    server: &dyn source::Fills,
    allowance: &Allowance,
    allowed: Option<&crate::ports::service::Allowed>,
    requesting: Linked,
) -> Option<Applied> {
    let allowed = allowed?;
    let certificates = server.ratings().await.unwrap_or_default();
    Some(Applied {
        limit: allowance
            .age_limit
            .map(|age| crate::rating::reading(&certificates, Some(age))),
        libraries: allowance.libraries.clone(),
        unrated: allowed.unrated.unwrap_or_default(),
        asking: (requesting == Linked::Made).then_some(crate::asking::Policy::EverythingWaits),
        requesting,
        filtering: crate::age_limit::A_FILTER_NOT_A_LOCK.to_owned(),
    })
}

/// What both halves of this errand need before either can act: a way to reach the media
/// server, and the address a person reaches it at.
struct Reaching {
    /// The media server, asked as its administrator.
    server: std::sync::Arc<dyn source::Fills>,
    /// Where a *person* opens it.
    reachable: crate::door::Address,
    /// The stack, whose request service and media server are found in it — boxed,
    /// because it is carried across every await of an invitation.
    manifest: Box<lemonfiber_manifest::Manifest>,
}

/// Everything an invitation or a reissue needs before it touches anything.
///
/// Shared because both send the same message in the end, and an address derived twice is
/// an address that can differ between the two.
async fn reaching(ctx: &Ctx, name: &str) -> Result<Reaching, Box<crate::error::Problem>> {
    let Hosted {
        server,
        port,
        manifest,
    } = hosting(ctx, name).await?;
    let Some(reachable) = household_address(ctx, port).await else {
        return Err(Box::new(nowhere_to_send()));
    };
    Ok(Reaching {
        server,
        reachable,
        manifest,
    })
}

/// The media server that holds the accounts, before anybody asks where a person opens it.
struct Hosted {
    /// The server, signed in to as the administrator.
    server: std::sync::Arc<dyn source::Fills>,
    /// The port a person opens it at.
    port: u16,
    /// The stack.
    manifest: Box<lemonfiber_manifest::Manifest>,
}

/// The media server and the stack it is in, for an errand about somebody called `name`.
async fn hosting(ctx: &Ctx, name: &str) -> Result<Hosted, Box<crate::error::Problem>> {
    if name.is_empty() {
        return Err(Box::new(nobody_named()));
    }
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(crate::error::Diagnose::problem(&err)))?;
    // Only the client and the port are carried on: the server as the lookup resolved
    // it is not held across what follows.
    let (server, port) = {
        let Some(media) = super::targets::hosted(ctx, &manifest) else {
            return Err(Box::new(no_media_server()));
        };
        let Some(server) = media.identifying(ctx).await else {
            return Err(Box::new(if media.recorded_password(ctx).is_none() {
                no_credential()
            } else {
                silent(media.name(), media.id())
            }));
        };
        (
            server,
            crate::screening::door::household_port(&manifest, media.port),
        )
    };
    Ok(Hosted {
        server,
        port,
        manifest: Box::new(manifest),
    })
}

/// Where a *person* reaches the media server on `port`.
///
/// Neither of the URLs the stack wires itself with: those name a host only this machine or
/// this stack can resolve, and a message carrying one sends somebody an address that cannot
/// open. Asked now rather than remembered, so a machine renamed since the last look answers
/// as it is. Where there is no name and nothing recorded there is no address rather than a
/// guess — an invented one is the one thing that gets sent on, and what gets sent on has to
/// be true.
///
/// Shared by everything that hands a person the way in, because an address derived twice is
/// an address that can differ between the two.
pub(crate) async fn household_address(ctx: &Ctx, port: u16) -> Option<crate::door::Address> {
    let named = ctx.site.name().await;
    crate::door::address(
        named.as_deref(),
        ctx.settings.household_host.as_deref(),
        ctx.environment,
        port,
    )
}

#[cfg(test)]
mod tests;
