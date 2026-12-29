//! The panel list the core applies to the dashboard: an entry for every service with a
//! port, under its group, and the page's widgets.

use std::collections::BTreeSet;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::proxy::front;
use lemonfiber_contract::capabilities::stream::guard;
use lemonfiber_manifest::container::is_icon;
use lemonfiber_manifest::{Bind, HealthKind, Service};
use lemonfiber_ports::service::{Entry, Group, PageWidget, Panels};

use crate::door::Place;
use crate::plugin::{picture, Installed, Placed, Reached};
use crate::wiring::{Filler, Fillers};

/// The group a household service is listed under where its wiring named none.
const HOUSEHOLD_GROUP: &str = "Library";

/// The group an operator surface is listed under where its wiring named none.
const OPERATOR_GROUP: &str = "Automation";

/// One service as its entry is made, whichever declares it.
struct Listing<'a> {
    /// The id it runs under.
    id: &'a str,
    /// What it is called.
    name: &'a str,
    /// The group its wiring named.
    group: Option<&'a str>,
    /// The line beside it.
    description: &'a str,
    /// The icon its wiring named, whatever it is.
    named: Option<&'a str>,
    /// Whether its wiring hid it.
    hidden: bool,
    /// The port this machine publishes it on.
    port: Option<u16>,
    /// Whether the household reaches it.
    household: bool,
    /// The label the household reaches it at through the stack's proxy alone, where its
    /// port is published on this machine and nowhere else, or nowhere, as for a service
    /// declaring egress.
    proxied: Option<&'a str>,
    /// The port the stack's proxy publishes on the household network in its place, where
    /// it declares egress.
    lan: Option<u16>,
    /// The path it answers over HTTP to say it is up.
    health: Option<&'a str>,
}

impl<'a> Listing<'a> {
    /// One of the stack's own services.
    fn stack(service: &'a Service) -> Self {
        let dashboard = &service.dashboard;
        Self {
            id: &service.id,
            name: &service.name,
            group: dashboard.group.as_deref(),
            description: dashboard
                .description
                .as_deref()
                .unwrap_or(&service.describes),
            named: dashboard.icon.as_deref(),
            hidden: dashboard.hidden,
            port: service.port.filter(|_| service.egress.is_none()),
            household: service.bind == Some(Bind::Lan),
            proxied: service
                .egress
                .as_ref()
                .and(lemonfiber_plugin::refusing::shipped_label(&service.id)),
            lan: crate::plugin::stack_lan(service),
            health: service
                .health
                .as_ref()
                .filter(|health| health.kind == HealthKind::Http)
                .and_then(|health| health.path.as_deref()),
        }
    }

    /// One of an installed plugin's services.
    fn placed(placed: &'a Placed) -> Self {
        Self {
            id: &placed.service,
            name: placed.called(),
            group: placed.reached.as_ref().and_then(Reached::group),
            description: &placed.description,
            named: placed.icon.as_deref(),
            hidden: placed.hidden,
            port: placed.published(),
            household: matches!(
                placed.reached,
                Some(Reached::Household { .. } | Reached::Proxied { .. })
            ),
            proxied: match &placed.reached {
                Some(Reached::Proxied { hostname, .. }) => Some(hostname),
                Some(Reached::Household { hostname, .. }) if placed.egressed() => Some(hostname),
                _ => None,
            },
            lan: placed.lan(),
            health: placed.health.as_deref(),
        }
    }

    /// Whether the page lists no entry of its own for it: its wiring hid it, or it is the
    /// guard of `guarded`, which the media server's entry links to.
    fn unlisted(&self, guarded: Option<(&str, &Self)>) -> bool {
        self.hidden || guarded.is_some_and(|(_, guard)| guard.id == self.id)
    }

