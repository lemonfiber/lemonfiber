//! The settings a manifest names to open a service a way out of the machine, and what
//! each says it opens.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::draws_nothing;
use lemonfiber_manifest::container::egressed::{Egress, FIELD};

use crate::egress::{CLOSED, OPEN};
use crate::model::Choosable;

/// What a reader names in place of a variable where the setting opens hosts to its service.
pub(crate) const READ_AS: &str = FIELD;

/// What a setting opens to one service: a feature and the hosts reached for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Opening {
    /// The service.
    pub(crate) service: String,
    /// The feature, as the manifest names it.
    feature: String,
    /// The hosts it opens.
    hosts: Vec<String>,
    /// The other settings that have to be on too.
    beside: Vec<String>,
}

/// Each setting a manifest names to open something to `service`, with what it opens: every
/// one its `egress` names.
pub(crate) fn openings(service: &str, egress: Option<&Egress>) -> Vec<(String, Opening)> {
    egress
        .into_iter()
        .flat_map(|egress| &egress.opens)
        .flat_map(|opens| {
            opens.settings.iter().map(move |setting| {
                (
                    setting.clone(),
                    Opening {
                        service: service.to_owned(),
                        feature: opens.name.chars().filter(|one| drawn(*one)).collect(),
                        hosts: opens.hosts.iter().map(|one| one.host.clone()).collect(),
                        beside: opens
                            .settings
                            .iter()
                            .filter(|other| *other != setting)
                            .cloned()
                            .collect(),
                    },
                )
            })
        })
        .collect()
}

/// Whether every surface shows `letter` as it is.
fn drawn(letter: char) -> bool {
    !letter.is_control() && !draws_nothing(letter)
}

/// What a setting opening `openings` is for.
pub(crate) fn description(openings: &[Opening]) -> String {
    let whether: Vec<String> = openings
        .iter()
        .map(|one| {
            format!(
                "whether {} may reach {} outside this machine, for {}{}",
                one.service,
                every(&one.hosts),
                one.feature,
                one.also()
            )
        })
        .collect();
    format!("Decides {}.", whether.join("; and "))
}

/// The two values a setting opening `openings` takes, with what each means.
pub(crate) fn choices(openings: &[Opening]) -> Vec<Choosable> {
    [OPEN, CLOSED]
        .into_iter()
        .map(|value| Choosable {
            value: value.to_owned(),
            needs: BTreeMap::new(),
            open: true,
            description: Some(meaning(openings, value == OPEN)),
        })
        .collect()
}

/// What a setting opening `openings` comes to, switched on where `on` and off otherwise.
pub(crate) fn meaning(openings: &[Opening], on: bool) -> String {
    openings
        .iter()
        .map(|one| {
            let hosts = every(&one.hosts);
            if on {
                format!(
                    "{} is open{}: {} may reach {hosts} for it.",
                    one.feature,
                    one.also(),
                    one.service
                )
            } else {
                format!(
                    "{} is closed: {} may not reach {hosts} for it.",
                    one.feature, one.service
                )
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

impl Opening {
    /// The other settings it takes, as a clause; nothing where it takes none.
    fn also(&self) -> String {
        match self.beside.as_slice() {
            [] => String::new(),
            [one] => format!(" while {one} is on too"),
            several => format!(" while {} are on too", every(several)),
        }
    }
}

/// `names` as one phrase.
fn every(names: &[String]) -> String {
    match names {
        [before @ .., last] if !before.is_empty() => {
            format!("{} and {last}", before.join(", "))
        }
        _ => names.concat(),
    }
}
