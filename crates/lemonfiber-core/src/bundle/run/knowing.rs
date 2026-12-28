//! What lemonfiber knows a household by, read so that a bundle can leave it out.
//!
//! Read from what is kept on this machine, and from the stack's own media server for its
//! members, asked once and not waited for past [`ANSWERS_WITHIN`]. What cannot be read is
//! named by its kind and stops nothing. Nothing outside this machine is asked.

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::time::Duration;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::bundle::names::{Kind, Names};
use crate::config::paths::Paths;
use crate::journal::Kind as Changed;
use crate::{collected, device_keys, household, keys, notify, push};

/// How long the media server is given to say who its members are.
pub(crate) const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// Why nobody was named where the stack's own description cannot be read.
const UNREADABLE: &str = "the stack could not be read, so its media server was not asked who its \
                          members are, and their names can still be in it";

/// Why nobody was named where the media server did not answer.
const SILENT: &str = "the media server did not say who its members are, so their names can still \
                      be in it. Ask again once it is running";

/// Why nobody was named where no media server can be asked.
const UNASKABLE: &str = "no media server could be asked who its members are, so their names can \
                         still be in it";

/// What nobody is found by: this machine as it names itself to itself.
const HERE: &str = "localhost";

/// Every value a household is known by, and the kinds that could not all be read.
#[derive(Debug, Default)]
pub(crate) struct Known {
    values: Vec<(Kind, String)>,
    ours: Vec<String>,
    unread: BTreeSet<Kind>,
    /// Why the media server named no member, where it did not.
    unasked: Option<String>,
}

impl Known {
    /// The names to replace.
    pub(crate) fn names(&self) -> Names {
        Names::of(&self.values, &self.ours)
    }

    /// Why no member was named, and each kind that could not all be read, as a first page
    /// says it.
    pub(crate) fn unread(&self) -> impl Iterator<Item = String> + '_ {
        self.unasked
            .clone()
            .into_iter()
            .chain(self.unread.iter().map(|kind| {
                format!(
                    "not all {} could be read, so some may not have been replaced",
                    kind.every()
                )
            }))
    }

    /// Take in the values of `kinds` a record holds, or that it could not be `read`.
    fn take(&mut self, kinds: &[Kind], read: Option<Vec<(Kind, String)>>) {
        match read {
            Some(values) => self.values.extend(values),
            None => self.unread.extend(kinds),
        }
    }
}

/// What this machine and its media server know the household by.
pub(crate) async fn known(ctx: &Ctx) -> Known {
    let mut known = Known::default();
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    known.ours = ours(ctx, manifest.as_ref());
    match members(ctx, manifest.as_ref()).await {
        Ok(members) => known.values.extend(members),
        Err(why) => known.unasked = Some(why),
    }
    known.take(&[Kind::Address], Some(addresses(ctx).await));
    known.take(&[Kind::Address], bound(ctx));
    for titles in [
        crate::automations::playback::titles(ctx),
        crate::automations::planned_titles(ctx),
    ] {
        let titles = titles.ok().map(|titles| each(Kind::Title, titles));
        known.take(&[Kind::Title], titles);
    }
    if let Some(paths) = crate::app::targets::layout(ctx) {
        recorded(&mut known, &paths);
    }
    known
}

/// Take in what each record beside the configuration holds.
fn recorded(known: &mut Known, paths: &Paths) {
    known.take(&[Kind::Title], asked_for(paths));
    known.take(&[Kind::Member, Kind::Title], asked_as_owner(paths));
    known.take(&[Kind::Device], let_in(paths));
    known.take(&[Kind::Device], to_be_woken(paths));
    known.take(&[Kind::Member, Kind::Device], minted(paths));
    known.take(&[Kind::Endpoint], delivered_to(paths));
    known.take(&[Kind::Member, Kind::Device, Kind::Title], changed(paths));
}

/// The words that are lemonfiber's own and its services', which name nobody.
fn ours(ctx: &Ctx, manifest: Option<&Manifest>) -> Vec<String> {
    let installed = crate::app::plugins::read_or_empty(ctx);
    let plugins = installed.installed().iter().flat_map(|plugin| {
        plugin
            .services
            .iter()
            .map(|placed| placed.service.clone())
            .chain([plugin.plugin.clone()])
    });
    manifest
        .into_iter()
        .flat_map(|manifest| &manifest.services)
        .flat_map(|service| [service.id.clone(), service.name.clone()])
        .chain(plugins)
        .chain([crate::PRODUCT.to_owned(), ctx.settings.project.clone()])
        .collect()
}

/// Everybody the media server holds an account for, invited or signed in, or why it named
/// nobody and what the operator can do about it.
async fn members(ctx: &Ctx, manifest: Option<&Manifest>) -> Result<Vec<(Kind, String)>, String> {
    let manifest = manifest.ok_or(UNREADABLE)?;
    let Some(server) = crate::app::targets::hosted(ctx, manifest) else {
        return Err(unaskable(ctx, manifest).await);
    };
    let asked = async {
        let identity = server.identifying(ctx).await?;
        let household = identity.household().await;
        household.ok()
    };
    let members = tokio::time::timeout(ANSWERS_WITHIN, asked).await;
    let members = members.ok().flatten().ok_or(SILENT)?;
    let names = members.into_iter().map(|member| member.name);
    Ok(each(Kind::Member, names))
}

