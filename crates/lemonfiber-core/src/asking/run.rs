//! Choosing what the household may ask for.
//!
//! The half of the errand that writes. What the household *has* asked for, and what each
//! member has left, are read next door in [`crate::household::run`] and answered there — and
//! this answers with that same reading, because what an operator wants to see after
//! changing a limit is the limit, on the people it applies to. A report of its own would
//! be a second description of the household able to disagree with the first.
//!
//! **Nothing named is nothing changed.** A run that gave a limit and no policy said
//! nothing about the policy, and the one in force stays. That is why the current setting
//! is read before anything is written: the two halves are one setting on the service, and
//! writing one from a value nobody chose would answer a request nobody made.
//!
//! **A per-person choice never touches the household's.** Setting somebody's own limit
//! writes against their account and leaves the default where it is, so a household that
//! trusts everybody and holds one person to five a week is one arrangement rather than
//! two settings fighting.

mod deciding;
pub(crate) mod passing_on;

pub(crate) use deciding::deciding;

use lemonfiber_contract::capabilities::request::intake;

use crate::asking::Policy;
use crate::error::{Diagnose, Problem};
use crate::model::HouseholdReport;
use crate::ports::service::{Asking, Failure, Headroom, Member, Quota, Requesting};

use crate::app::command::Chosen;
use crate::app::targets::{identity, HouseholdAccess};
use crate::app::Ctx;

/// Choose the policy, the limit, or both — for the household or for one person.
///
/// Answers with the household as it now stands, so what was chosen is read back off the
/// service rather than reported from what was sent.
pub(crate) async fn allowing(ctx: &Ctx, chosen: &Chosen) -> Result<HouseholdReport, Box<Problem>> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;
    let access = reached(ctx, &manifest).await?;

    // Each half reads what *it* is about to change before it changes it. A per-person
    // choice read against the household's own setting would inherit the household's
    // limit onto somebody who had one of their own, which is the opposite of leaving
    // alone what nobody named.
    let said = match chosen.member.as_deref() {
        Some(name) => vec![one_person(ctx, &access, &manifest, name, chosen).await?],
        None => everybody(ctx, &access, &manifest, chosen).await?,
    };

    let mut report = crate::household::run::household(ctx, None).await?;
    report.noted.splice(0..0, said);
    Ok(report)
}

/// What is said where the service could not be asked what it holds.
const NOTHING_SET: &str = "what the household may ask for was not changed";

/// Why a member could not be found: no media server to ask who is in the household.
const NO_MEDIA_SERVER: &str =
    "there is no media server to ask who is in the household, or it cannot be asked yet";

