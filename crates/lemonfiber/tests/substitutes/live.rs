//! An arm run live: the stack set up and started by this build, the arm's curator wired by
//! its seed alone, a household member's request carried through the request service, the
//! gate and the curator to a grab, and the run undone.
//!
//! The one thing faked is the indexer site the operator gives the stack's indexer, which
//! [`site`] serves: the grab is proved where it serves the release's NZB or torrent, and
//! again where the core's own trace of the title reaches a grab. A download client standing
//! in is then paused and resumed with every other one.
//!
//! An arm whose substitute imports goes on past the grab: a news server, [`news`], holds
//! the articles of the release's files, [`album`]'s tracks, and the Usenet client is
//! pointed at it as the operator points it at their provider. The release is downloaded,
//! the core's trace reaches the import, and the files are read in the curator's library.

mod album;
pub mod applied;
pub mod core;
mod fixture;
pub mod guarding;
mod http;
mod hydra;
mod importing;
mod member;
mod news;
pub mod serving;
mod site;
pub mod solving;
pub mod sourcing;
mod substitute;

pub use self::substitute::Substitution;

use std::time::{Duration, Instant};

use self::core::{strings_under, Core};
use self::site::{Carried, Release, Site};

/// The service whose key adds the site as an indexer, and where its port is declared.
const INDEXER: &str = "prowlarr";

/// The credential the indexer's key is held under.
const INDEXER_KEY: &str = "prowlarr:upstream-key";

/// What setup answers once its answers are written. Its own start stops at the install a
/// stack's first start offers, which `up` then agrees to, approving what each install asks.
const APPLIED: &str = "applied";

/// How a stack downloads what its curators grab, as setup is told and the indexer site
/// serves it. Setup is given no Usenet provider: nothing in the run downloads from one,
/// since the grab is proved where the download is queued, and a login is kept only once
/// a provider has proven it.
#[derive(Debug, Clone, Copy)]
pub struct Downloads {
    /// The protocol setup is given.
    protocol: &'static str,
    /// The indexer's generic definition for a site of it: its implementation, and the
    /// name or the definition name it is listed under, which Prowlarr releases differ on.
    definition: (&'static str, &'static str, &'static str),
    /// What the site serves its release as.
    carried: Carried,
}

/// Downloading over Usenet, from a Newznab site.
pub const USENET: Downloads = Downloads {
    protocol: "usenet",
    definition: ("Newznab", "Generic Newznab", "generic-newznab"),
    carried: Carried::Nzb,
};

/// Downloading torrents, from a Torznab site. Setup is told there is no VPN, which it warns
/// about and goes on with, since nothing in the run reaches a peer.
pub const TORRENT: Downloads = Downloads {
    protocol: "torrent",
    definition: ("Torznab", "Generic Torznab", "generic-torznab"),
    carried: Carried::Torrent,
};

/// What a download client is read back as once paused, and once resumed.
const PAUSED: (&str, &str) = ("stopped", "fetching");

/// The policy the member asks under, so their ask reaches the curator without the
/// operator's yes.
const TRUSTED: &str = "trusted";

/// The member who asks.
const MEMBER: &str = "arm";

/// The capability the household's members are held in.
pub const IDENTIFIES: &str = lemonfiber_contract::capabilities::identity::source::CAPABILITY;

/// How long the request may take to reach a grab, and the grab the queue.
const GRAB_WITHIN: Duration = Duration::from_secs(20 * 60);

/// Every stage a trace reports once a release was imported.
const IMPORTED: [&str; 2] = ["imported", "available"];

/// Every stage a trace reports once a release was sent to the download client.
const GRABBED: [&str; 6] = [
    "grabbed",
    "downloading",
    "downloaded",
    "importing",
    IMPORTED[0],
    IMPORTED[1],
];

/// How often a wait looks again.
const LOOKING: Duration = Duration::from_secs(15);

/// The size of a film's release, which its curator takes.
const FILM: u64 = 1_073_741_824;

/// The size of a season's release, above the least its curator takes for a 1080p Blu-ray of
/// ten hour-long episodes.
const SEASON: u64 = 4_294_967_296;

/// The size of an album's release, which its curator takes.
const ALBUM: u64 = 314_572_800;

/// The size of a book's release, which its curator takes.
const BOOK: u64 = 2_097_152;

/// The title a member asks for.
#[derive(Debug, Clone, Copy)]
pub enum Title {
    /// By the request service's catalogue id, where a request service holds the ask.
    Catalogued(&'static str),
    /// As the member finds it through the curator's lookup, where the core holds the ask.
    Found {
        /// The unit asked for.
        unit: &'static str,
        /// The words searched for.
        term: &'static str,
        /// What the candidate asked for is called.
        named: &'static str,
    },
}

/// What an arm's household asks for, by the media its curator files.
#[derive(Debug, Clone, Copy)]
pub struct Asked {
    /// The media type.
    pub media: &'static str,
    /// The forms the stack is started with.
    pub forms: &'static [&'static str],
    /// The kind `household ask` is given.
    pub kind: &'static str,
    /// The title.
    pub title: Title,
    /// The seasons asked for, for a series.
    pub seasons: &'static [&'static str],
    /// What the operator calls it, which a trace follows it by.
    pub traced: &'static str,
    /// The release the site holds for it.
    pub release: &'static str,
    /// The Newznab category the release is filed under.
    pub category: &'static str,
    /// The release's size in bytes.
    pub size: u64,
    /// The album the release is made of, where an arm downloads and imports it.
    pub album: Option<&'static album::Album>,
}

