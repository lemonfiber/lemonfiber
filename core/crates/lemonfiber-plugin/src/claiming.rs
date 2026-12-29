//! Whether what a manifest claims and contributes holds against what this build
//! publishes.
//!
//! Two vocabularies decide it, and both are lemonfiber's: the capabilities a service
//! may claim, and the points a plugin may put a row at. A manifest is held to them
//! here rather than at the moment it is installed, because every one of these
//! refusals is about the *declaration* — and an author who has to install a plugin to
//! find out their claim is unbound is an author debugging somebody else's machine.
//!
//! Every violation is reported in one pass, each naming where it is. The refusals are
//! deliberately wordy on one side: a name that was not recognised is named alongside
//! the ones that were, because "no such capability" without the list is a riddle.
//!
//! What is **not** here is the rest of the contract — the required fields, the digest,
//! the forms, the paths. Those are the reader's, and this module is only the half that
//! needs a published set to decide at all.

mod bundled;
mod contributing;

use std::collections::{BTreeMap, BTreeSet};

use crate::schema::{Claim, ClaimProbe, Expect, Manifest, Service};
use crate::vocabulary::{
    self, Capability, Constraint, Credential, Probe, ProbeKind, Removed, Requirement,
};
use crate::Violation;

pub use bundled::{bundled, Bundled};

/// Everything a manifest declares that the two published vocabularies refuse.
///
/// `occupied` is the identities the registers already hold, passed in for the reason
/// the extension points take it: a bundled check that is renamed has to move what a
/// contribution may collide with, rather than leaving a stale name free to be taken.
///
/// An empty answer is not a valid manifest. It means the two things this decides —
/// what the services claim, and what the plugin contributes — hold.
#[must_use]
pub fn violations(manifest: &Manifest, occupied: &[&str]) -> Vec<Violation> {
    let mut found = Vec::new();
    for service in &manifest.services {
        claimed_by(service, &manifest.plugin.id, &mut found);
    }
    demonstrated(manifest, &mut found);
    contributing::contributed(manifest, occupied, &mut found);
    found
}

/// The capabilities one service says it can do.
///
/// Two shapes and no third. A core name is lemonfiber's, comes from the published
/// vocabulary and has to be demonstrated; a namespaced one is this plugin's, is inert
/// until something asks for it, and has no published contract to satisfy.
fn claimed_by(service: &Service, plugin: &str, found: &mut Vec<Violation>) {
    let at = format!("service {}", service.id);
    for name in &service.provides {
        if lemonfiber_contract::capabilities::is_facet(name) {
            found.push(Violation {
                location: format!("{at}.provides"),
                message: format!(
                    "names {name}, a facet: lemonfiber asks it of every service that speaks its \
                     contract, so a service speaks it and does not provide it"
                ),
            });
        } else if awaiting(name) {
            if !service
                .speaks
                .iter()
                .any(|named| lemonfiber_contract::capability_of(named) == Some(name.as_str()))
            {
                found.push(Violation {
                    location: format!("{at}.provides"),
                    message: format!(
                        "{name} awaits its bundled declarer, so the vocabulary publishes no probe \
                         for it, and only a service speaking its contract may provide it"
                    ),
                });
            }
        } else if vocabulary::is_core_name(name) {
            core(
                name,
                &format!("{at}.provides"),
                vocabulary::removed(),
                found,
            );
        } else if !namespaced_with(name, plugin) {
            found.push(Violation {
                location: format!("{at}.provides"),
                message: format!(
                    "{name} is neither a core name — an area, a dot and a verb — nor namespaced \
                     with this plugin's id ({plugin}:…), and a capability that is neither is one \
                     nothing can ask for"
                ),
            });
        }
    }
}

/// Every capability `manifest` provides that awaits its bundled declarer, each refused:
/// until a bundled service declares one, only a first-party plugin may provide it, and
/// whether this one is first-party is the caller's to know.
#[must_use]
pub fn awaited(manifest: &Manifest) -> Vec<Violation> {
    let provided = manifest.services.iter().flat_map(|service| {
        service
            .provides
            .iter()
            .filter(|name| awaiting(name))
            .map(|name| Violation {
                location: format!("service {}.provides", service.id),
                message: format!(
                    "{name} awaits its bundled declarer, and until one is bundled only a \
                     first-party plugin may provide it"
                ),
            })
    });
    let asked = manifest
        .asking
        .iter()
        .enumerate()
        .filter(|(_, ask)| awaiting(&ask.capability))
        .map(|(at, ask)| Violation {
            location: format!(
                "{}.capability",
                ask.service
                    .as_deref()
                    .map_or_else(|| format!("ask #{}", at + 1), |id| format!("ask {id}"))
            ),
            message: format!(
                "{} awaits its bundled declarer, and until one is bundled only a first-party \
                 plugin may ask for it",
                ask.capability
            ),
        });
    provided.chain(asked).collect()
}

