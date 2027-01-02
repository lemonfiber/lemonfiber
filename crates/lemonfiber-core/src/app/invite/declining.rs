//! The page an invitation is answered on, and the invitations the service behind it acts on.
//!
//! The service is handed each invitation as the hash of its secret, with the password its
//! account holds sealed under that secret. The secret itself goes out once, in the links, and
//! is kept nowhere: offering the same person again mints another, so an older link opens
//! nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use lemonfiber_contract::capabilities::invite::decline;

use crate::app::Ctx;
use crate::app::targets::{Spoken, spoken};
use crate::error::{Problem, Remedy, codes};
use crate::invitation::{Offer, Offers, on_record};
use crate::ports::http::{Method, Request};
use crate::ports::service::{
    Claimed, Declinable, Declined, Declining, Household, Invitations, Lapsed, Member, TakenBack,
};
use crate::wiring::Fillers;

/// The decline service's id in the stack manifest.
pub(crate) const SERVICE: &str = "decline";

/// The minor of `invite.decline` an invitation carries its sealed password from, and the service
/// is told which media server it acts on.
const LINKS_FROM: u32 = 1;

/// The minor of `invite.decline` the service is told from which accounts were there before an
/// invitation, and removes none of those, and whose locks it may take over.
const TOLD_WHOSE_FROM: u32 = 2;

/// Whether `filler`, the decline service, speaks a contract from before personal links. One not
/// asked over that contract is not told apart here.
pub(crate) fn from_before_links(filler: &crate::wiring::Filler) -> bool {
    from_before(filler, LINKS_FROM)
}

/// Whether `filler`, the decline service, speaks a contract from before it is told which accounts
/// to keep and whose locks it may take over.
pub(crate) fn from_before_whose(filler: &crate::wiring::Filler) -> bool {
    from_before(filler, TOLD_WHOSE_FROM)
}

/// Whether `filler`, the decline service, speaks its contract at a minor below `minor`.
fn from_before(filler: &crate::wiring::Filler, minor: u32) -> bool {
    filler
        .declares(decline::CAPABILITY, decline::MAJOR)
        .is_some_and(|declared| declared < minor)
}

/// How long the page's own address may take to answer over HTTPS.
const ANSWERS_WITHIN: std::time::Duration = std::time::Duration::from_secs(5);

/// The decline service, where the stack runs one.
pub(crate) fn service(
    services: &[lemonfiber_manifest::Service],
) -> Option<&lemonfiber_manifest::Service> {
    services.iter().find(|service| service.id == SERVICE)
}

/// The service, with whether it is told which accounts to keep.
#[derive(Clone, Copy)]
pub(crate) struct Ending<'a> {
    /// The service.
    pub(crate) service: &'a dyn Declining,
    /// Whether it can be told that an account is switched off where its invitation runs out and
    /// never removed.
    pub(crate) keeps: bool,
}

/// Whether the service of the stack `ctx` runs ends `offer`, an [open](crate::invitation::Stage::Open) one, by
/// itself where it runs out.
///
/// It does once it is handed it, and it is handed only what it can be told to keep: the record
/// of 0.19.2 does not say that lemonfiber made the account, and one below that minor removes it.
pub(crate) fn ends(ctx: &Ctx, offer: &Offer) -> bool {
    let manifest = ctx.stack.checked_manifest(ctx.today());
    offer.claim.is_some()
        && manifest.is_ok_and(|manifest| {
            crate::app::targets::fillers_here(ctx, &manifest)
                .filling(decline::CAPABILITY)
                .is_some_and(|(filler, _)| !from_before_whose(filler))
        })
}