/// What each media type's household asks for.
pub const ASKED: [Asked; 4] = [
    Asked {
        media: "movies",
        forms: &["movies", "library"],
        kind: "movies",
        title: Title::Catalogued("10378"),
        seasons: &[],
        traced: "Big Buck Bunny",
        release: "Big.Buck.Bunny.2008.1080p.BluRay.x264-LEMONFIBER",
        category: "2000",
        size: FILM,
        album: None,
    },
    Asked {
        media: "tv",
        forms: &["tv", "library"],
        kind: "tv",
        title: Title::Catalogued("1399"),
        seasons: &["1"],
        traced: "Game of Thrones",
        release: "Game.of.Thrones.S01.1080p.BluRay.x264-LEMONFIBER",
        category: "5000",
        size: SEASON,
        album: None,
    },
    Asked {
        media: "music",
        forms: &["music", "library"],
        kind: "music",
        title: Title::Found {
            unit: "album",
            term: "Nine Inch Nails The Slip",
            named: "The Slip",
        },
        seasons: &[],
        traced: "The Slip",
        release: "Nine Inch Nails - The Slip (2008) [FLAC]",
        category: "3000",
        size: ALBUM,
        album: Some(&album::THE_SLIP),
    },
    Asked {
        media: "books",
        forms: &["books", "library"],
        kind: "books",
        title: Title::Found {
            unit: "book",
            term: "Pride and Prejudice Jane Austen",
            named: "Pride and Prejudice",
        },
        seasons: &[],
        traced: "Pride and Prejudice",
        release: "Jane Austen - Pride and Prejudice (1813) [EPUB]",
        category: "7020",
        size: BOOK,
        album: None,
    },
];

/// One step of the run, held to having succeeded.
fn step(ran: &self::core::Ran, what: &str) {
    assert!(ran.succeeded, "{what} failed:\n{}", ran.printed);
}

