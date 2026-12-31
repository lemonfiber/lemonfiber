//! The yes to an install, an update or a removal: the offer its reading named, and the
//! approval of every value a recipe would carry somewhere else.
//!
//! **There is no bare yes.** Asked with no offer, each of the three is its reading —
//! what it would do, with the name that reading goes by — and nothing is written.
//! Answered with that name, the reading is made again from what is there now, part by
//! part, and the run acts only where every part agrees. Where one does not, the answer
//! is refused naming each part that moved.
//!
//! **A value sent elsewhere is agreed to as itself.** The offer covers the list of what
//! a recipe would carry where, so a list that changed is a moved offer; and each value
//! on it is approved in a list of its own, so agreeing to an install is never agreeing
//! to what it sends.

use serde::Serialize;

use std::collections::BTreeMap;

use super::standing::Standing;
use crate::error::codes::plugin::{PLUGIN_OFFER_MOVED, UNAPPROVED};
use crate::error::{Problem, Remedy, State};
use crate::plugin::{Changing, Installed, Taking};

use super::super::Ctx;

/// The parts an install's offer is named over, as a refusal names them.
pub(super) const INSTALLING: [&str; 6] = [
    "the plugin",
    "what it would write",
    "who fills what it can fill",
    "what it would ask for",
    "what it would send where",
    "what it would start again",
];

/// The parts an update's offer is named over, as a refusal names them.
pub(super) const UPDATING: [&str; 8] = [
    "the plugin",
    "the version it replaces",
    "what it would write",
    "who fills what it can fill",
    "what it would ask for",
    "what it would stop",
    "what it would send where",
    "what it would start again",
];

/// The parts a removal's offer is named over, as a refusal names them.
pub(super) const REMOVING: [&str; 3] = [
    "the plugin it removes",
    "what it would stop",
    "what it would leave unfilled",
];

/// The parts proving a plugin again is offered over, as a refusal names them.
pub(super) const PROVING: [&str; 2] = ["the plugin it proves", "what is kept against it"];

/// The parts running a demand recipe is offered over, as a refusal names them.
pub(super) const DEMANDING: [&str; 3] = [
    "the plugin whose recipe it runs",
    "the recipe it runs",
    "what it would send where",
];

/// What the operator gave as their yes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Consent {
    /// The offer being answered, as its reading named it. Nothing is the reading itself.
    pub agreement: Option<String>,
    /// Every value a recipe would carry elsewhere that was approved, as `value@to`, every
    /// privileged shape, as `shape@service`, and every grant, as `setting@plugin`.
    pub approved: Vec<String>,
    /// Every grant the operator declined, as `setting@plugin`: the credential does not
    /// cross and the act goes on without it.
    pub declined: Vec<String>,
    /// Every value the operator supplied for a recipe to bring in, by the input's name.
    pub inputs: Inputs,
}

/// The values an operator supplied for a recipe's inputs, by name.
///
/// A value may be a secret — a claim code, a password typed at a prompt — so it is held
/// here and handed to the recipe that asks for it, and is never part of the offer, the
/// journal or anything said back. Even a debug rendering names the inputs and not what
/// they hold.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Inputs(BTreeMap<String, String>);

impl Inputs {
    /// These values, by the input each was given for.
    #[must_use]
    pub const fn of(values: BTreeMap<String, String>) -> Self {
        Self(values)
    }

    /// Every value, by name.
    #[must_use]
    pub const fn values(&self) -> &BTreeMap<String, String> {
        &self.0
    }

    /// The values written each as its input's name, `=`, and the value, as a command
    /// line and a request carry them. Nothing where one is written without its `=`,
    /// which a caller refuses without repeating what was written, since what follows a
    /// name may be a secret.
    #[must_use]
    pub fn written(written: &[String]) -> Option<Self> {
        written
            .iter()
            .map(|one| {
                one.split_once(GIVEN_AS)
                    .map(|(name, value)| (name.trim().to_owned(), value.to_owned()))
            })
            .collect::<Option<BTreeMap<_, _>>>()
            .map(Self)
    }
}

/// What divides an input's name from its value where one is written.
const GIVEN_AS: char = '=';