/// The invitation `offer`, an [open](crate::invitation::Stage::Open) one on `member`, is handed over as. Nothing
/// where somebody chose a password since, which the service would read no claim of.
///
/// Nothing opens what stands where its sealed password would: its page declines it and chooses
/// nothing. Where the media server tells of passwords it is dated past the moment 0.19.2 may
/// have taken one off the account itself, which the service would take for a claim.
fn kept_open(offer: &Offer, member: &Member) -> Option<Declinable> {
    if member.tells_password && member.claimed {
        return None;
    }
    let issued = if member.tells_password {
        offer.emptied()
    } else {
        offer.offered
    };
    Some(Declinable {
        token: offer.claim.clone()?,
        account: member.id.clone(),
        name: member.name.clone(),
        issued: issued.seconds(),
        lapses: offer.lapses.seconds(),
        sealed: String::new(),
        code: false,
        keep: true,
    })
}

/// The invitations the service acts on, from the offers still out.
///
/// An offer is in them once its account holds the password it was offered with, for as long as
/// `household` holds that account. Whether somebody took it up is the service's own record to
/// tell, and never read from the account: a media server may call every one claimed.
///
/// An [open](crate::invitation::Stage::Open) one is in them where the service `keeps` the accounts it is told to.
/// One that does not speaks a minor below [`TOLD_WHOSE_FROM`], and takes no invitation without being told how
/// a claimed account is told.
pub(super) fn invitations(offers: &Offers, household: &[Member], keeps: bool) -> Invitations {
    Invitations {
        claimed: (!keeps).then_some(Claimed::OwnWrites),
        invitations: offers
            .iter()
            .filter_map(|(id, offer)| {
                let member = household.iter().find(|member| &member.id == id)?;
                if offer.is_open() {
                    return keeps.then(|| kept_open(offer, member)).flatten();
                }
                Some(Declinable {
                    token: offer.claim.as_ref()?.as_str().to_owned(),
                    account: id.clone(),
                    name: member.name.clone(),
                    issued: offer.offered.seconds(),
                    lapses: offer.lapses.seconds(),
                    sealed: offer.sealed.clone()?,
                    code: offer.code,
                    keep: !offer.made,
                })
            })
            .collect(),
        least: u32::try_from(crate::admission::LEAST).ok(),
    }
}

/// The decline service as the core asks it: over `invite.decline`, where the service
/// filling it speaks it.
///
/// Nothing where nothing fills it, where its filler speaks nothing, or where it speaks
/// the contract and cannot be asked over it.
pub(crate) async fn asked(ctx: &Ctx, fillers: &Fillers) -> Option<Arc<dyn Declining>> {
    let (filler, _) = fillers.filling(decline::CAPABILITY)?;
    match spoken(ctx, filler, decline::CAPABILITY, decline::MAJOR).await {
        Spoken::Over(adapter) => Some(Arc::new(decline::Adapter(adapter))),
        Spoken::Unanswered | Spoken::Not => None,
    }
}

/// Whether the service filling `invite.decline` may be handed a key the media server
/// `server` holds: the key administers the whole server, so it crosses only where any of
/// that server's credentials may.
pub(crate) fn may_hold(fillers: &Fillers, server: &crate::wiring::Filler) -> bool {
    fillers
        .filling(decline::CAPABILITY)
        .is_some_and(|(filler, _)| crate::wiring::crosses(server.holder(), filler.holder()))
}

/// The accounts whose standing offer was declined: the ones whose offer's token the
/// decline service answers a refusal for.
///
/// Matched on the token rather than the account, so an account offered again since it
/// was declined, under a new token, is an invitation again rather than still declined.
/// A service that cannot be asked, or does not answer, declines nobody.
pub(crate) async fn declined(ctx: &Ctx, offers: &Offers) -> BTreeSet<String> {
    let Some(declining) = here(ctx).await else {
        return BTreeSet::new();
    };
    declining
        .refusals()
        .await
        .map_or_else(|_| BTreeSet::new(), |refusals| refused(offers, &refusals))
}

/// The decline service of the stack written to disk, as the core asks it.
pub(crate) async fn here(ctx: &Ctx) -> Option<Arc<dyn Declining>> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    asked(ctx, &crate::app::targets::fillers_here(ctx, &manifest)).await
}

