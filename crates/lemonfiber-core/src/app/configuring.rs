//! Reading and changing one setting.
//!
//! Its own module rather than part of the lifecycle engine, because this is the
//! one command that *writes* what every other command then reads, and the writing
//! carries a duty the reading does not: a change with a consequence has to say so
//! at the moment it is made, which is the only moment the operator is deciding.
//!
//! So a change is weighed before it is written, never after. What the setting holds
//! now and what it would hold are put side by side; a change setup catalogued as
//! consequential is staged until somebody says yes to it; and a replacement for one
//! half of a credential is proven against the live service while the credential it
//! replaces is still the one on disk. A proposal that does not clear all of that
//! leaves the file exactly as it was and says which of them it failed.

mod allowed;
mod carrying;
mod data_root;
mod declared;
pub(crate) mod providing;
mod proving;

use crate::config::{env::EnvFile, port_forward_from_env, store};
use crate::error::{Diagnose, Problem};
use crate::model::{ConfigReport, DecisionReport, SettingReport};
use crate::origin;
use crate::reconfigure::{Consent, Findings, Review, Stance, Yes};
use crate::validate::{correcting, reaching, Credential, Validation};

use proving::Proving;

use super::{Ctx, Setting, Waiting};

/// Read or change settings.
///
/// A rehearsal reads and reports what it would have written without writing it,
/// so `--dry-run` means the same thing here as everywhere else.
///
/// The failure is boxed because a problem is a rare, cold thing that is cheaper to
/// move behind a pointer than to carry in every returned value.
///
/// # Errors
///
/// Returns the [`Problem`] for a machine with nowhere to keep settings, or for a
/// settings file that could not be read or written.
pub(crate) async fn set(ctx: &Ctx, change: Setting) -> Result<ConfigReport, Box<Problem>> {
    // Trimmed on the way in, for the same reason setup trims what is pasted into it:
    // a key copied from a dashboard carries a trailing newline, it authenticates
    // nowhere, and the file format has no way to mean the whitespace deliberately. The
    // parser already trims the name; the value was the half still taken literally.
    crate::settings::fences::config_takes(&change.key, true)?;
    let change = Setting {
        value: change.value.trim().to_owned(),
        ..change
    };
    if awaited(ctx, &change).await? {
        let since = ctx.as_it_stands(false).await?;
        return settings(&since, Some(&change.key), Some(&change)).await;
    }
    settings(ctx, Some(&change.key), Some(&change)).await
}

/// Whether what is still coming down over a protocol `change` takes away was waited for, so
/// everything read before it is read again.
///
/// The offer to wait, taken up. A change that is only reviewed waits for nothing, one
/// answered with an offer waits only where that offer is the one that stands, and one that
/// takes nothing away has nothing to wait for.
///
/// # Errors
///
/// Where the settings cannot be read, and where a client never says what it is downloading.
async fn awaited(ctx: &Ctx, change: &Setting) -> Result<bool, Box<Problem>> {
    let (key, value) = (change.key.as_str(), change.value.as_str());
    if change.waiting == Waiting::Never || change.yes == Yes::Unsaid || ctx.dry_run {
        return Ok(false);
    }
    let dropped = super::reconfiguring::dropped_protocols(ctx, key, value);
    if dropped.is_empty() {
        return Ok(false);
    }
    if matches!(change.yes, Yes::Offer(_)) {
        let (_, held) = in_force(ctx, Some(key))?;
        let (review, _) = weighed(ctx, &held, (key, value), &change.yes).await?;
        if !review.writes() {
            return Ok(false);
        }
    }
    let clients = super::engine::Clients::Moving(&dropped);
    super::engine::drained(ctx, clients, &super::engine::GO_AHEAD).await?;
    Ok(true)
}

/// The settings file and what it holds with the stores laid over it, a credential named by
/// `key` as the secret store holds it.
///
/// # Errors
///
/// Returns the [`Problem`] for a machine with nowhere to keep settings, or for a settings
/// file that could not be read.
fn in_force<'c>(
    ctx: &'c Ctx,
    key: Option<&str>,
) -> Result<(&'c std::path::Path, EnvFile), Box<Problem>> {
    let Some(path) = ctx.settings.env_file.as_deref() else {
        return Err(Box::new(store::Failure::Nowhere.problem()));
    };
    let file = store::read(path).map_err(|err| Box::new(err.problem()))?;
    let mut held = crate::settings::legacy::overlaid(ctx, file);
    let credential = key.and_then(|key| Some((key, crate::settings::legacy::held_as(key)?)));
    if let Some((key, name)) = credential {
        if let Some(value) = super::targets::stored_secret(ctx, &name) {
            held.set(key, &value);
        }
    }
    Ok((path, held))
}