    /// The service its entry links to: the guard of `guarded` for the media server it stands
    /// in front of, and itself for any other.
    fn linked<'b>(&'b self, guarded: Option<(&str, &'b Self)>) -> &'b Self {
        match guarded {
            Some((media, guard)) if media == self.id => guard,
            _ => self,
        }
    }

    /// Whether a browser has somewhere to go for it: a port this machine publishes, or its
    /// name at the stack's proxy.
    const fn opened(&self) -> bool {
        self.port.is_some() || self.proxied.is_some()
    }

    /// The icon its entry names: the picture chosen among those `held` where the dashboard
    /// was given pictures, and otherwise the one its wiring named from the dashboard's own
    /// set, or its id's.
    ///
    /// Never an address, whatever was named: a stack's manifest is read here without being
    /// checked, so what is not an icon's name is dropped here rather than trusted to have
    /// been refused.
    fn shown(&self, held: Option<Held<'_>>) -> String {
        held.map_or_else(
            || {
                self.named
                    .filter(|named| is_icon(named))
                    .map_or_else(|| format!("{}.png", self.id), str::to_owned)
            },
            |held| picture::chosen(self.id, self.named, held),
        )
    }
}

/// Whether the dashboard was given a picture of this name.
pub(crate) type Held<'h> = &'h dyn Fn(&str) -> bool;

/// The panel list for the stack's `services` and every `installed` plugin's, linked from
/// `place`, with the search box sending to `search` and each entry's icon among the pictures
/// `held`, where the dashboard was given any, but no entry for one of `unopened`, which the
/// household cannot reach yet.
///
/// The stack's services first, in the order it declares them, then each plugin's; a stack
/// service an installed plugin's service has taken the place of is the plugin's. Groups
/// come in the order they first appear.
pub(crate) fn panels(
    services: &[Service],
    installed: &[Installed],
    fillers: &Fillers,
    place: &Place<'_>,
    search: &str,
    held: Option<Held<'_>>,
    unopened: &BTreeSet<String>,
) -> Panels {
    let listings = listings(services, installed);
    let guarded = guarded(fillers, &listings);
    let proxy = fillers.filling(front::CAPABILITY).is_some();
    let mut groups: Vec<Group> = Vec::new();
    let mut hosts: BTreeSet<String> = BTreeSet::new();
    for listing in &listings {
        if listing.unlisted(guarded) {
            continue;
        }
        let reached = listing.linked(guarded);
        if unopened.contains(reached.id) {
            continue;
        }
        let Some(link) = link(place, reached, proxy) else {
            continue;
        };
        let checked = checked(fillers.service(listing.id), listing.health);
        if let Some((_, host)) = checked {
            hosts.insert(host.to_owned());
        }
        let entry = Entry {
            name: listing.name.to_owned(),
            icon: listing.shown(held),
            link,
            description: listing.description.to_owned(),
            check: checked.map(|(check, _)| check),
            widget: None,
        };
        let group = listing.group.unwrap_or(if reached.household {
            HOUSEHOLD_GROUP
        } else {
            OPERATOR_GROUP
        });
        match groups.iter_mut().find(|one| one.name == group) {
            Some(one) => one.entries.push(entry),
            None => groups.push(Group {
                name: group.to_owned(),
                entries: vec![entry],
            }),
        }
    }
    Panels {
        groups,
        widgets: vec![
            PageWidget::Resources,
            PageWidget::Search {
                url: search.to_owned(),
            },
        ],
        hosts: hosts.into_iter().collect(),
    }
}

/// Every service of the stack's `services` and of every `installed` plugin's whose entry in
/// [`panels`] is given a check, by id: each the dashboard asks whether it is up.
pub(crate) fn checked_by_the_page(
    services: &[Service],
    installed: &[Installed],
    fillers: &Fillers,
) -> Vec<String> {
    let listings = listings(services, installed);
    let guarded = guarded(fillers, &listings);
    listings
        .iter()
        .filter(|listing| !listing.unlisted(guarded) && listing.linked(guarded).opened())
        .filter(|listing| checked(fillers.service(listing.id), listing.health).is_some())
        .map(|listing| listing.id.to_owned())
        .collect()
}

/// The stack's `services` in the order it declares them, then every `installed` plugin's; a
/// stack service an installed plugin's service has taken the place of is the plugin's.
fn listings<'a>(services: &'a [Service], installed: &'a [Installed]) -> Vec<Listing<'a>> {
    let placed: Vec<&Placed> = installed.iter().flat_map(|one| &one.services).collect();
    services
        .iter()
        .filter(|service| !placed.iter().any(|one| one.service == service.id))
        .map(Listing::stack)
        .chain(placed.iter().map(|one| Listing::placed(one)))
        .collect()
}

/// The media server's id and the listing of the guard the household reaches it through,
/// where a guard runs in front of it.
fn guarded<'b, 'a>(
    fillers: &Fillers,
    listings: &'b [Listing<'a>],
) -> Option<(&'b str, &'b Listing<'a>)> {
    let (served, _) = fillers.filling(serve::CAPABILITY)?;
    let media = fillers.fronted_by(served).unwrap_or(served);
    let (guarding, _) = fillers.filling(guard::CAPABILITY)?;
    let media = listings.iter().find(|one| one.id == media.id)?;
    let guard = listings.iter().find(|one| one.id == guarding.id)?;
    Some((media.id, guard))
}

/// Where a browser goes for `listing`: through the stack's proxy for a proxied service,
/// by its name or, where the stack runs a `proxy`, at the port it publishes for it, the
/// address the household is handed for another household service, and this machine on its
/// port for an operator surface or where neither can be worked out; nothing where it is
/// published nowhere and nothing reaches it.
fn link(place: &Place<'_>, listing: &Listing<'_>, proxy: bool) -> Option<String> {
    if let Some(address) = listing
        .proxied
        .and_then(|label| crate::door::through_proxy(label, listing.lan.filter(|_| proxy), place))
    {
        return Some(address.url);
    }
    let port = listing.port?;
    let household = (listing.household && listing.proxied.is_none())
        .then(|| crate::door::address(place.named, place.recorded, place.environment, port))
        .flatten();
    Some(household.map_or_else(
        || format!("http://{}:{port}", crate::door::ONLY_HERE),
        |address| address.url,
    ))
}

/// Where the dashboard asks whether a service is up, with the host it asks: its health
/// path, at the address the stack's network reaches it on.
fn checked<'f>(filler: Option<&'f Filler>, health: Option<&str>) -> Option<(String, &'f str)> {
    let address = filler?.address.as_ref()?;
    health.map(|path| (format!("{}{path}", address.url()), address.host.as_str()))
}

#[cfg(test)]
mod tests;