impl std::fmt::Debug for Inputs {
    fn fmt(&self, into: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        into.debug_set().entries(self.0.keys()).finish()
    }
}

/// Who fills each capability the plugin provides once it is there: each it would leave
/// contested, and each another service goes on filling, whether or not that one runs now.
fn who_fills(standing: &Standing) -> String {
    let kept: Vec<[&str; 3]> = standing
        .idle
        .iter()
        .map(|one| {
            [
                one.capability.as_str(),
                one.candidate.service.as_str(),
                one.filler.service.as_str(),
            ]
        })
        .collect();
    crate::agreement::over(&[&json(&standing.contests), &json(&kept)])
}

/// What an install is offered as: the plugin, what it would write, who fills what it can
/// fill, what it would ask for, what it would send where, and what it would start
/// again. `read` is the SHA-256
/// of the manifest's bytes as they were read.
pub(super) fn installing(
    read: &str,
    would: &Installed,
    changes: &[Changing],
    standing: &Standing,
) -> String {
    let sent = crate::plugin::Recipe::approvals(&would.recipes).join("\n");
    crate::agreement::joined(&[
        the_plugin(read, would),
        crate::agreement::over(&[&json(changes)]),
        who_fills(standing),
        crate::agreement::over(&[&json(&standing.asks)]),
        crate::agreement::over(&[&sent]),
        crate::agreement::over(&[&json(&standing.restarts)]),
    ])
}

/// What an update is offered as: an install's parts, with the version it replaces and
/// what it would stop.
pub(super) fn updating(
    read: &str,
    was: &Installed,
    would: &Installed,
    changes: &[Changing],
    standing: &Standing,
) -> String {
    let stops = stopping(was).join("\n");
    let sent = crate::plugin::Recipe::approvals(&would.recipes).join("\n");
    crate::agreement::joined(&[
        the_plugin(read, would),
        crate::agreement::over(&[&json(was)]),
        crate::agreement::over(&[&json(changes)]),
        who_fills(standing),
        crate::agreement::over(&[&json(&standing.asks)]),
        crate::agreement::over(&[&stops]),
        crate::agreement::over(&[&sent]),
        crate::agreement::over(&[&json(&standing.restarts)]),
    ])
}

/// What a removal is offered as: the plugin as the record holds it, what it would stop,
/// and what it would leave unfilled.
pub(super) fn removing(going: &Installed, leaves: &[crate::plugin::Unfilled]) -> String {
    let plugin = json(going);
    let stops = stopping(going).join("\n");
    let unfilled = json(leaves);
    crate::agreement::parted(&[&[&plugin], &[&stops], &[&unfilled]])
}

/// What proving a plugin again is offered as: the plugin as the record holds it, and
/// every answer kept against it that a pass would clear.
pub(super) fn proving(plugin: &Installed, kept: &[crate::plugin::Nonconforming]) -> String {
    crate::agreement::parted(&[&[&json(plugin)], &[&json(kept)]])
}

/// What running a demand recipe is offered as: the plugin as the record holds it, the
/// recipe as the operator agrees to it, and every value it would carry where.
pub(super) fn demanding(plugin: &Installed, recipe: &crate::plugin::Recipe) -> String {
    let sent = crate::plugin::Recipe::approvals(std::slice::from_ref(recipe)).join("\n");
    crate::agreement::parted(&[&[&json(plugin)], &[&json(recipe)], &[&sent]])
}

/// Every service a plugin's going stops.
pub(super) fn stopping(plugin: &Installed) -> Vec<String> {
    plugin
        .services
        .iter()
        .map(|placed| placed.service.clone())
        .collect()
}

/// Whether this run acts on what it read, refused where the yes it was given is not a
/// yes to this reading.
///
/// No offer is the reading, and acts on nothing. An offer is checked part by part and
/// the approvals beside it one by one, on a rehearsal as on the real run, so a
/// rehearsal answering an offer says what the real run would say to it; and only the
/// real run acts.
///
/// # Errors
///
/// Where the offer names a reading that has since moved, naming each part that did;
/// and where something the reading lists was not approved, or an approval names
/// something it does not list.
pub(super) fn acting(
    ctx: &Ctx,
    consent: &Consent,
    plugin: &str,
    standing: &str,
    parts: &[&str],
    asked: &[&str],
) -> Result<bool, Box<Problem>> {
    judged(ctx, consent, plugin, (standing, parts), (asked, &[]))
}