/// Read one setting, or all of them.
///
/// A read decides nothing, so there is no proposal to weigh and nothing to write.
///
/// # Errors
///
/// Returns the [`Problem`] for a machine with nowhere to keep settings, or for a
/// settings file that could not be read.
pub(crate) async fn get(ctx: &Ctx, key: Option<&str>) -> Result<ConfigReport, Box<Problem>> {
    if let Some(key) = key {
        crate::settings::fences::config_takes(key, false)?;
    }
    settings(ctx, key, None).await
}

/// Both halves: the settings as they stand, and what a change to one comes to.
async fn settings(
    ctx: &Ctx,
    key: Option<&str>,
    change: Option<&Setting>,
) -> Result<ConfigReport, Box<Problem>> {
    // Read before anything is decided rather than after the write, because the diff an
    // operator is shown is the difference between this file and the one proposed, and a
    // file read afterwards is already the answer to the question.
    let (path, held) = in_force(ctx, change.map(|change| change.key.as_str()))?;

    let (file, changed, consequence, review, mut consumers) = match change {
        Some(change) => {
            let proposal =
                applying(ctx, path, held, (&change.key, &change.value), &change.yes).await?;
            (
                proposal.file,
                proposal.review.differs(),
                proposal.consequence,
                Some(proposal.review),
                proposal.consumers,
            )
        }
        None => (held, false, None, None, Vec::new()),
    };
    if let (Some(change), Some(_)) = (change, review.as_ref().filter(|review| review.writes())) {
        consumers.extend(handed_on(ctx, &change.key).await);
    }
    // Read once for the whole listing rather than per row: it is one file, and a
    // machine that cannot produce it answers *unknown* for every setting instead of
    // failing a read that is otherwise perfectly good.
    let recorded = super::reconfiguring::recorded(ctx);
    // What a plugin set is read off the journal, against the record of what is installed
    // — and a record that will not read is carried as that, so no setting is called
    // orphaned by a plugin the machine may still have. A journal that will not read is
    // left out rather than refusing the listing: what it adds is which plugin set a
    // setting, and without it each setting is given its ordinary answer.
    let journalled = super::targets::layout(ctx)
        .and_then(|paths| super::recover::journal_at(&paths.journal()).ok())
        .map(|journal| journal.changes().to_vec())
        .unwrap_or_default();
    let register = super::plugins::read(ctx).ok();
    let installed: Option<Vec<String>> = register.as_ref().map(|register| {
        register
            .installed()
            .iter()
            .map(|one| one.plugin.clone())
            .collect()
    });
    let stores = crate::settings::Stores::of(ctx);
    let keyed = |value: &str| stores.secrets.keyed(value);
    let settings = store::shown(&file)
        .into_iter()
        .filter(|setting| key.is_none_or(|wanted| setting.key == wanted))
        .map(|shown| {
            let holds = file.get(&shown.key).unwrap_or_default();
            let origin =
                origin::of_journalled(&shown.key, holds, &journalled, installed.as_deref(), &keyed)
                    .unwrap_or_else(|| {
                        origin::of_setting(
                            &shown.key,
                            recorded.as_ref().and_then(|held| {
                                held.entry(super::reconfiguring::SETTINGS, &shown.key)
                            }),
                        )
                    });
            SettingReport::of(shown, origin)
        })
        .collect();

    let things = declared::things(
        ctx,
        &file,
        register.as_ref().map(crate::plugin::Register::installed),
    );
    let declared = declared::declared(&file, &things);

    Ok(ConfigReport {
        settings,
        decisions: decisions(&file, &stores.settings),
        unmanaged: declared.listed,
        unmanaged_more: declared.more,
        changed,
        rehearsed: ctx.dry_run,
        consequence,
        review,
        consumers,
    })
}

/// What a change to `key` that landed replaced, handed to everything that takes it over
/// its contract, with lemonfiber's own check that reads what it records beside them: the
/// Usenet login to every Usenet client, and the operator's indexer to the indexer search.
/// Nothing where `key` is part of neither.
async fn handed_on(ctx: &Ctx, key: &str) -> Vec<crate::credential::Propagation> {
    let usenet = crate::config::PROVIDER_LOGIN_KEYS.contains(&key);
    if !usenet && !crate::config::INDEXER_KEYS.contains(&key) {
        return Vec::new();
    }
    let Ok(manifest) = ctx.stack.checked_manifest(ctx.today()) else {
        return Vec::new();
    };
    let project = super::targets::project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref());
    let fillers = super::targets::managed_fillers(ctx, &manifest, project.as_deref());
    let (mut consumers, read_by) = if usenet {
        (
            providing::propagated(ctx, &fillers).await,
            crate::config::PROVIDER_PASS_KEY,
        )
    } else {
        (
            crate::seed::run::sourcing::operators::propagated(ctx, &fillers).await,
            crate::config::INDEXER_APIKEY_KEY,
        )
    };
    if !consumers.is_empty() {
        consumers.extend(crate::credential::read_by_lemonfiber(read_by));
    }
    consumers
}