/// Why the media server cannot be asked who its members are, and the update that has it
/// asked where one is on offer.
async fn unaskable(ctx: &Ctx, manifest: &Manifest) -> String {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let server = fillers
        .filling(source::CAPABILITY)
        .map(|(server, _)| server);
    let offered = crate::app::plugins::moving_in::on_offer(ctx, manifest).await;
    server
        .filter(|server| offered.iter().any(|one| one.service == server.id))
        .map_or_else(
            || UNASKABLE.to_owned(),
            |server| {
                format!(
                    "{} cannot be asked who its members are until it runs as a plugin, so their \
                     names can still be in it. Running lemonfiber update stack moves it",
                    server.name
                )
            },
        )
}

/// Where the household reaches this machine: its address and domain, where the services tell
/// it what happened, and the name it has.
async fn addresses(ctx: &Ctx) -> Vec<(Kind, String)> {
    let (host, domain) = crate::settings::household_place(ctx);
    let events = ctx.settings.events_address.as_deref();
    let events = events
        .and_then(|address| url::Url::parse(address).ok())
        .and_then(|address| address.host_str().map(str::to_owned));
    let name = ctx.site.name().await;
    let short = name
        .as_deref()
        .and_then(|name| name.split_once('.'))
        .map(|(short, _)| short.to_owned());
    let found = [host, domain, events, name, short];
    each(
        Kind::Address,
        found.into_iter().flatten().filter(|one| elsewhere(one)),
    )
}

/// The interface the household's services are published on.
fn bound(ctx: &Ctx) -> Option<Vec<(Kind, String)>> {
    let Some(file) = ctx.settings.env_file.as_deref() else {
        return Some(Vec::new());
    };
    let recorded = crate::config::store::read(file).ok()?;
    let bound = recorded.get(crate::config::LAN_BIND_KEY);
    let bound = bound.map(str::to_owned).filter(|one| elsewhere(one));
    Some(each(Kind::Address, bound))
}

/// Whether `address` says anything of this machine: neither its own loopback nor every
/// address it has.
fn elsewhere(address: &str) -> bool {
    let address = address.trim();
    let here = address
        .parse::<IpAddr>()
        .is_ok_and(|one| one.is_loopback() || one.is_unspecified());
    !here && !address.eq_ignore_ascii_case(HERE)
}

/// What was asked for of music and books, and who made it.
fn asked_for(paths: &Paths) -> Option<Vec<(Kind, String)>> {
    let kept = collected::store::kept(&paths.asks()).ok()?;
    let titles = kept
        .asks
        .into_iter()
        .flat_map(|ask| [Some(ask.name), ask.by])
        .flatten();
    Some(each(Kind::Title, titles))
}

/// Whoever a request was filed for as the request service's owner, and what each kept ask
/// is for.
fn asked_as_owner(paths: &Paths) -> Option<Vec<(Kind, String)>> {
    let kept = household::run::as_owner::read(&paths.asked_as_owner()).ok()?;
    let mut held: Vec<(Kind, String)> = Vec::new();
    for request in kept.requests {
        held.push((Kind::Member, request.name));
    }
    for ask in kept.waiting {
        held.extend(ask.called.map(|title| (Kind::Title, title)));
        held.extend(ask.askers.into_iter().map(|one| (Kind::Member, one.name)));
    }
    for ask in kept.beside {
        held.extend(ask.called.map(|title| (Kind::Title, title)));
        held.push((Kind::Member, ask.name));
    }
    Some(held)
}

/// Each device let in by a key of its own, removed ones too.
fn let_in(paths: &Paths) -> Option<Vec<(Kind, String)>> {
    let kept: device_keys::Kept = crate::settings::kept::read(&paths.device_keys()).ok()?;
    let names = kept.keys.into_iter().map(|record| record.name);
    Some(each(Kind::Device, names))
}

/// Each phone that asked to be woken.
fn to_be_woken(paths: &Paths) -> Option<Vec<(Kind, String)>> {
    let kept: push::Kept = crate::settings::kept::read(&paths.push_endpoints()).ok()?;
    let names = kept.endpoints.into_iter().map(|one| one.name);
    Some(each(Kind::Device, names))
}

/// Each program a key was minted for, and the member it answers as.
fn minted(paths: &Paths) -> Option<Vec<(Kind, String)>> {
    let kept = keys::Kept::at(&paths.keys()).ok()?;
    let mut held = Vec::new();
    for record in kept.keys {
        held.push((Kind::Device, record.name));
        if let keys::Scope::Member { name, .. } = record.scope {
            held.push((Kind::Member, name));
        }
    }
    Some(held)
}

/// Each back-end alerts are delivered to, by every name it goes by.
fn delivered_to(paths: &Paths) -> Option<Vec<(Kind, String)>> {
    let kept = notify::backends::kept(&paths.notify_backends()).ok()?;
    let names = kept
        .backends
        .into_iter()
        .flat_map(|one| [Some(one.id), one.topic, one.members])
        .flatten();
    Some(each(Kind::Endpoint, names))
}

/// Who and what the journal of changes names.
fn changed(paths: &Paths) -> Option<Vec<(Kind, String)>> {
    let journal = crate::app::recover::journal_at(&paths.journal()).ok()?;
    let named = journal
        .changes()
        .iter()
        .filter_map(|change| match &change.kind {
            Changed::Cleaned { name, .. } => Some((Kind::Title, name.clone())),
            Changed::DeviceApproved { member } => Some((Kind::Member, member.clone())),
            Changed::DeviceKeyRegistered { name, .. }
            | Changed::PushEndpointRegistered { name }
            | Changed::KeyMinted { name, .. } => Some((Kind::Device, name.clone())),
            _ => None,
        });
    Some(named.collect())
}

/// Each of `values` as one of `kind`.
fn each(kind: Kind, values: impl IntoIterator<Item = String>) -> Vec<(Kind, String)> {
    values.into_iter().map(|value| (kind, value)).collect()
}

#[cfg(test)]
mod tests;