/// Whether `name` is a capability whose contract this build speaks and that no bundled
/// service declares yet.
#[must_use]
pub fn awaiting(name: &str) -> bool {
    lemonfiber_contract::capabilities::AWAITING_A_BUNDLED_CLAIMANT.contains(&name)
}

/// One core-shaped name, against the generation this build carries.
///
/// A name a published generation carried and this one does not is told which
/// generation it went in. That is a different fact from a name that never existed and
/// the only one of the two an author can act on, so the two refusals are not merged.
pub(crate) fn core(name: &str, location: &str, removed: &[Removed], found: &mut Vec<Violation>) {
    if vocabulary::carried().iter().any(|held| held.name == name) {
        return;
    }
    let location = location.to_owned();
    if let Some(gone) = removed.iter().find(|one| one.name == name) {
        found.push(Violation {
            location,
            message: format!(
                "{name} was removed in capability vocabulary generation {}, so this names a capability \
                 this build no longer carries",
                gone.removed_in
            ),
        });
        return;
    }
    found.push(Violation {
        location,
        message: format!(
            "{name} names no capability the published vocabulary carries; it carries: {}",
            listed(vocabulary::carried().iter().map(|held| held.name))
        ),
    });
}

/// A declaration and its evidence, held to each other.
///
/// `provides` says what a service can do and `[[claim]]` shows it, so neither half
/// stands alone: a core name nothing demonstrates asserts, and a claim for a name no
/// service declares demonstrates something nobody said. A capability its service speaks
/// the contract of is demonstrated by that contract instead.
fn demonstrated(manifest: &Manifest, found: &mut Vec<Violation>) {
    let mut declared: BTreeMap<&str, &str> = BTreeMap::new();
    for service in &manifest.services {
        for name in service
            .provides
            .iter()
            .map(String::as_str)
            .filter(|name| vocabulary::is_core_name(name))
        {
            if let Some(first) = declared.insert(name, service.id.as_str()) {
                found.push(Violation {
                    location: format!("service {}.provides", service.id),
                    message: format!(
                        "{name} is a core capability and {first} already declares it; something \
                         asks for one of these by name and exactly one service answers, so two \
                         services of one plugin is not a choice an operator could make — it is \
                         two answers to one question, decided here rather than contested on their \
                         machine"
                    ),
                });
            }
        }
    }

    let mut claimed: BTreeSet<&str> = BTreeSet::new();
    for claim in &manifest.claims {
        let at = format!("claim {}", claim.capability);
        if !vocabulary::is_core_name(&claim.capability) {
            found.push(Violation {
                location: at,
                message: format!(
                    "{} is this plugin's own capability, and a namespaced capability has no \
                     published contract to satisfy — it is declared in provides and shown by a \
                     [[proof]] instead",
                    claim.capability
                ),
            });
            continue;
        }
        if !claimed.insert(&claim.capability) {
            found.push(Violation {
                location: at.clone(),
                message: format!("{} is claimed twice", claim.capability),
            });
        }
        if !declared.contains_key(claim.capability.as_str()) {
            found.push(Violation {
                location: at.clone(),
                message: format!(
                    "{} is in no service's provides, so nothing here has said it can do it",
                    claim.capability
                ),
            });
        }
        if let Some(held) = vocabulary::carried()
            .iter()
            .find(|held| held.name == claim.capability)
        {
            bound(claim, held, &at, found);
            if let Some(service) = declared.get(claim.capability.as_str()) {
                unheld(manifest, claim, held, service, &at, found);
            }
        }
    }

    let undemonstrated = declared
        .iter()
        .filter(|(name, service)| !claimed.contains(*name) && !spoken(manifest, service, name));
    for (name, service) in undemonstrated {
        found.push(Violation {
            location: format!("service {service}.provides"),
            message: format!(
                "{name} is declared and demonstrated by no [[claim]]; a capability is \
                 demonstrated, not asserted"
            ),
        });
    }
}

/// The probes a claim binds that are asked as the operator, where the service providing
/// its capability is one an adapter of the plugin fronts.
///
/// lemonfiber holds no credential for such a service but the key it mints for the
/// adapter, so a probe asked as the operator there is asked with something nobody holds.
/// What it would show is shown through the adapter's conformance cases.
fn unheld(
    manifest: &Manifest,
    claim: &Claim,
    capability: &Capability,
    service: &str,
    at: &str,
    found: &mut Vec<Violation>,
) {
    let Some(adapter) = manifest
        .services
        .iter()
        .find(|one| one.id != service && one.fronts.as_deref() == Some(service))
    else {
        return;
    };
    let operators = claim.probes.iter().filter(|binding| {
        capability
            .probes
            .iter()
            .any(|probe| probe.id == binding.id && probe.credential == Credential::Operator)
    });
    for binding in operators {
        found.push(Violation {
            location: format!("{at}.probe {}", binding.id),
            message: format!(
                "{} is asked with the operator's credential, and {service} is fronted by the \
                 adapter {}, so lemonfiber holds no credential for {service} but the key it mints \
                 for {}; what this probe would show is shown through {}'s conformance cases \
                 instead",
                binding.id, adapter.id, adapter.id, adapter.id
            ),
        });
    }
}