/// Whether this run acts on what it read, as [`acting`] answers, where each of `asked` is
/// to be approved and each of `decided` approved or declined, and nothing is both.
///
/// # Errors
///
/// As [`acting`]; and where one of `decided` is neither approved nor declined, or both, or
/// a decline names anything else.
fn judged(
    ctx: &Ctx,
    consent: &Consent,
    plugin: &str,
    (standing, parts): (&str, &[&str]),
    (asked, decided): (&[&str], &[&str]),
) -> Result<bool, Box<Problem>> {
    let Some(answered) = consent.agreement.as_deref() else {
        return Ok(false);
    };
    let moved = crate::agreement::differs(answered, standing, parts);
    if !moved.is_empty() {
        return Err(Box::new(offer_moved(plugin, &moved, standing)));
    }
    if let Some(both) = consent
        .declined
        .iter()
        .find(|refused| consent.approved.contains(refused))
    {
        return Err(Box::new(approved_and_declined(plugin, both)));
    }
    let given = |pair: &str, by: &[String]| by.iter().any(|one| one == pair);
    let missing: Vec<&str> = asked
        .iter()
        .copied()
        .filter(|pair| !given(pair, &consent.approved))
        .chain(
            decided
                .iter()
                .copied()
                .filter(|pair| !given(pair, &consent.approved) && !given(pair, &consent.declined)),
        )
        .collect();
    if !missing.is_empty() {
        return Err(Box::new(unapproved(plugin, &missing)));
    }
    if let Some(stray) = consent
        .approved
        .iter()
        .find(|one| !asked.contains(&one.as_str()) && !decided.contains(&one.as_str()))
        .or_else(|| {
            consent
                .declined
                .iter()
                .find(|one| !decided.contains(&one.as_str()))
        })
    {
        return Err(Box::new(approves_nothing(plugin, stray)));
    }
    Ok(!ctx.dry_run)
}

/// Who an approval is refused as not asked by, where nothing is on offer.
const NOTHING_ON_OFFER: &str = "nothing on offer";

/// Whether `approved` is every approval each of `asked` lists, by the plugin whose reading
/// lists them, and nothing else: what a start or an update answers for the installs it
/// offers, before any of them is acted on.
///
/// # Errors
///
/// Where a reading lists an approval `approved` does not give, naming that plugin and each
/// it was not given, and where an approval names something no reading lists.
pub(crate) fn all_approved(
    asked: &[(&str, &[String])],
    approved: &[String],
) -> Result<(), Box<Problem>> {
    for (plugin, listed) in asked {
        let missing: Vec<&str> = listed
            .iter()
            .filter(|pair| !approved.contains(pair))
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            return Err(Box::new(unapproved(plugin, &missing)));
        }
    }
    none_stray(asked, approved)
}

/// Whether every one of `approved` is an approval one of `asked` lists.
///
/// # Errors
///
/// Where an approval names something no reading lists.
pub(crate) fn none_stray(
    asked: &[(&str, &[String])],
    approved: &[String],
) -> Result<(), Box<Problem>> {
    if let Some(stray) = approved
        .iter()
        .find(|given| !asked.iter().any(|(_, listed)| listed.contains(given)))
    {
        let plugins: Vec<&str> = asked.iter().map(|(plugin, _)| *plugin).collect();
        let whose = if plugins.is_empty() {
            NOTHING_ON_OFFER.to_owned()
        } else {
            plugins.join(" or ")
        };
        return Err(Box::new(approves_nothing(&whose, stray)));
    }
    Ok(())
}