/// Every answer setup writes, each held where `file` or `settings` hold it.
fn decisions(file: &EnvFile, settings: &crate::settings::Settings) -> Vec<DecisionReport> {
    crate::reconfigure::DECISIONS
        .iter()
        .map(|decision| {
            let key = decision.key.as_str();
            let setting = crate::settings::fences::setting_of(key);
            DecisionReport {
                key: decision.key,
                cost: decision.cost,
                affects: decision.affects.to_owned(),
                held: setting
                    .map_or_else(|| file.get(key), |name| settings.value(name))
                    .is_some_and(|value| !value.is_empty()),
                credential: !crate::config::display::in_full(key),
                setting: setting.map(str::to_owned),
            }
        })
        .collect()
}

/// A proposed change, the sentence saying what making it costs, and the settings as
/// they stand once it has been dealt with.
struct Proposal {
    /// The difference, and where it stands.
    review: Review,
    /// What making it decided, where it decided something worth stating.
    consequence: Option<String>,
    /// The file as it now is — changed where the proposal reached it, and exactly as
    /// it was where it did not.
    ///
    /// Carried rather than read back off the disk, because a second read would be a
    /// second failure to report for one command, and the copy that failed would be
    /// the one no test could reach.
    file: EnvFile,
    /// Every service that reads the credential written, and how far it reached each.
    consumers: Vec<crate::credential::Propagation>,
}

/// The change weighed, proven where a service can prove it, and written where nothing
/// stands in the way.
///
/// # Errors
///
/// Returns the [`Problem`] for a settings file that could not be written.
async fn applying(
    ctx: &Ctx,
    path: &std::path::Path,
    held: EnvFile,
    change: (&str, &str),
    yes: &Yes,
) -> Result<Proposal, Box<Problem>> {
    let (key, value) = change;
    let (review, readers) = weighed(ctx, &held, change, yes).await?;
    let review = proved(ctx, &held, change, review).await;
    let would = readers.said().filter(|_| review.stance == Stance::Pending);
    let stranding = if review.differs() {
        super::project::changing(ctx, key, value, review.writes()).await
    } else {
        None
    };
    let consequence = [stated(ctx, &review, &held, key, value), stranding, would]
        .into_iter()
        .flatten()
        .reduce(|said, more| format!("{said}. {more}"));
    let mut proposal = Proposal {
        review,
        consequence,
        file: held,
        consumers: Vec::new(),
    };
    if !proposal.review.writes() {
        return Ok(proposal);
    }
    if let Err(why) = Box::pin(readers.stopped(ctx, key)).await {
        proposal.review = proposal.review.blocked(why);
        return Ok(proposal);
    }
    let landed = landed(ctx, path, change);
    proposal.consumers = Box::pin(readers.started(ctx)).await;
    if let Err(refused) = landed {
        return Err(Box::new(carrying::beneath(*refused, &proposal.consumers)));
    }
    proposal.file.set(key, value);
    Ok(proposal)
}

/// Write `value` as `key`: a credential in the secret store, and anything else in the settings
/// at `path`; and every secrets file that reads it again.
///
/// # Errors
///
/// Returns the [`Problem`] for a store or a settings file that could not be written.
fn landed(
    ctx: &Ctx,
    path: &std::path::Path,
    (key, value): (&str, &str),
) -> Result<(), Box<Problem>> {
    let journal = path.with_file_name(crate::config::paths::JOURNAL);
    let entering = crate::settings::legacy::Entering {
        operation: crate::settings::OPERATION,
        stamp: ctx.stamp(),
        at: ctx.seconds(),
        random: ctx.seams.random.as_ref(),
    };
    if let Some(entered) =
        crate::settings::legacy::entered(path, (key, value), &entering, &|changes| {
            super::recover::journalled(&journal, changes)
        })
    {
        entered.map_err(|err| Box::new(err.problem()))?;
        return reread(ctx, key);
    }
    if let Err(err) = store::set(path, key, value) {
        return Err(Box::new(err.problem()));
    }
    // Recorded as what lemonfiber last wrote here, so the next change can tell an
    // operator's edit from lemonfiber's own value rather than overwriting one
    // without saying so.
    super::reconfiguring::record(ctx, key, value);
    reread(ctx, key)
}

