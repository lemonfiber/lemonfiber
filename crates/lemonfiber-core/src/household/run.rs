//! What the household asked for, and where each request stands.
//!
//! The trace answers "where is my show?" for whoever runs the stack. This answers the
//! same question for whoever asked for the show — in the words they would use, and
//! grouped by who they are, so an operator can see at a glance who is still waiting.
//!
//! The request service authenticates its household against the media server, and the one
//! account lemonfiber holds a credential for is the owner's. A member has no way to run
//! this themselves, so the owner's session — which sees every member's requests — asks on
//! their behalf. Nothing new is stored to make that work: the sign-in uses the media-server
//! password seeding already minted and recorded.

mod allowance;
pub(crate) mod as_owner;
mod claims;
mod defaults;
mod grouping;
mod handing_over;
mod holding;
mod kept;
mod locks;
mod naming;
mod notices;
mod standing;

pub(crate) use claims::entry as way_in;
pub(crate) use holding::once_linked;

use std::collections::BTreeMap;

use crate::app::restore::household as last_restore;
use crate::app::targets::{household_requests, identity};
use crate::app::{Ctx, Hostable, Whom};
pub(crate) use allowance::{allowance_of, made_by, OwnAllowance};
use grouping::{grouped, names};
use naming::{library_titles, named_access, named_by_the_server, unheld_titles, Naming};

use crate::asking::Policy;
use crate::error::codes::play::{NOTHING_TO_PLAY_FROM, SERVER_SILENT};
use crate::error::codes::quota::UNREACHABLE;
use crate::error::codes::wish::NOT_SET_UP;
use crate::error::household::Obstacle;
use crate::error::{Diagnose, Problem};
use crate::model::{HouseholdMember, HouseholdReport, Restriction};
use crate::ports::service::{HouseholdRequest, Member};

/// Read the household's requests, grouped by the member who made each one.
///
/// `member` narrows to one person, named the way the caller knows them: a person types a
/// name and gets the forgiving match a typed name deserves, and a session carries the id
/// the media server files its accounts under and gets an exact one.
///
/// **Both, because both callers name a person and only one of them types.** The web
/// surface narrows a member's own read by rewriting the command with their account id,
/// which is the only name a session has for them; an account id is not a substring of
/// anybody's name, so a narrowing that read names alone finds nobody. What that costs is
/// the whole of why it is worth saying here: a member filtered out of their own
/// household comes back as a house holding nobody, which is not an error anywhere, and
/// the app above draws it as *there is nothing to tell you*.
///
/// Narrowed to the household's defaults, it reads no account at all.
pub(crate) async fn household(
    ctx: &Ctx,
    member: Option<&Whom>,
) -> Result<HouseholdReport, Box<Problem>> {
    let signs_in_itself = signing_in(ctx, member).await;
    match member {
        None => everybody(ctx, None).await.map(|report| HouseholdReport {
            signs_in_itself,
            ..report
        }),
        Some(Whom::Named(member)) => everybody(ctx, Some(member)).await,
        Some(Whom::Themselves(member)) => {
            let mut report = everybody(ctx, Some(member)).await?;
            for member in &mut report.members {
                member.entry = crate::model::MemberEntry::default();
            }
            Ok(report)
        }
        Some(Whom::Defaults) => defaults::as_the_defaults(ctx).await,
    }
}

/// How each of `accounts` is got in to and which of them are locked, on `offers`.
///
/// What is said about that names other people's accounts, so it is `noted` only for whoever
/// reads the `whole` household.
async fn got_in_to(
    ctx: &Ctx,
    server: &dyn crate::ports::service::Household,
    judging: (
        Vec<crate::ports::service::Member>,
        Result<crate::invitation::Offers, Box<Problem>>,
    ),
    whole: bool,
    noted: &mut Vec<String>,
) -> claims::Gathered {
    let mut said = Vec::new();
    let mut gathered = claims::gathered(ctx, server, judging, &mut said).await;
    locks::gathered(ctx, &gathered.accounts, &mut gathered.entries, &mut said).await;
    if whole {
        noted.append(&mut said);
    }
    gathered
}

/// Where people make their account, where the media server chosen signs them in itself and
/// `member` narrows the reading to nobody.
async fn signing_in(ctx: &Ctx, member: Option<&Whom>) -> Option<crate::model::SignsInItself> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    if member.is_some() {
        return None;
    }
    crate::app::invite::itself::signs_in_itself(ctx, &manifest).await
}

