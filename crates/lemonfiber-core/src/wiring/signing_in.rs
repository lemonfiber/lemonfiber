//! Whether the household can sign in to its request service through the media server that
//! fills `identity.source`, as the request service's manifest says.
//!
//! The wiring itself does not ask this: what else asks for the media server, an invitation
//! first, goes on reaching the one chosen. It is said where the household chooses, and
//! wherever what nothing fills is listed.

use lemonfiber_contract::capabilities::{identity::source, request::intake};
use lemonfiber_manifest::container::Apis;

use super::{filled, Fillers, Instead, Reaches, Unfilled, Wired};
use crate::plugin::{Installed, Placed};

/// The service filling `request.intake` in `wired`, with the plugin it is of; nothing where
/// it is contested, unfilled or no plugin's.
fn requests<'a>(
    installed: &'a [Installed],
    wired: &[Wired],
) -> Option<(&'a Installed, &'a Placed)> {
    let filling = filled(wired, installed);
    let [service] = filling.get(intake::CAPABILITY)?.as_slice() else {
        return None;
    };
    placed(installed, service)
}

/// The service `service`, with the plugin it is of.
fn placed<'a>(installed: &'a [Installed], service: &str) -> Option<(&'a Installed, &'a Placed)> {
    installed.iter().find_map(|one| {
        one.services
            .iter()
            .find(|placed| placed.service == service)
            .map(|placed| (one, placed))
    })
}

/// Whether `by` is the request service `filler` of `plugin`: itself, or the upstream it
/// fronts.
fn is(plugin: &Installed, filler: &Placed, by: &str) -> bool {
    filler.service == by
        || plugin
            .upstream_of(filler)
            .is_some_and(|upstream| upstream.service == by)
}

/// The API `filler` of `plugin` answers in, where it is an adapter the one its upstream does.
fn native<'a>(plugin: &'a Installed, filler: &'a Placed) -> Option<&'a str> {
    plugin.upstream_of(filler)?.native.as_deref()
}

/// The request service's own ask for the media server, where the one it reaches is none it
/// signs a household in through: as unfilled, with each other choice that would fit but
/// `replaced`, the service the choice at hand takes the place of.
pub(super) fn parted(
    installed: &[Installed],
    wired: &[Wired],
    replaced: Option<&str>,
) -> Option<Unfilled> {
    let (plugin, filler) = requests(installed, wired)?;
    let through = filler.signs_in_through.as_ref()?;
    let (by, server) = wired.iter().find_map(|one| match &one.reaches {
        Reaches::Asked {
            capability,
            services,
            ..
        } if capability == source::CAPABILITY && is(plugin, filler, &one.by) => {
            Some((one.by.as_str(), services.as_slice()))
        }
        _ => None,
    })?;
    let [server] = server else {
        return None;
    };
    let (serving, server) = placed(installed, server)?;
    let answers = native(serving, server)?;
    if through.iter().any(|one| one == answers) {
        return None;
    }
    Some(Unfilled {
        by: by.to_owned(),
        capability: source::CAPABILITY.to_owned(),
        native: Some(Apis::of(through)),
        files: None,
        media_types: Vec::new(),
        instead: Some(fitting(installed, (through, answers), replaced)),
    })
}

impl Fillers {
    /// The request service's ask for the media server, where none it signs the household in
    /// through fills it and lemonfiber wires that service.
    pub(crate) fn unsigned(&self) -> Option<&Unfilled> {
        self.unsigned.as_ref().filter(|one| {
            self.asks()
                .iter()
                .any(|ask| ask.by == one.by && ask.capability == one.capability)
        })
    }
}

/// Each request service that signs a household in through `answers`, and each media server
/// answering in one of `through`, but `replaced`.
fn fitting(
    installed: &[Installed],
    (through, answers): (&[String], &str),
    replaced: Option<&str>,
) -> Vec<Instead> {
    let provides =
        |one: &Placed, capability: &str| one.provides.iter().any(|provided| provided == capability);
    let all = || {
        installed
            .iter()
            .flat_map(|plugin| plugin.services.iter().map(move |one| (plugin, one)))
            .filter(|(_, one)| Some(one.service.as_str()) != replaced)
    };
    let choice = |capability: &str, one: &Placed| Instead {
        capability: capability.to_owned(),
        service: one.service.clone(),
    };
    all()
        .filter(|(_, one)| {
            provides(one, intake::CAPABILITY)
                && one
                    .signs_in_through
                    .iter()
                    .flatten()
                    .any(|named| named == answers)
        })
        .map(|(_, one)| choice(intake::CAPABILITY, one))
        .chain(
            all()
                .filter(|(plugin, one)| {
                    provides(one, source::CAPABILITY)
                        && native(plugin, one)
                            .is_some_and(|api| through.iter().any(|named| named == api))
                })
                .map(|(_, one)| choice(source::CAPABILITY, one)),
        )
        .collect()
}

/// The request service in `wired` that does not say which media servers it signs a household
/// in through, by the name its plugin gives it.
pub(super) fn unknown(installed: &[Installed], wired: &[Wired]) -> Option<String> {
    let (plugin, filler) = requests(installed, wired)?;
    filler
        .signs_in_through
        .is_none()
        .then(|| plugin.upstream_of(filler).unwrap_or(filler).name.clone())
}

/// Whether the request service in `wired` is in a form of `running`, or nothing is said to
/// run at all.
pub(super) fn in_use(installed: &[Installed], wired: &[Wired], running: &[String]) -> bool {
    running.is_empty()
        || requests(installed, wired)
            .is_some_and(|(plugin, _)| plugin.forms.iter().any(|form| running.contains(form)))
}

#[cfg(test)]
mod tests;