/// The request service, signed in, or the refusal that nothing was changed, carrying
/// why it could not be signed into.
///
/// Its own step because both halves of this module begin with it, and because the
/// reading next door treats the same failure as a gap in a report rather than as a
/// refusal — a household that cannot be read is still worth listing, and a limit that
/// could not be written is not worth pretending was.
async fn reached(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Result<HouseholdAccess, Box<Problem>> {
    use crate::household::run::{signed_in, Unreached, NO_REQUEST_SERVICE};
    signed_in(ctx, manifest)
        .await
        .map_err(|unreached| match unreached {
            Unreached::Absent => {
                Box::new(crate::asking::unreachable(NOTHING_SET).with_detail(NO_REQUEST_SERVICE))
            }
            Unreached::Refused(why) => crate::asking::unanswered(NOTHING_SET, &why),
        })
}

/// What the household is to be left holding, from what was chosen and what it holds.
///
/// Trusting everybody lifts the limit rather than leaving one counting in the
/// background: a household told nothing is limited and a service still counting is two
/// answers to one question, and the one the operator reads is the wrong one.
fn settled(chosen: &Chosen, held: &Asking) -> Result<Asking, Box<Problem>> {
    let policy = chosen.policy.unwrap_or_else(|| Policy::of(held));
    let quota = if matches!(policy, Policy::Trusted) {
        None
    } else {
        chosen.quota.or(held.quota)
    };
    if policy.needs_a_limit() && quota.is_none() {
        return Err(Box::new(crate::asking::no_limit_named()));
    }
    Ok(Asking {
        approves_own: policy.arrives_unseen(),
        quota,
    })
}

/// What the household may ask for, or the refusal that nothing was changed.
async fn of_the_household(access: &HouseholdAccess) -> Result<Asking, Box<Problem>> {
    access
        .requests
        .asking()
        .await
        .map_err(|why| crate::asking::unanswered(NOTHING_SET, &why))
}

/// Write the choice against the household, so it holds for everybody nobody chose
/// otherwise for; and name each member it leaves as they were.
///
/// **A member under the household's setting follows it; one with their own keeps it.**
/// Whoever's arrangement is the household's setting as it was is under the household and
/// the choice reaches them. Whoever's differs keeps their own, and each is named with the
/// command that changes theirs, rather than the operator reading that everybody is under
/// it.
async fn everybody(
    ctx: &Ctx,
    access: &HouseholdAccess,
    manifest: &lemonfiber_manifest::Manifest,
    chosen: &Chosen,
) -> Result<Vec<String>, Box<Problem>> {
    let held = of_the_household(access).await?;
    let wanted = settled(chosen, &held)?;
    let said = format!("the household {}", now_reads(&wanted));
    let kept = kept_as_they_were(ctx, access, manifest, &held, &wanted).await;
    if ctx.dry_run {
        let mut rehearsed = vec![format!("{said} — rehearsed, and nothing was written")];
        rehearsed.extend(kept);
        return Ok(rehearsed);
    }
    access
        .requests
        .set_asking(&wanted)
        .await
        .map_err(|why| crate::asking::unanswered(NOTHING_SET, &why))?;
    let mut written = vec![said];
    written.extend(kept);
    Ok(written)
}

/// Each member who is not an administrator and whose own account holds an arrangement
/// other than both the household's setting `before` and `wanted`, as the line naming
/// them and the command that changes theirs.
///
/// Nobody where the household cannot be read: the choice is still written, and a
/// member who could not be asked about is not one shown to be left out.
async fn kept_as_they_were(
    ctx: &Ctx,
    access: &HouseholdAccess,
    manifest: &lemonfiber_manifest::Manifest,
    before: &Asking,
    wanted: &Asking,
) -> Vec<String> {
    let Some(server) = identity(ctx, manifest).await else {
        return Vec::new();
    };
    let Ok(accounts) = server.household().await else {
        return Vec::new();
    };
    let mut kept = Vec::new();
    for account in accounts
        .iter()
        .filter(|account| !account.access.administrator)
    {
        let Ok(Some(held)) = access.requests.requesting(&account.id).await else {
            continue;
        };
        let Ok(headroom) = access.requests.left(&held.id).await else {
            continue;
        };
        if keeps_their_own(held.approves_own, &headroom, before, wanted) {
            kept.push(kept_line(&account.name));
        }
    }
    kept
}

/// Whether a member approving their own as `approves_own` and held to `headroom` keeps an
/// arrangement of their own when the household's setting goes from `before` to `wanted`:
/// under neither the setting they would be following nor the one chosen.
fn keeps_their_own(
    approves_own: bool,
    headroom: &Headroom,
    before: &Asking,
    wanted: &Asking,
) -> bool {
    !under(approves_own, headroom, before) && !under(approves_own, headroom, wanted)
}

/// Whether a member approving their own as `approves_own` and held to `headroom` is under
/// `setting`: approving as it does, and held to its quota for films and for series alike.
fn under(approves_own: bool, headroom: &Headroom, setting: &Asking) -> bool {
    approves_own == setting.approves_own
        && held(&headroom.films) == setting.quota
        && held(&headroom.television) == setting.quota
}

/// The line naming `name` as keeping their own arrangement, with the command that
/// changes theirs.
fn kept_line(name: &str) -> String {
    format!(
        "{name} keeps an arrangement of their own, which this does not change. To change \
         theirs: {}",
        crate::shell::here(&[crate::PRODUCT, "household", "allow", "--member", name])
    )
}

/// Write the choice against one person, leaving the household's own where it is.
///
/// **What is read first is theirs, not the household's.** Somebody already held to
/// three a week who is moved to waiting for approval keeps three a week; read against
/// the household's setting they would silently inherit whatever the house allows.
///
/// A member the request service holds no account for is taken up first, since somebody just
/// invited has none where the invitation could not link them. A rehearsal takes nobody up
/// and says what the choice comes to under the household's setting, which an account made
/// for them starts under.
async fn one_person(
    ctx: &Ctx,
    access: &HouseholdAccess,
    manifest: &lemonfiber_manifest::Manifest,
    name: &str,
    chosen: &Chosen,
) -> Result<String, Box<Problem>> {
    let account = found(ctx, manifest, name).await?;
    let held = access
        .requests
        .requesting(&account.id)
        .await
        .map_err(|why| crate::asking::unanswered(NOTHING_SET, &why))?;
    let held = match held {
        Some(held) => held,
        None if ctx.dry_run => {
            let household = of_the_household(access).await?;
            return Ok(rehearsed(&account.name, &settled(chosen, &household)?));
        }
        None => taken_up(access.requests.as_ref(), &account.id)
            .await
            .map_err(|why| crate::asking::unanswered(NOTHING_SET, &why))?
            .ok_or_else(|| Box::new(crate::asking::not_held_there(&account.name)))?,
    };
    let headroom = access
        .requests
        .left(&held.id)
        .await
        .map_err(|why| crate::asking::unanswered(NOTHING_SET, &why))?;
    let wanted = settled(chosen, &theirs(held.approves_own, headroom))?;
    if ctx.dry_run {
        return Ok(rehearsed(&account.name, &wanted));
    }
    // The limit first and the approval second. Between the two writes a member is held
    // to the new limit under the old policy, which is the harmless order: the other way
    // round would let requests through unseen against a limit not yet in force.
    access
        .requests
        .set_quota(&held.id, wanted.quota)
        .await
        .map_err(|why| crate::asking::unanswered(NOTHING_SET, &why))?;
    access
        .requests
        .approves_own(&held.id, wanted.approves_own)
        .await
        .map_err(|why| crate::asking::unanswered(NOTHING_SET, &why))?;
    Ok(format!("{} {}", account.name, now_reads(&wanted)))
}

/// What a rehearsal says `name` would be left holding.
fn rehearsed(name: &str, wanted: &Asking) -> String {
    format!(
        "{name} {} — rehearsed, and nothing was written",
        now_reads(wanted)
    )
}

/// The account `requests` holds for the media server's member `id`, once asked to take them
/// up: none where it holds none, as where it links nobody it could not find by their id.
///
/// # Errors
///
/// Returns [`Failure`] where it could not take them up, or could not be asked after.
pub(crate) async fn taken_up(
    requests: &dyn intake::Fills,
    id: &str,
) -> Result<Option<Requesting>, Failure> {
    match requests.link_members(&[id.to_owned()]).await {
        Ok(()) | Err(Failure::Unsupported { .. }) => requests.requesting(id).await,
        Err(why) => Err(why),
    }
}

/// What one member is under now, from what the service says about them.
///
/// The counts come back per kind and a household chooses one figure, so the one that
/// is set is the one read back — the same reading the whole-household setting gets,
/// and for the same reason: both halves are written together.
fn theirs(approves_own: bool, headroom: Headroom) -> Asking {
    Asking {
        approves_own,
        quota: held(&headroom.films).or_else(|| held(&headroom.television)),
    }
}

/// The quota one half of a member's counts holds them to, where it holds one.
fn held(left: &crate::ports::service::Left) -> Option<Quota> {
    left.limit
        .zip(left.days)
        .map(|(requests, days)| Quota { requests, days })
}

/// The member the name was meant for, matched the forgiving way a name is typed.
///
/// The media server is asked who is here, because that is where the household is: a
/// name matched against the request service's own list would miss everybody who has an
/// account and has never opened it.
async fn found(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    name: &str,
) -> Result<Member, Box<Problem>> {
    let Some(server) = identity(ctx, manifest).await else {
        return Err(Box::new(
            crate::asking::unreachable(NOTHING_SET).with_detail(NO_MEDIA_SERVER),
        ));
    };
    let accounts = server
        .household()
        .await
        .map_err(|why| crate::asking::unanswered(NOTHING_SET, &why))?;
    one_named(&accounts, name).cloned().ok_or_else(|| {
        let there: Vec<String> = accounts.iter().map(|held| held.name.clone()).collect();
        Box::new(crate::asking::nobody_called(name, &there))
    })
}

/// The one account `name` names: the account called exactly that, ignoring case, or else
/// the only account whose name holds it. A name several accounts hold names none of
/// them, so a choice made for one person is never applied to another whose name happens
/// to contain theirs.
fn one_named<'a>(accounts: &'a [Member], name: &str) -> Option<&'a Member> {
    let wanted = name.trim().to_lowercase();
    if let Some(exact) = accounts
        .iter()
        .find(|account| account.name.to_lowercase() == wanted)
    {
        return Some(exact);
    }
    let mut holding = accounts
        .iter()
        .filter(|account| account.name.to_lowercase().contains(&wanted));
    match (holding.next(), holding.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

/// What a choice comes to, as the line an operator reads it back in.
fn now_reads(wanted: &Asking) -> String {
    let policy = Policy::of(wanted);
    match wanted.quota {
        Some(quota) if policy.arrives_unseen() => format!(
            "may ask for {} without anybody seeing it first",
            crate::asking::limit(quota)
        ),
        Some(quota) => format!(
            "waits for you, and is counted against {}",
            crate::asking::limit(quota)
        ),
        None => format!("is set so that {}", policy.means()),
    }
}

#[cfg(test)]
mod tests;