/// The household as the media server holds it, narrowed to one member where one is
/// named.
async fn everybody(ctx: &Ctx, member: Option<&str>) -> Result<HouseholdReport, Box<Problem>> {
    // Every read of the household ends the grants that ran out and closes the live
    // streams whose passes lapsed, so a phone left in a drawer stops playing without
    // anything having to run on a schedule.
    crate::screening::lapsed(ctx).await;
    crate::screening::untuned(ctx).await;
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .map_err(|err| Box::new(err.problem()))?;

    let silent = |obstacle: Obstacle| {
        let restored = member.is_none().then(|| last_restore::reading(ctx, None));
        HouseholdReport {
            restored: restored.flatten(),
            ..unavailable(obstacle)
        }
    };

    // The household is the set of accounts the media server holds. Reading it out of
    // the *requests* instead makes a list of requesters wearing the name of a list of
    // members: somebody with an account who has never asked for anything does not
    // appear at all, and neither does an invitation nobody has taken up.
    let Some(server) = identity(ctx, &manifest).await else {
        return Ok(silent(Obstacle::new(
            NOTHING_TO_PLAY_FROM,
            "there is no media server to ask who is in the household, or it cannot be \
             asked over its contracts — so who is here cannot be read",
        )));
    };

    let offers = crate::invitation::on_record(ctx);
    let Ok(accounts) = server.household().await else {
        return Ok(silent(Obstacle::new(
            SERVER_SILENT,
            "the media server would not say who holds an account, so who is in the \
             household could not be read — reported as unavailable, not as nobody",
        )));
    };

    let mut findings = Vec::new();
    let mut noted = Vec::new();
    let (libraries, certificates) = named_by_the_server(server.as_ref(), &mut findings).await;

    let whole = member.is_none();
    let claims::Gathered {
        mut accounts,
        mut invitations,
        entries,
    } = got_in_to(ctx, server.as_ref(), (accounts, offers), whole, &mut noted).await;

    // A request service that will not answer costs the requests, not the household.
    // Who is here is the media server's fact, and reporting nobody because a second
    // service is down would be this same defect one service along.
    //
    // Reached once for both questions it is asked — what the household requested, and
    // what each member may request — because a second reach would be a second chance
    // to disagree about whether it answered at all.
    //
    // Kept rather than consumed, because the same session is what hangs the house's
    // notices further down — and hanging them is the only half of this reading the
    // household itself ever sees.
    let reached = requests_reached(ctx, &manifest, &mut findings).await;
    let kept = as_owner::kept(ctx);
    let (requests, asked) = asked_of(reached.as_ref(), &accounts, &kept, &mut findings).await;
    if asked.household.is_none() {
        findings.push(Obstacle::new(UNREACHABLE, UNREAD_POLICY));
    }

    // One library read per service names every request that has been handed over, rather
    // than a lookup per request: the same read either way, made once.
    let (titles, named) = library_titles(ctx, &manifest).await;
    let unheld = unheld_titles(reached.as_ref(), server.as_ref(), &requests, &titles).await;
    if !named {
        findings.push(Obstacle::new(
            SERVER_SILENT,
            "a library could not be read, so some requests are named by what they are \
             rather than by their title",
        ));
    }

    // The disk is asked once for the whole household, and asked at all because a member
    // deciding what to ask for is owed the same refusal an approval would meet — in the
    // disk's own words, so nobody reads a full disk as their own limit and waits for a
    // period to roll over instead of freeing some room.
    let no_room = crate::space::run::admits(ctx).await.is_err();
    let quality = crate::quality::run::recorded_selection(ctx);

    if let Some(access) = &reached {
        findings.extend(shown_to_the_household(ctx, access, &asked, no_room).await);
    }

    // Listed in their place rather than dropped, so an invitation taken back at its lapse
    // still reads as run out instead of as somebody who was never invited. Added only
    // here, after the request service was asked about everybody else: a removed account
    // has nothing there to read.
    accounts.append(&mut invitations.removed);
    let restored = match member {
        None => last_restore::told(ctx, server.as_ref(), &accounts).await,
        Some(_) => None,
    };
    let members_by_id: BTreeMap<String, String> = accounts
        .iter()
        .map(|account| (account.id.clone(), account.name.clone()))
        .collect();
    let reasons = crate::app::refusals::load(ctx);
    let mut report = assemble(
        accounts,
        requests,
        &Naming {
            libraries: &libraries,
            titles: &titles,
            unheld: &unheld,
            certificates: &certificates,
            asked: &asked,
            quality: &quality,
            now: ctx.stamp(),
            reasons: &reasons,
            expiring: crate::app::arrangement::load(ctx).after(),
            no_room,
            hosted: crate::app::hosting::keeping(ctx, Hostable::Expiring).await,
            invitations: &invitations,
            entries: &entries,
        },
        member,
    );
    kept::listed(ctx, &mut report, &members_by_id, &reasons).await;
    report.findings.append(&mut findings);
    report.noted.append(&mut noted);
    report.restored = restored;
    Ok(report)
}

