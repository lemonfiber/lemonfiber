//! What lemonfiber knows a household by, read so that a bundle can leave it out.
//!
//! Read from what is kept on this machine, and from the stack's own media server for its
//! members, asked once and not waited for past [`ANSWERS_WITHIN`]. What cannot be read is
//! named by its kind and stops nothing. Nothing outside this machine is asked.

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::path::Path;
use std::time::Duration;

use lemonfiber_contract::capabilities::identity::source;
use lemonfiber_manifest::Manifest;

use crate::app::Ctx;
use crate::bundle::names::{Kind, Names};
use crate::config::paths::Paths;
use crate::config::NAS_HOST_KEY;
use crate::journal::Kind as Changed;
use crate::ports::docker::Target;
use crate::{collected, device_keys, household, keys, notify, push};

/// How long the media server is given to say who its members are.
pub(crate) const ANSWERS_WITHIN: Duration = Duration::from_secs(5);

/// Why nobody was named where the stack's own description cannot be read.
const UNREADABLE: &str = "the stack could not be read, so its media server was not asked who its \
                          members are, and their names can still be in it";

/// Why nobody was named where the media server did not answer in time or could not be asked.
const SILENT: &str = "the media server did not say who its members are, so their names can still \
                      be in it. Ask again once it is running";

/// Why no record was read where nothing says where they are kept.
const NOWHERE: &str = "nothing says where lemonfiber keeps its records";

/// Why the name of this machine was not left out.
const UNNAMED: &str = "this machine did not say what it is called, so its name can still be in it";

/// Why nobody was named where no media server can be asked.
const UNASKABLE: &str = "no media server could be asked who its members are, so their names can \
                         still be in it";

/// What nobody is found by: this machine as it names itself to itself.
const HERE: &str = "localhost";

/// What a record holds, or why it could not be read.
type Held = Result<Vec<(Kind, String)>, String>;

/// Every value a household is known by, and what could not be read of them.
#[derive(Debug, Default)]
pub(crate) struct Known {
    values: Vec<(Kind, String)>,
    /// What lemonfiber and its services are called.
    services: Vec<String>,
    /// Every name of the services, the settings, the checks and the platform, which is no
    /// household's.
    ours: Vec<String>,
    /// What could not be read and why, as a first page says it.
    unread: BTreeSet<String>,
}

impl Known {
    /// The names to replace.
    pub(crate) fn names(&self) -> Names {
        Names::of(&self.values, &self.ours)
    }

    /// What could not be read and why, as a first page says it.
    pub(crate) fn unread(&self) -> impl Iterator<Item = String> + '_ {
        self.unread.iter().cloned()
    }

    /// Take in the values of `kinds` that `held` them, or say why it could not be read.
    fn take(&mut self, kinds: &[Kind], held: Held) {
        match held {
            Ok(values) => self.values.extend(values),
            Err(why) => {
                let kinds: Vec<&str> = kinds.iter().map(|kind| kind.every()).collect();
                self.unread.insert(format!(
                    "{why}, so not all {} could be read and some may not have been replaced",
                    kinds.join(" and ")
                ));
            }
        }
    }
}

/// What this machine and its media server know the household by, where `titles` are what the
/// checks that were run are called.
pub(crate) async fn known(ctx: &Ctx, titles: Vec<String>) -> Known {
    let mut known = Known::default();
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    known.services = ours(ctx, manifest.as_ref());
    known.ours = [
        known.services.clone(),
        titles,
        named_here(),
        platforms(ctx).await,
    ]
    .concat();
    match members(ctx, manifest.as_ref()).await {
        Ok(members) => known.values.extend(members),
        Err(why) => {
            known.unread.insert(why);
        }
    }
    match ctx.site.name().await {
        Some(name) => known.values.extend(called(name)),
        None => {
            known.unread.insert(UNNAMED.to_owned());
        }
    }
    known.take(&[Kind::Address], addresses(ctx));
    known.take(&[Kind::Address], filed(ctx));
    known.values.extend(engine(&ctx.settings.docker));
    for titles in [
        crate::automations::playback::titles(ctx),
        crate::automations::planned_titles(ctx),
    ] {
        known.take(
            &[Kind::Title],
            titles.map(titled).map_err(|why| why.summary),
        );
    }
    let healed = crate::app::healing::kept::read(ctx);
    known.take(
        &[Kind::Title],
        healed.map(healing).map_err(|why| why.summary),
    );
    let watched = crate::app::watcher::kept::read(ctx);
    known.take(
        &[Kind::Address],
        watched.map(watching).map_err(|why| why.summary),
    );
    let paths = crate::app::targets::layout(ctx);
    known.values.extend(at_home(ctx, paths.as_ref()));
    recorded(&mut known, paths.as_ref());
    known
}