/// Every secrets file that reads `key`, written again with its new value.
///
/// # Errors
///
/// Returns the [`Problem`] for a store that cannot be read or a file that cannot be
/// written.
fn reread(ctx: &Ctx, key: &str) -> Result<(), Box<Problem>> {
    crate::settings::files::reread_now(ctx, &crate::settings::files::holding_of(key))
}

/// Where the proposal stands once everything that could stop it has been asked.
///
/// The classification comes first and the service second, deliberately: a change
/// nobody has agreed to is not going to happen, and reaching a live indexer to
/// prove a key for it would be spending somebody's rate limit on a decision that
/// has not been taken.
///
/// # Errors
///
/// Where the record of what is installed cannot be read.
async fn weighed(
    ctx: &Ctx,
    held: &EnvFile,
    change: (&str, &str),
    yes: &Yes,
) -> Result<(Review, carrying::Readers), Box<Problem>> {
    let readers = carrying::Readers::of(ctx, change.0).await?;
    let review = compared(ctx, held, change, (yes, &readers)).await;
    let review = match readers.refusal() {
        Some(why) if review.differs() => review.blocked(why),
        _ => review,
    };
    Ok((offered(ctx, held, change, yes, review).await, readers))
}

/// `review` with the offer that agrees to it where it is pending, or gone ahead where `yes`
/// is that offer. A command typed at the terminal carries its yes itself, so it is offered
/// nothing.
///
/// The offer covers all the review tells: the setting, what it holds and what it would hold,
/// each as a digest, and everything found, each of which is to be as it was read. What is
/// still coming down, and each client that did not say, is covered one by one: what is over
/// by now takes nothing from the yes, and what is new asks again.
async fn offered(
    ctx: &Ctx,
    held: &EnvFile,
    (key, value): (&str, &str),
    yes: &Yes,
    mut review: Review,
) -> Review {
    let answered = match yes {
        Yes::Typed | Yes::Agreed => return review,
        Yes::Unsaid => None,
        Yes::Offer(answered) => Some(answered),
    };
    if review.stance != Stance::Pending {
        return review;
    }
    let secrets = crate::settings::Stores::of(ctx).secrets;
    let wanted = secrets
        .keyed(value)
        .unwrap_or_else(|| crate::agreement::sealed(&[value]));
    let was = held.get(key).map_or_else(
        || "unset".to_owned(),
        |was| match secrets.keyed(was) {
            Some(keyed) => keyed,
            None if crate::config::display::in_full(key) => was.to_owned(),
            None => "set".to_owned(),
        },
    );
    let findings = Findings {
        active: Vec::new(),
        active_unread: Vec::new(),
        ..review.findings.clone()
    };
    let findings = serde_json::to_string(&findings).unwrap_or_default();
    let stranding = super::project::changing(ctx, key, value, false).await;
    let read = [
        key,
        &wanted,
        &was,
        &findings,
        &stranding.unwrap_or_default(),
    ];
    let coming = review
        .findings
        .active
        .iter()
        .map(|one| crate::agreement::sealed(&["coming down", &one.protocol, &one.name]));
    let silent = review
        .findings
        .active_unread
        .iter()
        .map(|one| crate::agreement::sealed(&["not saying", &one.service]));
    let parts: Vec<String> = std::iter::once(crate::agreement::over(&read))
        .chain(coming)
        .chain(silent)
        .collect();
    let standing = crate::agreement::joined(&parts);
    let agreed = answered.is_some_and(|answered| crate::agreement::covers(answered, &standing));
    if agreed && !ctx.dry_run {
        review.stance = Stance::Applied;
    } else {
        review.offer = Some(standing);
    }
    review
}