/// The request service, once what was asked while it was silent is settled with it; nothing
/// where it could not be reached, which is told in `findings`.
async fn requests_reached(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    findings: &mut Vec<Obstacle>,
) -> Option<crate::app::targets::HouseholdAccess> {
    let access = reaching(ctx, manifest)
        .await
        .map_err(|reason| findings.push(reason))
        .ok()?;
    crate::wishing::settled_beside(ctx, access.requests.as_ref()).await;
    Some(access)
}

/// What the household asked for, and what each member may ask for, from the request
/// service where it was reached.
async fn asked_of(
    reached: Option<&crate::app::targets::HouseholdAccess>,
    accounts: &[Member],
    kept: &as_owner::Kept,
    findings: &mut Vec<Obstacle>,
) -> (Vec<HouseholdRequest>, allowance::Asked) {
    let Some(access) = reached else {
        return (
            Vec::new(),
            allowance::Asked {
                household: None,
                members: BTreeMap::new(),
            },
        );
    };
    let requests = if let Ok(requests) = access.requests.requests().await {
        kept.attributed(requests)
    } else {
        findings.push(Obstacle::new(
            UNREACHABLE,
            "the request service's own record could not be read, so what the household \
             has asked for is not shown",
        ));
        Vec::new()
    };
    (
        requests,
        allowance::gathered(access.requests.as_ref(), accounts).await,
    )
}

/// The half of this reading the household itself sees, and the block that goes with it.
///
/// Everything else here is written for the operator. This is the only part anybody in the
/// house ever meets, and it reaches them on the request service's own page because they
/// have no account here on purpose — whether the house has room for new things and whether
/// anything is counted over a period at all, which is the one moment both are in hand at
/// once.
///
/// **The notices and the block are one pass deliberately.** The sentence saying why nothing
/// can be fetched and the permission that stops anything being asked for go up and come
/// down together; in two passes they would be two chances for one to outlive the other,
/// which is a house told the disk is full and still able to ask, or one refused with
/// nothing on the page to say why.
async fn shown_to_the_household(
    ctx: &Ctx,
    access: &crate::app::targets::HouseholdAccess,
    asked: &allowance::Asked,
    no_room: bool,
) -> Vec<Obstacle> {
    let mut findings = Vec::new();
    if let Some(finding) = notices::put_where_they_ask(
        access.requests.as_ref(),
        no_room,
        asked.under_a_limit(),
        ctx.dry_run,
    )
    .await
    {
        findings.push(finding);
    }
    findings.extend(
        holding::as_the_disk_stands(
            ctx,
            access.requests.as_ref(),
            &asked.known(),
            no_room,
            ctx.dry_run,
        )
        .await,
    );
    findings
}

/// Said where there is no request service to ask, or it cannot be asked over its
/// contract yet.
pub(crate) const NO_REQUEST_SERVICE: &str = "there is no request service to ask, or it \
    cannot be asked yet";

/// Why the request service could not be signed into.
pub(crate) enum Unreached {
    /// There is none to ask, or it cannot be asked over its contract yet.
    Absent,
    /// It was asked, and answered this rather than taking lemonfiber's key.
    Refused(crate::ports::service::Failure),
}

impl Unreached {
    /// The reason a reading of the household carries beside what it could not show.
    fn obstacle(self) -> Obstacle {
        match self {
            Self::Absent => Obstacle::new(
                NOT_SET_UP,
                format!("{NO_REQUEST_SERVICE}, so what the household has asked for is not shown"),
            ),
            Self::Refused(_) => Obstacle::new(
                UNREACHABLE,
                "the request service would not accept lemonfiber's key, so what it has been \
                 asked for is not shown",
            ),
        }
    }
}