/// Whether `service` speaks `capability`'s contract, which is what demonstrates it.
fn spoken(manifest: &Manifest, service: &str, capability: &str) -> bool {
    manifest
        .services
        .iter()
        .filter(|one| one.id == service)
        .flat_map(|one| &one.speaks)
        .any(|named| lemonfiber_contract::capability_of(named) == Some(capability))
}

/// The probes a claim binds, against the ones its capability declares.
///
/// Every one of them, exactly once, and no others. The vocabulary owns what must be
/// shown and the claimant owns where to ask it, so a binding that is missing is a
/// contract half-satisfied and one that is invented is evidence for nothing.
fn bound(claim: &Claim, capability: &Capability, at: &str, found: &mut Vec<Violation>) {
    let declares = listed(capability.probes.iter().map(|probe| probe.id));
    let mut seen: BTreeSet<&str> = BTreeSet::new();

    for binding in &claim.probes {
        let location = format!("{at}.probe {}", binding.id);
        if !seen.insert(&binding.id) {
            found.push(Violation {
                location: location.clone(),
                message: format!("{} is bound twice", binding.id),
            });
        }
        let Some(probe) = capability
            .probes
            .iter()
            .find(|probe| probe.id == binding.id)
        else {
            found.push(Violation {
                location,
                message: format!(
                    "{} is not a probe {} declares; it declares: {declares}",
                    binding.id, capability.name
                ),
            });
            continue;
        };
        asked_as(binding, probe, &location, found);
        within(&binding.expect, probe, &location, found);
        asks_nothing_of_the_library(&binding.expect, &location, found);
    }

    for probe in capability.probes {
        if !seen.contains(probe.id) {
            found.push(Violation {
                location: at.to_owned(),
                message: format!(
                    "binds no probe {}, which {} declares; it declares: {declares}",
                    probe.id, capability.name
                ),
            });
        }
    }
}

/// How one binding asks, against how its probe is asked.
///
/// Exactly one of a request and a run, and the kind the vocabulary declares the probe:
/// a run where the capability's fillers listen on nothing, a request everywhere else. A
/// run is held to the bounds every run is given.
fn asked_as(binding: &ClaimProbe, probe: &Probe, at: &str, found: &mut Vec<Violation>) {
    let kind = probe.kind();
    let message = match (&binding.request, &binding.run) {
        (Some(_), Some(_)) => Some(format!(
            "declares both request and run; {} is asked as a {}, exactly one of the two",
            probe.id,
            kind.as_str()
        )),
        (None, None) => Some(format!(
            "declares neither request nor run, so it asks nothing; {} is asked as a {}",
            probe.id,
            kind.as_str()
        )),
        (Some(_), None) if kind == ProbeKind::Run => Some(format!(
            "declares a request, and {} is a run of the image's own program; it declares run",
            probe.id
        )),
        (None, Some(_)) if kind == ProbeKind::Request => Some(format!(
            "declares a run, and {} is a request of the running service; it declares request",
            probe.id
        )),
        _ => None,
    };
    if let Some(message) = message {
        found.push(Violation {
            location: at.to_owned(),
            message,
        });
    }
    if let Some(run) = &binding.run {
        crate::refusing::program::bounded(at, run, found);
    }
}

/// One binding's expectation, against what its probe permits.
///
/// A claim demonstrated by the wrong evidence is an undemonstrated claim, and the two
/// ways that happens are an ending the probe does not accept as an answer, a status or
/// an exit status, and a body or an output nothing is said about.
fn within(expect: &Expect, probe: &Probe, at: &str, found: &mut Vec<Violation>) {
    let (key, written) = match probe.requires {
        Requirement::Request { .. } => ("status", expect.status.map(i64::from)),
        Requirement::Run { .. } => ("exit", expect.exit),
    };
    let endings = probe.requires.endings();
    let permitted = listed(endings.iter().map(i64::to_string));
    if !written.is_some_and(|ending| endings.contains(&ending)) {
        found.push(Violation {
            location: at.to_owned(),
            message: match written {
                Some(ending) => format!(
                    "expects {key} {ending}, and {} is answered with: {permitted}",
                    probe.id
                ),
                None => format!(
                    "expects no {key}, and {} is answered by one of: {permitted}",
                    probe.id
                ),
            },
        });
    }

    let body = probe.requires.body();
    if body.is_empty() {
        return;
    }
    if !body.iter().any(|constraint| carries(expect, *constraint)) {
        found.push(Violation {
            location: at.to_owned(),
            message: format!(
                "constrains no body, and {} is shown by one of: {}",
                probe.id,
                listed(body.iter().map(|one| one.as_str()))
            ),
        });
    }
}