/// What listens on the host's TCP ports, with the process holding each, and every
/// container the engine holds, as the commands print them.
fn ports_held() -> String {
    const ASKED: [(&str, &[&str]); 2] = [
        ("sudo", &["-n", "ss", "-ltnpH"]),
        (
            "docker",
            &["ps", "-a", "--format", "{{.Names}} {{.Status}} {{.Ports}}"],
        ),
    ];
    ASKED
        .iter()
        .map(|(program, args)| {
            let line = format!("{program} {}", args.join(" "));
            std::process::Command::new(program)
                .args(*args)
                .output()
                .map_or_else(
                    |error| format!("{line}: {error}"),
                    |out| {
                        format!(
                            "{line}:\n{}{}",
                            String::from_utf8_lossy(&out.stdout),
                            String::from_utf8_lossy(&out.stderr)
                        )
                    },
                )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Wait until `done`, looking every [`LOOKING`] for at most `within`.
fn waited(within: Duration, done: impl FnMut() -> bool) -> bool {
    waited_every(within, LOOKING, done)
}

/// Wait until `done`, looking every `every` for at most `within`.
fn waited_every(within: Duration, every: Duration, mut done: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    while started.elapsed() < within {
        if done() {
            return true;
        }
        std::thread::sleep(every);
    }
    done()
}

/// Where the bundle's copy of `plugin` is, which it holds where it ships or offers it.
pub fn bundled(plugin: &str) -> std::path::PathBuf {
    super::root().join(super::BUNDLED).join(plugin)
}

/// Every service the manifest in the plugin's directory `at` declares.
fn services_in(at: &std::path::Path) -> Vec<toml::Value> {
    super::read::<toml::Value>(&at.join("plugin.toml"))
        .ok()
        .and_then(|manifest| manifest.get("service")?.as_array().cloned())
        .unwrap_or_default()
}

/// Every service the bundle's copy of `plugin` declares.
fn services_of(plugin: &str) -> Vec<toml::Value> {
    services_in(&bundled(plugin))
}

/// What the bundle's copy of `plugin` declares for its `service` under `field`.
fn declared(plugin: &str, service: &str, field: &str) -> Option<toml::Value> {
    services_of(plugin)
        .iter()
        .find(|one| one.get("id").and_then(toml::Value::as_str) == Some(service))?
        .get(field)
        .cloned()
}

/// The port `field` of the bundle's `service` of `plugin` names, as its copy declares it.
fn port_of(plugin: &str, service: &str, field: &str) -> Option<u16> {
    declared(plugin, service, field)?
        .as_integer()
        .and_then(|port| u16::try_from(port).ok())
}

/// The port the bundle's `service` of `plugin` publishes, as its copy declares it.
fn published(plugin: &str, service: &str) -> Option<u16> {
    port_of(plugin, service, "port")
}

/// The service of the bundle's copy of `plugin` that provides `capability`.
fn providing(plugin: &str, capability: &str) -> Option<String> {
    provider(&services_of(plugin), capability)
}

/// The service among `services` that provides `capability`.
fn provider(services: &[toml::Value], capability: &str) -> Option<String> {
    services
        .iter()
        .find(|one| super::strings(one, "provides").contains(&capability))?
        .get("id")?
        .as_str()
        .map(str::to_owned)
}

/// The first address `docker` prints for `args`, of the words it prints.
fn docker_address(args: &[&str]) -> Option<String> {
    let output = std::process::Command::new("docker")
        .args(args)
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .find(|word| word.parse::<std::net::IpAddr>().is_ok())
        .map(str::to_owned)
}

/// The container the engine runs `service` in.
fn container(service: &str) -> String {
    format!("lemonfiber-{service}-1")
}

/// The gateway of the network the container of the indexer `searching` sits on, which
/// reaches this machine.
fn gateway(searching: &str) -> Option<String> {
    let output = std::process::Command::new("docker")
        .args([
            "inspect",
            "--format",
            "{{range $name, $_ := .NetworkSettings.Networks}}{{$name}} {{end}}",
            &container(searching),
        ])
        .output()
        .ok()?;
    String::from_utf8_lossy(&output.stdout)
        .split_whitespace()
        .find_map(|network| {
            docker_address(&[
                "network",
                "inspect",
                network,
                "--format",
                "{{range .IPAM.Config}}{{.Gateway}} {{end}}",
            ])
        })
}

/// This machine's address on Docker's default bridge, which the household's links name.
fn bridged() -> Option<String> {
    docker_address(&[
        "network",
        "inspect",
        "bridge",
        "--format",
        "{{range .IPAM.Config}}{{.Gateway}} {{end}}",
    ])
}

/// The site added to the indexer as the operator adds one: the indexer's own generic
/// definition for `downloads` from its schema, pointed at the site and under `tags`, asked
/// under the key the core minted for it. The id the indexer gave it.
fn site_added(
    key: &str,
    port: u16,
    site: &str,
    (downloads, tags): (&Downloads, &[i64]),
) -> Result<i64, String> {
    let (implementation, name, definition_name) = downloads.definition;
    let schema = http::call("GET", port, "/api/v1/indexer/schema", key, None)?;
    let schemas: serde_json::Value =
        serde_json::from_str(&schema.body).map_err(|why| format!("{why}: {}", schema.body))?;
    let mut definition = schemas
        .as_array()
        .into_iter()
        .flatten()
        .find(|one| {
            let said = |field: &str| one.get(field).and_then(serde_json::Value::as_str);
            said("implementation") == Some(implementation)
                && (said("name") == Some(name) || said("definitionName") == Some(definition_name))
        })
        .cloned()
        .ok_or_else(|| {
            let listed: Vec<&str> = schemas
                .as_array()
                .into_iter()
                .flatten()
                .filter(|one| {
                    one.get("implementation")
                        .and_then(serde_json::Value::as_str)
                        == Some(implementation)
                })
                .filter_map(|one| one.get("name").and_then(serde_json::Value::as_str))
                .collect();
            format!("no generic {implementation} definition among {listed:?}")
        })?;
    if let Some(fields) = definition
        .get_mut("fields")
        .and_then(serde_json::Value::as_array_mut)
    {
        for field in fields {
            let value = match field.get("name").and_then(serde_json::Value::as_str) {
                Some("baseUrl") => site.to_owned(),
                Some("apiPath") => "/api".to_owned(),
                Some("apiKey") => site::KEY.to_owned(),
                _ => continue,
            };
            if let Some(field) = field.as_object_mut() {
                field.insert("value".to_owned(), value.into());
            }
        }
    }
    if let Some(fields) = definition.as_object_mut() {
        fields.insert("name".to_owned(), "lemonfiber arm".into());
        fields.insert("enable".to_owned(), true.into());
        fields.insert("appProfileId".to_owned(), 1.into());
        fields.insert("tags".to_owned(), tags.into());
    }
    let added = http::call(
        "POST",
        port,
        "/api/v1/indexer",
        key,
        Some(&definition.to_string()),
    )?;
    if added.status / 100 != 2 {
        return Err(format!("{}: {}", added.status, added.body));
    }
    serde_json::from_str::<serde_json::Value>(&added.body)
        .ok()
        .and_then(|made| made.get("id").and_then(serde_json::Value::as_i64))
        .ok_or_else(|| format!("no id in {}", added.body))
}

/// The member invited, let ask under [`TRUSTED`], and asking for `asked` through the web
/// surface `core` serves.
fn member_asked(core: &Core, asked: &Asked) {
    step(&core.run(&["invite", MEMBER], ""), "invite");
    step(
        &core.agreed(&[
            "household",
            "allow",
            "--member",
            MEMBER,
            "--policy",
            TRUSTED,
        ]),
        "the member's policy",
    );
    let served = member::Served::by(core);
    assert!(served.is_ok(), "{:?}", served.err());
    let Ok(served) = served else {
        return;
    };
    let ask = member::asked(core, &served, MEMBER, asked);
    assert!(ask.is_ok(), "the member's ask: {ask:?}");
}

/// Every download client `core` pauses, then resumes, each as it read back, held to the
/// one `client` standing in reading back each as it should, and every other client named
/// being one of `passed_over`, the services of the part it stands in for.
fn paused_and_resumed(core: &Core, client: &str, passed_over: &[String]) {
    for (asked, now) in [("pause", PAUSED.0), ("resume", PAUSED.1)] {
        let ran = core.run(&["downloads", asked], "");
        step(&ran, asked);
        let clients: Vec<&serde_json::Value> = ran
            .said
            .pointer("/data/clients")
            .and_then(serde_json::Value::as_array)
            .into_iter()
            .flatten()
            .collect();
        let named = |one: &serde_json::Value, key: &str| {
            one.get(key)
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned)
        };
        let standing_in: Vec<(Option<String>, Option<String>)> = clients
            .iter()
            .filter(|one| named(one, "client").as_deref() == Some(client))
            .map(|one| (named(one, "now"), named(one, "unreached")))
            .collect();
        assert_eq!(
            standing_in,
            vec![(Some(now.to_owned()), None)],
            "{asked}: {client} in\n{}",
            ran.printed
        );
        let others: Vec<String> = clients
            .iter()
            .filter_map(|one| named(one, "client"))
            .filter(|named| named != client && !passed_over.contains(named))
            .collect();
        assert!(
            others.is_empty(),
            "{asked} named {others:?}:\n{}",
            ran.printed
        );
    }
}

/// Where a stack beneath `root` keeps its library and downloads.
fn data_location(root: &std::path::Path) -> std::path::PathBuf {
    root.join("media")
}

/// The folder of the library for `media` of a stack beneath `root`, as the seed furnishes
/// it.
fn library(root: &std::path::Path, media: &str) -> std::path::PathBuf {
    data_location(root).join("media").join(media)
}

/// A stack this build sets up beneath `root` and starts with `forms`, given the protocol
/// it fetches over, its household tier published on the address the household reaches it
/// at and on loopback rather than on every interface, which the runner's own listeners
/// share, seeded, and each of
/// `substitutions` put in place once it is first seeded, seeded again and each one's
/// adapters proved. Nothing where the household has no address to reach it at.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
fn started(
    root: &std::path::Path,
    forms: &[&str],
    protocol: &str,
    substitutions: &[Substitution],
) -> Option<Core> {
    started_with(root, (forms, &[]), protocol, substitutions)
}

/// The setting Trackarr waits for until the operator gives it: the address peers outside
/// the machine announce to.
const ANNOUNCE_URL: &str = "trackarr:announce-url";

/// The port Trackarr's tracker answers announces on.
const TRACKER_PORT: u16 = 6969;

/// Whether `forms` hold the profile the stack runs Trackarr in, as the stack this build
/// embeds declares both.
fn runs_trackarr(forms: &[&str]) -> bool {
    let stack: toml::Table = toml::from_str(lemonfiber_bundled::STACK).unwrap_or_default();
    let listed = |table: &str| {
        stack
            .get(table)
            .and_then(toml::Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let profile = listed("service")
        .iter()
        .find(|service| service.get("id").and_then(toml::Value::as_str) == Some("trackarr"))
        .and_then(|service| service.get("profile")?.as_str().map(str::to_owned));
    assert!(profile.is_some(), "the stack runs no trackarr");
    listed("form").iter().any(|form| {
        forms.contains(
            &form
                .get("id")
                .and_then(toml::Value::as_str)
                .unwrap_or_default(),
        ) && form
            .get("profiles")
            .and_then(toml::Value::as_array)
            .is_some_and(|profiles| {
                profiles
                    .iter()
                    .any(|one| one.as_str() == profile.as_deref())
            })
    })
}

/// As [`started`], with each of `settings` given its value beside the household's address
/// before the stack is first started, and Trackarr's announce URL where the forms run it.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
fn started_with(
    root: &std::path::Path,
    (forms, settings): (&[&str], &[(&str, &str)]),
    protocol: &str,
    substitutions: &[Substitution],
) -> Option<Core> {
    let core = Core::beneath(root);
    let media = data_location(root);
    let media = media.to_string_lossy();
    let setup = [
        "setup",
        "--yes",
        "--protocols",
        protocol,
        "--data-location",
        &media,
        "--library",
        "docker",
        "--vpn",
        "false",
        "--household",
        "true",
        "--autostart",
        "false",
    ];
    let set_up = core.run(&setup, "");
    assert!(
        strings_under(&set_up.said, "outcome")
            .iter()
            .any(|outcome| outcome == APPLIED),
        "setup was not applied:\n{}",
        set_up.printed
    );
    let household = bridged();
    assert!(household.is_some(), "no address the household reaches");
    let household = household?;
    let announced = format!("http://{household}:{TRACKER_PORT}/announce");
    let announcing = runs_trackarr(forms).then_some((ANNOUNCE_URL, announced.as_str()));
    let addressed: Vec<String> =
        std::iter::once((lemonfiber_manifest::container::LAN_HOST, household.as_str()))
            .chain(announcing)
            .chain(settings.iter().copied())
            .map(|(setting, value)| format!("{setting}={value}"))
            .collect();
    let mut set = vec!["settings", "set"];
    set.extend(addressed.iter().map(String::as_str));
    step(&core.agreed(&set), "the household's address");
    step(
        &core.agreed(&[
            "config",
            "set",
            lemonfiber_core::config::LAN_BIND_KEY,
            household.as_str(),
        ]),
        "the household tier on the household's address",
    );
    let mut up = vec!["up"];
    up.extend(forms);
    let started = core.approved_installs(&up);
    assert!(
        started.succeeded,
        "up failed:\n{}\nwhat holds the host's ports:\n{}",
        started.printed,
        ports_held()
    );
    step(&core.run(&["seed"], ""), "seed");
    for substitution in substitutions {
        let made = substitution.made(&core);
        assert!(made.is_ok(), "{made:?}");
    }
    if !substitutions.is_empty() {
        step(&core.run(&["seed"], ""), "seed after the substitutions");
    }
    for substitution in substitutions {
        step(
            &core.agreed(&["plugin", "prove", &substitution.plugin]),
            "conformance",
        );
    }
    Some(core)
}

/// The key the core minted for the indexer, and the port it is published on, or nothing
/// where either cannot be read.
///
/// # Panics
///
/// Where the key is not revealed, or the bundle names no port for the indexer.
fn indexer(core: &Core) -> Option<(String, u16)> {
    let revealed = core.run(&["credentials", "--reveal", INDEXER_KEY, "--confirm"], "");
    step(&revealed, "the indexer's key");
    let key = strings_under(&revealed.said, "value").into_iter().next();
    assert!(key.is_some(), "no key revealed:\n{}", revealed.printed);
    let port = published(INDEXER, INDEXER);
    assert!(port.is_some(), "the bundle names no port for {INDEXER}");
    Some((key?, port?))
}

/// `asked`'s release served by `site` and the core's trace of it reaching a grab, each
/// waited for.
///
/// # Panics
///
/// Where either does not come within [`GRAB_WITHIN`].
fn grabbed(core: &Core, site: &Site, asked: &Asked) {
    assert!(
        waited(GRAB_WITHIN, || site.grabbed()),
        "the site never served {}",
        asked.release
    );
    assert!(
        waited(GRAB_WITHIN, || {
            strings_under(&core.run(&["trace", asked.traced], "").said, "furthest")
                .iter()
                .any(|stage| GRABBED.contains(&stage.as_str()))
        }),
        "no trace of {} reached a grab",
        asked.traced
    );
}

/// The newest change the run made, undone.
///
/// # Panics
///
/// Where there is nothing to undo, or undoing it fails.
fn undone(core: &Core) {
    let history = core.run(&["history"], "");
    step(&history, "history");
    let stamp = history
        .said
        .pointer("/data/changes/0/at")
        .and_then(serde_json::Value::as_u64);
    assert!(stamp.is_some(), "nothing to undo:\n{}", history.printed);
    if let Some(stamp) = stamp {
        step(&core.agreed(&["undo", &stamp.to_string()]), "undo");
    }
}

/// Run `asked` live through a stack this build sets up beneath `root`, downloading as
/// `downloads` says, and each of `substitutions` put in place once it is first seeded;
/// each download client standing in is paused and resumed once the grab is made, and an
/// arm whose substitute imports carries the grab on to the import.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(
    root: &std::path::Path,
    asked: &Asked,
    downloads: &Downloads,
    substitutions: &[Substitution],
) {
    let Some(core) = started(root, asked.forms, downloads.protocol, substitutions) else {
        return;
    };
    carried(root, &core, asked, downloads, substitutions);
    undone(&core);
}

/// `asked` carried through the stack `core` runs beneath `root`, downloading as `downloads`
/// says, from the indexer site to a grab; each download client among `substitutions` is
/// paused and resumed once the grab is made, and an arm whose substitute imports carries the
/// grab on to the import.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
fn carried(
    root: &std::path::Path,
    core: &Core,
    asked: &Asked,
    downloads: &Downloads,
    substitutions: &[Substitution],
) {
    let searching = if substitutions.iter().any(|one| one.plugin == hydra::PLUGIN) {
        hydra::PLUGIN
    } else {
        INDEXER
    };
    let gateway = gateway(searching);
    assert!(
        gateway.is_some(),
        "no gateway reaches this machine from {searching}"
    );
    let Some(gateway) = gateway else {
        return;
    };
    let news = substitutions
        .iter()
        .any(|one| one.imports)
        .then(|| importing::news_served(&gateway, asked, downloads))
        .flatten();
    let site = Site::serving(Release {
        title: asked.release.to_owned(),
        category: asked.category,
        size: asked.size,
        carried: downloads.carried,
        nzb: news.as_ref().map(|news| news.nzb.clone()),
    });
    let at = format!("http://{gateway}:{}", site.port);
    let added = if searching == hydra::PLUGIN {
        hydra::site_added(core, &at, site::KEY)
    } else {
        let Some((key, port)) = indexer(core) else {
            return;
        };
        site_added(&key, port, &at, (downloads, &[])).map(|_| ())
    };
    assert!(added.is_ok(), "{added:?}");
    step(&core.run(&["seed"], ""), "seed after the indexer");
    if let Some(news) = &news {
        importing::pointed_at(core, news);
    }

    member_asked(core, asked);
    grabbed(core, &site, asked);
    if let Some(news) = &news {
        importing::imported(core, root, asked, news);
    }
    for substitution in substitutions.iter().filter(|one| one.downloads()) {
        let client = providing(&substitution.plugin, &substitution.capability);
        assert!(client.is_some(), "{substitution:?}");
        if let Some(client) = client {
            paused_and_resumed(core, &client, &substitution.passed_over());
        }
    }
}