/// Whether this run acts on an install's or an update's reading, refused as [`acting`]
/// refuses, and every service that reading has taking a privileged shape. Each grant the
/// reading names, as `<setting>@<plugin>`, is approved or declined beside the rest, and
/// every other approval it lists is approved, letting its services reach the core among them,
/// which is never declined.
///
/// # Errors
///
/// As [`judged`], over every approval and grant the reading lists.
pub(super) fn answered(
    ctx: &Ctx,
    consent: &Consent,
    would: &Installed,
    standing: &str,
    parts: &[&str],
) -> Result<(bool, Vec<Taking>), Box<Problem>> {
    let taking = crate::plugin::taking(would);
    let grants: Vec<String> = would
        .granted
        .iter()
        .filter(|grant| grant.reaching().is_none())
        .map(|grant| grant.approval(&would.plugin))
        .collect();
    let asked: Vec<String> = would
        .asked(&taking)
        .into_iter()
        .filter(|one| !grants.contains(one))
        .collect();
    let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
    let grants: Vec<&str> = grants.iter().map(String::as_str).collect();
    let acts = judged(
        ctx,
        consent,
        &would.plugin,
        (standing, parts),
        (&asked, &grants),
    )
    .map_err(|refused| super::granting::reaching::refusing(would, consent, refused))?;
    Ok((acts, taking))
}

/// The plugin as an operator reads it, sealed: the bytes of its manifest as they were
/// read, and what installing it would record, which names where it came from. The
/// moment it would be recorded at is left out, because it is a fact about the run
/// rather than about the plugin.
///
/// Sealed rather than checksummed, because this is the one part a stranger writes: a
/// manifest rewritten after it was read, to answer to the offer the original was read
/// under, would otherwise be installed on the strength of an agreement to a different
/// file.
fn the_plugin(read: &str, would: &Installed) -> String {
    let source = Installed {
        installed_at: None,
        forms: Vec::new(),
        images: Vec::new(),
        granted: super::granting::approved(&would.granted, None),
        ..would.clone()
    };
    crate::agreement::sealed(&[read, &json(&source)])
}

/// A value as words an offer can be named over.
fn json(value: &(impl Serialize + ?Sized)) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

/// An answer naming a reading that has since moved.
fn offer_moved(plugin: &str, moved: &[&str], standing: &str) -> Problem {
    Problem::new(
        PLUGIN_OFFER_MOVED,
        format!("That agreement was given for a different reading of {plugin}"),
        format!(
            "Since it was read, {} changed, so nothing was changed. Agreeing to it now \
             would be agreeing to something nobody saw.",
            moved.join(" and ")
        ),
        Remedy::new("Read it again, and answer the name it prints")
            .with_detail(format!("the offer standing now is {standing}")),
    )
    .in_state(State::Guided)
}

/// What the reading lists as approved one by one that nobody approved.
fn unapproved(plugin: &str, missing: &[&str]) -> Problem {
    Problem::new(
        UNAPPROVED,
        format!("{plugin} asks for approvals it was not given"),
        "Nothing was changed. A value a recipe would carry to another host, a privileged shape \
         a service would take, and another service's credential granted to the plugin, are \
         each agreed to as themselves, apart from the plugin, and these were not; a credential \
         may be declined instead.",
        Remedy::new(
            "Approve each one the reading lists, by name, with the offer, or decline each \
             credential it names",
        )
        .with_detail(missing.join(", ")),
    )
    .in_state(State::Guided)
}

/// One credential both approved and declined, said through the sanitiser because it is the
/// asker's own words.
fn approved_and_declined(plugin: &str, both: &str) -> Problem {
    Problem::new(
        UNAPPROVED,
        format!(
            "{} is both approved and declined for {plugin}",
            crate::text::plain(both)
        ),
        "Nothing was changed. Each credential the reading names is approved or declined, never \
         both.",
        Remedy::new("Answer the offer again, approving or declining each one once"),
    )
    .in_state(State::Guided)
}

/// An approval naming something the reading does not list, said through the sanitiser
/// because it is the asker's own words rather than the reading's.
fn approves_nothing(plugin: &str, stray: &str) -> Problem {
    Problem::new(
        UNAPPROVED,
        format!(
            "{} is not something {plugin} asks to be approved",
            crate::text::plain(stray)
        ),
        "Nothing was changed. An approval names one value and one destination, one shape and \
         the service taking it, or one credential and the plugin granted it, and a decline one \
         credential, as the reading lists them, never more than one at once; one naming \
         anything else was given for a different reading.",
        Remedy::new("Read it again, and approve or decline only what it lists"),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