/// Whether `offer`'s token is the one `hash` names.
fn tokened(offer: &crate::invitation::Offer, hash: &str) -> bool {
    offer
        .claim
        .as_ref()
        .is_some_and(|token| token.as_str() == hash)
}

/// The accounts among `offers` whose token `refusals` holds a refusal of.
fn refused(offers: &Offers, refusals: &[Declined]) -> BTreeSet<String> {
    offers
        .iter()
        .filter(|(_, offer)| refusals.iter().any(|one| tokened(offer, &one.token)))
        .map(|(id, _)| id.clone())
        .collect()
}

/// The accounts the decline service removed when their offer's window closed, each
/// against the name it was made under.
///
/// Matched on the offer's token, as a refusal is, so a removal recorded against an
/// earlier offer of the same account says nothing about the one standing now. A service
/// that cannot be asked, or does not answer, removed nobody.
pub(crate) async fn removed_at_lapse(ctx: &Ctx, offers: &Offers) -> BTreeMap<String, String> {
    let Some(declining) = here(ctx).await else {
        return BTreeMap::new();
    };
    declining
        .lapses()
        .await
        .map_or_else(|_| BTreeMap::new(), |lapses| removed(offers, &lapses))
}

/// The accounts among `offers` whose token `lapses` holds the removal of.
fn removed(offers: &Offers, lapses: &[Lapsed]) -> BTreeMap<String, String> {
    offers
        .iter()
        .filter_map(|(id, offer)| {
            let lapse = lapses.iter().find(|one| tokened(offer, &one.token))?;
            (lapse.outcome == TakenBack::Removed && &lapse.account == id)
                .then(|| (id.clone(), lapse.name.clone()))
        })
        .collect()
}

/// Where an invitation is answered: the service behind the page, and the page's address.
pub(super) struct Page {
    /// The service that answers it.
    declining: Arc<dyn Declining>,
    /// Whether it is told which accounts to keep.
    keeps: bool,
    /// The page's address, [`TOKEN`] where an invitation's secret goes.
    address: String,
    /// Whether what is typed on it is encrypted on its way.
    pub(super) encrypted: bool,
}

impl Page {
    /// The personal link `secret` opens.
    pub(super) fn link(&self, secret: &str) -> String {
        self.address.replace(TOKEN, secret)
    }

    /// The service that answers it.
    pub(super) fn service(&self) -> &dyn Declining {
        self.declining.as_ref()
    }
}

/// Where a page's path holds an invitation's secret.
const TOKEN: &str = "{token}";

/// Where an invitation is answered, read before anything is made or reset.
///
/// Under the household's own name where that name answers over HTTPS with a certificate every
/// phone trusts, and otherwise at the address this machine hands the household for the
/// service's port.
///
/// # Errors
///
/// Where nothing serves such a page, where what does cannot be asked, speaks a contract from
/// before it, or `keeps` an account and speaks one from before it is told of those, where it has
/// no address the household could arrive at, and where that address only sends a browser on to
/// another.
pub(super) async fn page(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    keeps: bool,
) -> Result<Page, Box<Problem>> {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let unserved = || Box::new(unanswerable());
    let (filler, _) = fillers.filling(decline::CAPABILITY).ok_or_else(unserved)?;
    if from_before_links(filler) {
        return Err(Box::new(before_links(filler)));
    }
    if keeps && from_before_whose(filler) {
        return Err(Box::new(before_keeping(filler)));
    }
    let silent = || Box::new(unanswered(filler));
    let declining = asked(ctx, &fillers).await.ok_or_else(silent)?;
    let path = declining.page().await.map_err(|_| silent())?;
    if !path.starts_with('/') || !path.contains(TOKEN) {
        return Err(unserved());
    }
    let keeps = !from_before_whose(filler);
    if let Some(named) = under_the_households_name(ctx, &filler.id).await {
        return Ok(Page {
            declining,
            keeps,
            address: format!("{named}{path}"),
            encrypted: true,
        });
    }
    let port = filler.published.ok_or_else(unserved)?;
    let reachable = super::sendable(ctx, port).await?;
    let base = reachable.url.trim_end_matches('/');
    if asked_for_health(ctx, base).await.is_some_and(sends_on) {
        return Err(Box::new(sent_on(base)));
    }
    Ok(Page {
        declining,
        keeps,
        address: format!("{base}{path}"),
        encrypted: false,
    })
}