/// The request service, signed in — or why it could not be, with what it answered.
pub(crate) async fn signed_in(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Result<crate::app::targets::HouseholdAccess, Unreached> {
    let access = household_requests(ctx, manifest)
        .await
        .ok_or(Unreached::Absent)?;
    access
        .requests
        .answers()
        .await
        .map_err(Unreached::Refused)?;
    Ok(access)
}

/// The request service, signed in — or in plain words why it could not be asked.
///
/// A reason rather than an error: none of these stops the household being listed, and
/// each is something the operator can act on.
pub(crate) async fn reaching(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
) -> Result<crate::app::targets::HouseholdAccess, Obstacle> {
    signed_in(ctx, manifest).await.map_err(Unreached::obstacle)
}

/// The household, member by member, with what each asked for joined onto them.
///
/// Members come out in name order, and each member's requests in the order the service
/// gave them — newest first, so the ones still worth asking about lead.
fn assemble(
    accounts: Vec<Member>,
    requests: Vec<HouseholdRequest>,
    naming: &Naming<'_>,
    member: Option<&str>,
) -> HouseholdReport {
    let wanted = member.map(str::to_lowercase);
    let by_id = wanted.as_ref().is_some_and(|named| {
        accounts
            .iter()
            .any(|account| account.id.to_lowercase() == *named)
    });

    let mut by_whom = grouped(requests, &accounts, naming);

    let mut members: Vec<HouseholdMember> = Vec::new();
    for account in accounts {
        // Taken before the narrowing below, so asking about one person does not leave
        // everybody else's requests looking like requests belonging to nobody.
        let theirs = by_whom
            .remove(&account.id.to_lowercase())
            .unwrap_or_default();
        if wanted
            .as_ref()
            .is_some_and(|named| !names(&account, named, by_id))
        {
            continue;
        }
        // An administrator is left out of the agreement: the request service treats
        // one as holding every permission, so an owner approving their own requests is
        // what an owner is rather than a household disagreeing with itself.
        let held = naming.asked.members.get(&account.id);
        let approves_own = if account.access.administrator {
            None
        } else {
            held.map(|held| held.approves_own)
        };
        let mut member = HouseholdMember {
            access: named_access(&account.access, naming, approves_own),
            asking: held.map(|held| allowance::reported(held, &theirs.made, naming.now)),
            standing: standing::standing(&account, naming.invitations),
            last_seen: account.last_seen,
            claimed: account.claimed,
            name: account.name,
            requests: theirs.requests,
            to_hand_over: Vec::new(),
            entry: naming.entries.get(&account.id).cloned().unwrap_or_default(),
        };
        // Composed from the finished member rather than from the parts, so the message
        // and the line above it cannot report different figures for one person.
        member.to_hand_over = handing_over::to_hand_over(&member, naming.expiring, naming.no_room);
        members.push(member);
    }
    members.sort_by(|one, two| one.name.cmp(&two.name));

    // Whatever is left was asked for by somebody the media server holds no account
    // under. Said rather than dropped: a request outliving the account that made it is
    // exactly the kind of thing an operator is looking at this list to find. Said only
    // to whoever reads the whole household, because it names other people.
    let mut unclaimed: Vec<String> = by_whom.into_values().map(|left| left.shown_as).collect();
    unclaimed.sort();
    unclaimed.dedup();
    let mut noted = Vec::new();
    if member.is_none() && !unclaimed.is_empty() {
        noted.push(format!(
            "the media server holds no account under {}, so what they asked for is not \
             listed under anybody",
            unclaimed.join(", ")
        ));
    }

    // The disagreement this reading exists to find, named rather than left to be
    // spotted in a column: somebody who cannot watch something and can still ask for it
    // has been given half a limit, and half a limit looks like a whole one.
    for held in &members {
        if held.access.restriction.disagrees() {
            noted.push(format!(
                "{} is held to what they may watch and not to what they may ask for, so \
                 what they cannot watch they can still fetch",
                held.name
            ));
        }
    }

    // Said the moment anybody carries a limit, and not before: there is no claim to be
    // modest about on a household nobody has narrowed, and the reader who most needs
    // the sentence is the parent who has just set one.
    let filtering = members
        .iter()
        .any(|held| held.access.restriction != Restriction::Unrestricted)
        .then(|| crate::age_limit::A_FILTER_NOT_A_LOCK.to_owned());

    noted.extend(allowance::worth_saying(
        &members,
        naming.expiring,
        naming.hosted,
    ));

    HouseholdReport {
        rehearsed: false,
        signs_in_itself: None,
        policy: naming.asked.household.as_ref().map(Policy::of),
        allows: naming
            .asked
            .household
            .as_ref()
            .and_then(|held| held.quota)
            .map(crate::asking::limit),
        members,
        findings: Vec::new(),
        noted,
        available: true,
        filtering,
        restored: None,
    }
}

/// The household view where the requests could not be read at all — said plainly, so an
/// empty list is never mistaken for a household that has asked for nothing.
fn unavailable(reason: Obstacle) -> HouseholdReport {
    HouseholdReport {
        rehearsed: false,
        signs_in_itself: None,
        members: Vec::new(),
        findings: vec![reason],
        noted: Vec::new(),
        available: false,
        // Nothing was read, so there is no policy to report and no limit to state. A
        // household shown as trusting everybody because nobody could be asked is the
        // same defect as one shown as having asked for nothing.
        policy: None,
        allows: None,
        // Nothing to be modest about: nobody was read, so nobody is limited as far as
        // this answer knows, and a caution beside an empty list is a claim about a
        // household nobody saw.
        filtering: None,
        restored: None,
    }
}

/// Said where what the household may ask for could not be read.
pub(super) const UNREAD_POLICY: &str = "what the household may ask for could not be read, so no \
                                        policy and no limit are shown — reported as unread \
                                        rather than as unlimited";

#[cfg(test)]
mod tests;