/// One record beside the configuration: the kinds it holds, and how it is read.
type Record = (&'static [Kind], fn(&Paths) -> Held);

/// Every record beside the configuration that names are read from by its place.
const RECORDS: [Record; 7] = [
    (&[Kind::Title], asked_for),
    (&[Kind::Member, Kind::Title], asked_as_owner),
    (&[Kind::Device], let_in),
    (&[Kind::Device], to_be_woken),
    (&[Kind::Member, Kind::Device], minted),
    (&[Kind::Endpoint], delivered_to),
    (&[Kind::Member, Kind::Device, Kind::Title], changed),
];

/// Take in what each record beside the configuration holds, or that nothing says where
/// they are.
fn recorded(known: &mut Known, paths: Option<&Paths>) {
    let Some(paths) = paths else {
        let every = [
            Kind::Member,
            Kind::Device,
            Kind::Endpoint,
            Kind::Address,
            Kind::Title,
        ];
        known.take(&every, Err(NOWHERE.to_owned()));
        return;
    };
    for (kinds, read) in RECORDS {
        known.take(kinds, read(paths));
    }
    let alerted = alerted_at(paths, &known.services);
    known.take(&[Kind::Address], alerted);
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

/// What lemonfiber calls its settings and its checks.
fn named_here() -> Vec<String> {
    let settings = crate::config::SETTINGS.iter().copied();
    let shown = crate::config::display::SHOWN.iter().map(|(key, _)| *key);
    let checks = crate::doctor::BUNDLED_CHECKS.iter().copied();
    let ground = crate::doctor::environment::TITLES;
    let names = settings.chain(shown).chain(checks).chain(ground);
    names.map(str::to_owned).collect()
}

/// The titles in `findings` of lemonfiber's own checks. One of a check there are several of is
/// left out, since it names an account, a series or a service.
pub(crate) fn checks_of(findings: &[crate::doctor::Finding]) -> Vec<String> {
    let own = findings
        .iter()
        .filter(|found| crate::doctor::BUNDLED_CHECKS.contains(&found.check.as_str()));
    own.map(|found| found.title.clone()).collect()
}

/// Where a Linux machine says which system it runs, and the fields that name it.
const RELEASE: (&str, [&str; 3]) = ("/etc/os-release", ["NAME=", "ID=", "ID_LIKE="]);

/// Where a Unix machine lists its accounts, and below which number they are the system's own.
const ACCOUNTS: (&str, u32) = ("/etc/passwd", 100);

/// What this machine's system calls itself and its own accounts.
async fn platforms(ctx: &Ctx) -> Vec<String> {
    let (release, fields) = RELEASE;
    let (accounts, people) = ACCOUNTS;
    let files = &ctx.seams.filesystem;
    let release = files.read(Path::new(release)).await.unwrap_or_default();
    let accounts = files.read(Path::new(accounts)).await.unwrap_or_default();
    let systems = release.lines().filter_map(|line| {
        let named = fields.iter().find_map(|field| line.strip_prefix(field));
        named.map(str::to_owned)
    });
    let own = accounts.lines().filter_map(|line| {
        let mut parts = line.split(':');
        let name = parts.next()?;
        let number: u32 = parts.nth(1)?.parse().ok()?;
        (number < people).then(|| name.to_owned())
    });
    systems.chain(own).collect()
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
        Some(identity.household().await)
    };
    let answered = tokio::time::timeout(ANSWERS_WITHIN, asked).await;
    let members = answered.ok().flatten().ok_or(SILENT)?.map_err(|why| {
        format!(
            "the media server would not say who its members are ({why}), so their names can still \
             be in it"
        )
    })?;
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

/// What this machine calls itself, whole and up to its first dot.
fn called(name: String) -> Vec<(Kind, String)> {
    let short = name.split_once('.').map(|(short, _)| short.to_owned());
    let names = [Some(name), short].into_iter().flatten();
    each(Kind::Address, names.filter(|one| elsewhere(one)))
}

/// Where the household reaches this machine, its address and domain, where the services tell
/// it what happened, and the machine its data is kept on.
fn addresses(ctx: &Ctx) -> Held {
    crate::settings::Stores::read(ctx).map_err(|why| why.to_string())?;
    let (host, domain) = crate::settings::household_place(ctx);
    let events = ctx.settings.events_address.as_deref().and_then(host_of);
    let kept = ctx
        .settings
        .nfs
        .as_ref()
        .map(|export| export.server.clone());
    let found = [host, domain, events, kept].into_iter().flatten();
    Ok(each(Kind::Address, found.filter(|one| elsewhere(one))))
}

/// The host `address` names, where it is an address.
fn host_of(address: &str) -> Option<String> {
    let address = url::Url::parse(address).ok()?;
    let host = address.host_str()?;
    Some(host.trim_matches(['[', ']']).to_owned())
}

/// The host of `endpoint`, which may be written with no scheme, as an engine's is.
fn endpoint_host(endpoint: &str) -> Option<String> {
    let after = endpoint
        .split_once("://")
        .map_or(endpoint, |(_, after)| after);
    let authority = after.split(['/', '?', '#']).next()?;
    let on = authority.rsplit('@').next()?;
    let host = match on.strip_prefix('[') {
        Some(bracketed) => bracketed.split(']').next()?,
        None => on.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_owned())
}

/// The machine whose engine is used and the context that names it, where it is not this one.
fn engine(target: &Target) -> Vec<(Kind, String)> {
    if !target.is_remote() {
        return Vec::new();
    }
    let host = target.endpoint().and_then(endpoint_host);
    let context = target.context().map(str::to_owned);
    let names = [host, context].into_iter().flatten();
    each(Kind::Address, names.filter(|one| elsewhere(one)))
}

/// The interface the household's services are published on and the machine its data is kept
/// on, as the settings file names them.
fn filed(ctx: &Ctx) -> Held {
    let Some(file) = ctx.settings.env_file.as_deref() else {
        return Ok(Vec::new());
    };
    let recorded = crate::config::store::read(file).map_err(|why| why.to_string())?;
    let written = [
        recorded.get(crate::config::LAN_BIND_KEY).map(str::to_owned),
        recorded.get(NAS_HOST_KEY).map(str::to_owned),
        recorded.get(crate::config::DATA_ROOT_KEY).and_then(host_of),
    ];
    let hosts = written.into_iter().flatten();
    Ok(each(Kind::Address, hosts.filter(|one| elsewhere(one))))
}

/// Whoever's home directory lemonfiber or its files are in, as the path names them.
fn at_home(ctx: &Ctx, paths: Option<&Paths>) -> Vec<(Kind, String)> {
    let settings = &ctx.settings;
    let places = [
        settings.env_file.as_deref(),
        settings.stack_dir.as_deref(),
        settings.data_root.as_deref(),
        paths.map(Paths::config_dir),
        paths.map(Paths::data_dir),
    ];
    let places = places.into_iter().flatten();
    let socket = settings.docker.endpoint().map(str::to_owned);
    let names = places
        .map(|place| place.display().to_string())
        .chain(socket)
        .filter_map(|place| crate::bundle::names::housed(&place));
    each(Kind::Member, names)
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
fn asked_for(paths: &Paths) -> Held {
    let kept = collected::store::kept(&paths.asks()).map_err(|why| why.to_string())?;
    let titles = kept
        .asks
        .into_iter()
        .flat_map(|ask| [Some(ask.name), ask.by])
        .flatten();
    Ok(each(Kind::Title, titles))
}

/// Whoever a request was filed for as the request service's owner, and what each kept ask
/// is for.
fn asked_as_owner(paths: &Paths) -> Held {
    let kept =
        household::run::as_owner::read(&paths.asked_as_owner()).map_err(|why| why.to_string())?;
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
    Ok(held)
}

/// Each device let in by a key of its own, removed ones too.
fn let_in(paths: &Paths) -> Held {
    let kept: device_keys::Kept =
        crate::settings::kept::read(&paths.device_keys()).map_err(|why| why.to_string())?;
    let names = kept.keys.into_iter().map(|record| record.name);
    Ok(each(Kind::Device, names))
}

/// Each phone that asked to be woken.
fn to_be_woken(paths: &Paths) -> Held {
    let kept: push::Kept =
        crate::settings::kept::read(&paths.push_endpoints()).map_err(|why| why.to_string())?;
    let names = kept.endpoints.into_iter().map(|one| one.name);
    Ok(each(Kind::Device, names))
}

/// Each program a key was minted for, and the member it answers as.
fn minted(paths: &Paths) -> Held {
    let kept = keys::Kept::at(&paths.keys())
        .map_err(|_| format!("the keys at {} do not read as keys", paths.keys().display()))?;
    let mut held = Vec::new();
    for record in kept.keys {
        held.push((Kind::Device, record.name));
        if let keys::Scope::Member { name, .. } = record.scope {
            held.push((Kind::Member, name));
        }
    }
    Ok(held)
}

/// Each back-end alerts are delivered to, by every name it goes by.
fn delivered_to(paths: &Paths) -> Held {
    let kept = notify::backends::kept(&paths.notify_backends()).map_err(|why| why.to_string())?;
    let names = kept
        .backends
        .into_iter()
        .flat_map(|one| [Some(one.id), one.topic, one.members])
        .flatten();
    Ok(each(Kind::Endpoint, names))
}

/// The host of each back-end alerts are delivered to, but for a service of the stack's own,
/// whose name is in `ours`.
fn alerted_at(paths: &Paths, ours: &[String]) -> Held {
    let kept = notify::backends::kept(&paths.notify_backends()).map_err(|why| why.to_string())?;
    let hosts = kept.backends.iter().filter_map(|one| host_of(&one.url));
    let named = |host: &String| {
        ours.iter()
            .any(|service| service.eq_ignore_ascii_case(host))
    };
    let hosts = hosts.filter(|host| elsewhere(host) && !named(host));
    Ok(each(Kind::Address, hosts))
}

/// Who and what the journal of changes names.
fn changed(paths: &Paths) -> Held {
    let journal =
        crate::app::recover::journal_at(&paths.journal()).map_err(|why| why.to_string())?;
    let named = journal
        .changes()
        .iter()
        .filter_map(|change| match &change.kind {
            Changed::Cleaned { name, .. } => Some((Kind::Title, name.clone())),
            Changed::Unqueued { release, .. } => Some((Kind::Title, release.clone())),
            Changed::DeviceApproved { member } => Some((Kind::Member, member.clone())),
            Changed::DeviceKeyRegistered { name, .. }
            | Changed::DeviceKeyRevoked { name }
            | Changed::PushEndpointRegistered { name }
            | Changed::PushEndpointRemoved { name }
            | Changed::KeyMinted { name, .. }
            | Changed::KeyCollected { name, .. }
            | Changed::KeyRevoked { name, .. } => Some((Kind::Device, name.clone())),
            _ => None,
        });
    Ok(named.collect())
}

/// Each of `titles` as one.
fn titled(titles: Vec<String>) -> Vec<(Kind, String)> {
    each(Kind::Title, titles)
}

/// What each download the queue was healed of was for, by its title and its release.
fn healing(kept: crate::app::healing::kept::Kept) -> Vec<(Kind, String)> {
    let latest = kept.latest.into_iter().flat_map(|latest| latest.items);
    let wedged = latest.map(|item| [item.title, Some(item.release)]);
    let runs = kept.runs.into_iter().flat_map(|run| run.items);
    let healed = runs.map(|item| [item.title, Some(item.release)]);
    titled(wedged.chain(healed).flatten().flatten().collect())
}

/// Each address outside the stack a monitor watches or was to watch.
fn watching(kept: crate::app::watcher::kept::Kept) -> Vec<(Kind, String)> {
    let targets = kept.made.into_values().flat_map(|made| {
        let short = made.unconfigured.map(|short| [short.wanted, short.watches]);
        short.into_iter().flatten().chain([made.asked.target])
    });
    let hosts = targets.filter_map(|target| host_of(&target));
    let hosts = hosts.filter(|host| elsewhere(host) && host.contains(['.', ':']));
    each(Kind::Address, hosts)
}

/// Each of `values` as one of `kind`.
fn each(kind: Kind, values: impl IntoIterator<Item = String>) -> Vec<(Kind, String)> {
    values.into_iter().map(|value| (kind, value)).collect()
}

#[cfg(test)]
mod tests;