/// Whether an expectation says the thing a constraint is.
///
/// A key that is present and asserts nothing does not count. `json_is_absent = false`
/// is the case the rule was written for: it reads as a constraint and no runner
/// evaluates it, so treating it as evidence would let a claim satisfy a body
/// requirement by writing a word.
///
/// The same is true of every empty collection, and the rule was applied to one case out
/// of seven. `json_has_keys = []`, `json = {}`, `json_types = {}` and
/// `json_at_least = {}` all deserialise to `Some(empty)`, so each satisfied the body
/// requirement — and then the runner iterated an empty collection, found nothing wrong,
/// and reported the capability demonstrated on the evidence that something answered
/// `200`. A port proxy answers `200`.
///
/// `content_type = ""` and `body_starts_with = ""` are the string form of it: `contains`
/// and `starts_with` are both true of every body.
///
/// `json_array_min = 0` stays a constraint, and the difference is real: the shape check
/// behind it still requires the body to parse as an array, which is what the vocabulary
/// says *reads as a list* means.
pub(crate) fn carries(expect: &Expect, constraint: Constraint) -> bool {
    match constraint {
        Constraint::Status => expect.status.is_some(),
        Constraint::Json => expect.json.as_ref().is_some_and(|held| !held.is_empty()),
        Constraint::JsonHasKeys => expect
            .json_has_keys
            .as_ref()
            .is_some_and(|keys| !keys.is_empty()),
        Constraint::JsonTypes => expect
            .json_types
            .as_ref()
            .is_some_and(|held| !held.is_empty()),
        Constraint::JsonAtLeast => expect
            .json_at_least
            .as_ref()
            .is_some_and(|held| !held.is_empty()),
        Constraint::JsonArrayMin => expect.json_array_min.is_some(),
        Constraint::JsonIsAbsent => expect.json_is_absent == Some(true),
        Constraint::ContentType => expect
            .content_type
            .as_ref()
            .is_some_and(|kind| !kind.is_empty()),
        Constraint::BodyStartsWith => expect
            .body_starts_with
            .as_ref()
            .is_some_and(|front| !front.is_empty()),
        Constraint::Exit => expect.exit.is_some(),
        Constraint::StdoutStartsWith => expect
            .stdout_starts_with
            .as_ref()
            .is_some_and(|front| !front.is_empty()),
    }
}

/// A probe gates an install, so it asks what the service does rather than what the
/// operator has put in it.
///
/// A count above zero is the only way an expectation can say something about how much
/// the operator holds; everything else it can say is about shape. So that is where the
/// rule bites, and it is the mistake both published plugins made within an hour of the
/// vocabulary existing — *at least one series* reads as the stronger proof and is a
/// plugin nobody can install until they have copied their library over.
///
/// A contributed check is deliberately not held to this. It reports on a running stack
/// rather than gating an install, so one that fails on a fresh machine is a check doing
/// its job.
fn asks_nothing_of_the_library(expect: &Expect, at: &str, found: &mut Vec<Violation>) {
    if let Some(least) = expect.json_array_min.filter(|least| *least > 0) {
        found.push(Violation {
            location: format!("{at}.expect.json_array_min"),
            message: format!(
                "at least {least} asserts the operator has put something there, and a probe gates \
                 an install; 0 says the answer reads as a list without saying how long it is"
            ),
        });
    }
    for (key, least) in expect.json_at_least.iter().flatten() {
        if *least > 0 {
            found.push(Violation {
                location: format!("{at}.expect.json_at_least"),
                message: format!(
                    "{key} at least {least} asserts the operator has put something there, and a \
                     probe gates an install; a contributed check may say this and a probe may not"
                ),
            });
        }
    }
}

/// Whether a name is this plugin's own: its id, a colon, and something after it.
pub(super) fn namespaced_with(name: &str, plugin: &str) -> bool {
    name.split_once(':')
        .is_some_and(|(prefix, rest)| prefix == plugin && !rest.is_empty())
}

/// A set of names as a refusal lists them: alphabetical, comma-separated.
///
/// Sorted rather than in declaration order, because a list a person is expected to
/// look their own mistake up in is a list they read rather than a list that was
/// convenient to produce.
pub(super) fn listed<T: AsRef<str>>(names: impl Iterator<Item = T>) -> String {
    let sorted: BTreeSet<String> = names.map(|name| name.as_ref().to_owned()).collect();
    sorted.into_iter().collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests;