/// The address of `service` under the household's own domain, where it answers there over HTTPS
/// with a certificate every phone trusts.
///
/// The transport asked judges a certificate by the public roots built into lemonfiber and the
/// name asked for, never by what this machine was told to trust: a root the operator added here
/// is on none of the household's phones, which would show a warning instead of the page.
async fn under_the_households_name(ctx: &Ctx, service: &str) -> Option<String> {
    let register = crate::app::plugins::read(ctx).ok()?;
    let label = register
        .installed()
        .iter()
        .flat_map(|plugin| &plugin.services)
        .find(|placed| placed.service == service)?
        .reached
        .as_ref()?
        .hostname()?;
    let domain = crate::settings::household_domain(ctx);
    let named = crate::door::proxied(label, Some(&domain))?.url;
    let status = asked_for_health(ctx, &named).await?;
    (200..300).contains(&status).then_some(named)
}

/// What the service at `base` answers its health check with, where it answers at all.
async fn asked_for_health(ctx: &Ctx, base: &str) -> Option<u16> {
    let request = Request {
        method: Method::Get,
        url: format!("{base}/health"),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: Some(ANSWERS_WITHIN),
    };
    let answered = ctx.seams.http.send(&request).await.ok()?;
    Some(answered.status)
}

/// Whether `status` sends a browser on to another address.
fn sends_on(status: u16) -> bool {
    (300..400).contains(&status)
}

/// Said where the page's unencrypted address only sends a browser on to one no phone trusts.
fn sent_on(address: &str) -> Problem {
    Problem::new(
        codes::invite::SENT_ON,
        format!(
            "the page somebody chooses their password on would open for nobody: {address} only \
             sends a browser on to another address, whose certificate phones do not trust"
        ),
        "Nothing was made or reset. A phone that trusts no certificate there shows a warning \
         that covers the page",
        Remedy::new(
            "Give the proxy a certificate from a public authority for the household's domain, or \
             let it serve this address without sending browsers on. Then run this again",
        ),
    )
}

/// Said where `filler`, which serves the page an invitation is answered on, does not answer.
fn unanswered(filler: &crate::wiring::Filler) -> Problem {
    Problem::new(
        codes::invite::UNANSWERED,
        format!(
            "{}, which serves the page somebody chooses their password on, does not answer",
            filler.name
        ),
        "Nothing was made or reset. Whoever is invited opens that page to choose their password \
         or decline, and without it they could not get in",
        Remedy::new("Start it, then run this again")
            .with_detail(format!("lemonfiber up --service {}", filler.id)),
    )
}

/// Said where nothing serves the page an invitation is answered on.
fn unanswerable() -> Problem {
    Problem::new(
        codes::invite::UNANSWERABLE,
        "nothing in this stack serves the page somebody chooses their password on",
        "Nothing was made or reset. Whoever is invited opens a page of the stack's own to choose their password or decline, \
         and without it they could not get in",
        Remedy::new("Install the decline service, then run this again")
            .with_detail("lemonfiber plugin install decline"),
    )
}

/// Said where the plugin that brought `filler` cannot be told that an account is to be kept.
fn before_keeping(filler: &crate::wiring::Filler) -> Problem {
    let name = &filler.name;
    Problem::new(
        codes::invite::BEFORE_KEEPING,
        format!(
            "{name}'s plugin cannot be told which accounts to keep, so nothing was made or reset \
             with it"
        ),
        "An account that was there before its invitation is switched off where nobody takes that \
         up, and never removed. This version of the plugin would remove it",
        updated(filler),
    )
}