/// What the change comes to on this machine, before anybody's yes to it is held against it.
///
/// Only a command typed at the terminal is turned away for what a yes would go past: a
/// review names all of it and carries the offer that agrees to it.
async fn compared(
    ctx: &Ctx,
    held: &EnvFile,
    (key, value): (&str, &str),
    (yes, readers): (&Yes, &carrying::Readers),
) -> Review {
    let review = Review::proposed(
        key,
        held.get(key),
        value,
        &Consent {
            yes: yes.clone(),
            rehearsing: ctx.dry_run,
        },
    );
    if !review.differs() {
        return review;
    }
    // An area the operator declared unmanaged is not lemonfiber's to write, and the
    // refusal carries the reason they gave rather than one of lemonfiber's own. Asked
    // after the comparison above on purpose: a setting already holding what was asked
    // for has nothing to refuse, and saying "you told me to leave this alone" about a
    // change that would do nothing reads as an obstacle where there is none.
    if let Some(because) = crate::unmanaged::covering(&ctx.settings.unmanaged, key) {
        return review.blocked(format!("{}: {because}", crate::unmanaged::UNWRITTEN));
    }
    // A name nothing reads, or a value that would hand the containers the machine, is
    // refused before anything about it is worked out.
    if let Some(why) = allowed::refusal(ctx, held, key, value).await {
        return review.blocked(why);
    }
    // What the change comes to on this machine — where the library would land, what
    // is still coming down, what was edited underneath, what it opens and keeps —
    // worked out for a staged proposal as well as one about to land. A review that
    // withheld this until after the yes was given would be asking for a yes to
    // something unstated.
    let settled = *yes != Yes::Typed;
    let mut review = super::reconfiguring::assessed(ctx, review, held, (key, value), settled).await;
    review.findings.restarts = readers.restarts();
    review
}

/// The proposal once a live service has proven the credential it changes, where it is about
/// to be written and changes one a service can prove.
async fn proved(ctx: &Ctx, held: &EnvFile, (key, value): (&str, &str), review: Review) -> Review {
    if !review.writes() {
        return review;
    }
    match proving::wanted(held, key, value) {
        Proving::Nothing | Proving::Incomplete => review,
        Proving::Unreadable(why) => review.blocked(why),
        Proving::Replacement(replacement) => answered(ctx, review, &replacement).await,
    }
}

/// The proposal once the live service has answered about the replacement.
///
/// A replacement is kept only once its service accepted it, and no confirmation gets
/// past that: one the service refused, or that nothing answered for, leaves the
/// credential in force where it is. A credential the service accepted but is limiting
/// is stored, since what is limited is the account behind it.
async fn answered(ctx: &Ctx, review: Review, replacement: &Credential) -> Review {
    let proof = ctx.validator.validate(replacement).await.withheld();
    let refusal = match &proof {
        Validation::Rejected { detail } => Some(format!(
            "the service refused the replacement, so the one in force was kept: {detail}. {}",
            correcting(replacement).action
        )),
        Validation::Unreachable { detail } => Some(format!(
            "the replacement could not be proven, so the one in force was kept: {detail}. {}",
            reaching(replacement).action
        )),
        Validation::Valid { .. } | Validation::Degraded { .. } => None,
    };
    let review = review.proven(proof);
    match refusal {
        Some(why) => review.blocked(why),
        None => review,
    }
}

/// What the proposed change costs, where it costs anything.
///
/// One sentence rather than a list, because one call changes one setting: the change
/// either has a cost worth stating or it has none. Stated for a change that is only
/// staged as well as for one that landed — a review step that withheld the cost until
/// after the write would be a review step in name only.
///
/// Naming a front door is the one change whose consequence does not depend on what
/// the setting was before. Every other answer this product gives about the door is
/// worked out afresh, so a stack that changes is answered about as it is; a named
/// one is answered about as it was decided, and saying so belongs at the moment it
/// is decided.
///
/// The forwarded port is nothing where the stack does not torrent: a forwarded port
/// buys it nothing, so the sentence would be about a problem this operator cannot
/// have. It is worked out from the difference rather than from the file on disk, so a
/// rehearsal is told what it would cost as plainly as a write is told what it did.
fn stated(ctx: &Ctx, review: &Review, held: &EnvFile, key: &str, value: &str) -> Option<String> {
    if review.stance == Stance::Unchanged {
        return None;
    }
    consequence(ctx, held, key, value)
}

/// What changing `key` from what `held` holds to `value` costs, where it costs anything.
pub(crate) fn consequence(ctx: &Ctx, held: &EnvFile, key: &str, value: &str) -> Option<String> {
    if key == crate::config::FRONT_DOOR_KEY {
        return Some(crate::door::KEPT.to_owned());
    }
    // Every answer setup wrote says what changing it affects, and the catalogue is the
    // one place that knows. A surface that writes a setting cannot then state a cost
    // the rest of the product disagrees with, and a decision nobody catalogued says
    // nothing rather than a guess.
    if let Some(entry) = crate::reconfigure::decision(key) {
        return Some(format!("changing this affects {}", entry.affects));
    }
    if !ctx.settings.supported().tunnelled() {
        return None;
    }
    let mut proposed = held.clone();
    proposed.set(key, value);
    super::unforwarded::on_change(
        &port_forward_from_env(held),
        &port_forward_from_env(&proposed),
    )
    .map(str::to_owned)
}

#[cfg(test)]
mod tests;