/// The update of the plugin that brought `filler`, and then this again.
fn updated(filler: &crate::wiring::Filler) -> Remedy {
    let plugin = filler.brought_by().unwrap_or(&filler.id);
    Remedy::new(format!(
        "Update {}'s plugin, then run this again",
        filler.name
    ))
    .with_detail(format!("lemonfiber plugin update {plugin}"))
}

/// Said where the plugin that brought `filler` is from before personal links.
pub(super) fn before_links(filler: &crate::wiring::Filler) -> Problem {
    let name = &filler.name;
    Problem::new(
        codes::invite::BEFORE_LINKS,
        format!(
            "{name}'s plugin is from before personal links, so nothing was made or reset with it"
        ),
        "An invited account starts with a password nobody is told, and this version of the \
         plugin cannot give or carry one",
        updated(filler),
    )
}

/// Said where the service that answers invitations could not be told that `name` is offered
/// their account again, before anything was done.
pub(super) fn not_reached(name: &str) -> Problem {
    Problem::new(
        codes::invite::NOT_HANDED_OVER,
        format!("the service that answers invitations did not take what it was handed for {name}"),
        "Nothing was changed, so they got no new way in: the password they had still works",
        Remedy::new("Start the decline service again, then run this again")
            .with_detail(format!("lemonfiber up --service {SERVICE}")),
    )
}

/// Said where the service that answers invitations did not take the one for `name`.
pub(super) fn not_handed_over(name: &str) -> Problem {
    Problem::new(
        codes::invite::NOT_HANDED_OVER,
        format!(
            "the service that answers invitations did not take {name}'s, so its link would open \
             nothing"
        ),
        "Nobody can sign in to the account until it is offered again: it holds a password nobody \
         was told",
        Remedy::new("See whether the decline service is running, then run this again")
            .with_detail("lemonfiber status"),
    )
}

/// How many times the invitations are handed over while the record keeps changing.
const HANDED_OVER_AT_MOST: usize = 3;

/// Hand the service behind `page` every invitation on record, `member`'s included, or nothing
/// where the household or the record cannot be read: the service acts on what it is handed
/// alone, so a table made without either would have it forget every other invitation.
///
/// Handed over again where the record changed meanwhile, so of two offers made at once the
/// table handed over last names both.
pub(super) async fn handed_over(
    ctx: &Ctx,
    server: &dyn Household,
    page: &Page,
    member: &Member,
) -> Option<()> {
    let ending = Ending {
        service: page.service(),
        keeps: page.keeps,
    };
    handed(ctx, server, ending, Some(member)).await
}

/// Hand `ending` every invitation on record where one among them is an [open](crate::invitation::Stage::Open) one it
/// can be told to keep, so it ends that one without lemonfiber running. Whether that succeeded,
/// or nothing where there is none.
pub(crate) async fn carried_over(ctx: &Ctx, fillers: &Fillers, ending: Ending<'_>) -> Option<bool> {
    let offers = on_record(ctx).ok()?;
    let open = |offer: &Offer| offer.is_open() && offer.claim.is_some();
    if !ending.keeps || !offers.values().any(open) {
        return None;
    }
    let handed = async {
        let media = crate::app::targets::MediaServer::of(fillers)?;
        let server = media.identifying(ctx).await?;
        handed(ctx, server.as_ref(), ending, None).await
    };
    Some(handed.await.is_some())
}

/// Hand `ending` every invitation on record, `member`'s among them though the household may not
/// name their account yet.
async fn handed(
    ctx: &Ctx,
    server: &dyn Household,
    ending: Ending<'_>,
    member: Option<&Member>,
) -> Option<()> {
    for _ in 0..HANDED_OVER_AT_MOST {
        let offers = on_record(ctx).ok()?;
        let mut household = server.household().await.ok()?;
        let unnamed = member.filter(|one| !household.iter().any(|held| held.id == one.id));
        household.extend(unnamed.cloned());
        ending
            .service
            .apply_invitations(&invitations(&offers, &household, ending.keeps))
            .await
            .ok()?;
        if on_record(ctx).ok()? == offers {
            break;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests;
