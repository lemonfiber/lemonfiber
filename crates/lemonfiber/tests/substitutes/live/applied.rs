//! A part the core applies its own table to, standing in: the proxy, the dashboard, the
//! quality sync, the outside watcher and the subtitle finder, each put in place once the
//! stack is first seeded, every service of the part it replaced read back stopped, the table
//! the core applies read back as applied by a seed again, what the substitute serves from it
//! asked for, and the run undone.

use std::process::Command;

use super::core::Core;
use super::{
    bridged, container, declared, started_with, step, substituted, undone, Substitution, USENET,
};

/// The domain the household's names are put under, so a name the proxy answers is known
/// before the stack is started: one a home network resolves, since the proxy publishes its
/// own ports only under such a domain.
const DOMAIN: &str = "arm.home.arpa";

/// A host nobody named to any service of the stack.
const ELSEWHERE: &str = "elsewhere.example";

/// The states a connection the core holds is read back in once it holds it.
const HELD: [&str; 2] = ["wired", "already-wired"];

/// What a part standing in is proved through.
#[derive(Debug, Clone, Copy)]
pub struct Part {
    /// The forms its stack is started with.
    forms: &'static [&'static str],
    /// How the seed's report names each connection the core holds through it.
    connection: Connection,
    /// What it serves out of what the core applied, asked for once the seed holds it.
    serves: Serves,
    /// Each plugin the bundle offers that is installed beside what runs before it stands in.
    beside: &'static [&'static str],
    /// Each service held to answering the series it declares, among every other that declares
    /// any: before it stands in, and once it does.
    metered: [&'static [&'static str]; 2],
}

impl Part {
    /// Each service its arm holds to answering the series it declares.
    pub fn metered(&self) -> impl Iterator<Item = &'static str> {
        self.metered.into_iter().flatten().copied()
    }
}

/// How the seed's report names a connection.
#[derive(Debug, Clone, Copy)]
enum Connection {
    /// By this name alone.
    Named(&'static str),
    /// By a name ending in this, one for each curator.
    EachEnding(&'static str),
}

/// What a part serves out of what the core applied to it.
#[derive(Debug, Clone, Copy)]
enum Serves {
    /// A household service's page, through the proxy's TLS port, at its household name.
    Routed {
        /// The plugin whose household service is asked.
        plugin: &'static str,
        /// The path asked for.
        path: &'static str,
        /// What its JSON answer carries.
        carries: &'static str,
    },
    /// The page's configuration, from the dashboard's own port, and the page as a browser
    /// draws it.
    Shown {
        /// The path asked for.
        path: &'static str,
        /// The plugin and its service the page holds an entry named for.
        entry: (&'static str, &'static str),
        /// Where the one it stands in for answers its page's own API, at the hosts it is told
        /// alone.
        api: &'static str,
    },
    /// Nothing beyond the connections the seed reads back as held.
    Held,
    /// What the watcher sees, read by the core over its contract: answering, filled by the
    /// substitute, holding monitors, and nothing it should cover uncovered.
    Watched,
}

/// The proxy, proved through a request for the request service's status reaching it by
/// its household name.
pub const FRONTED: Part = Part {
    forms: &["movies", "library", "proxy"],
    connection: Connection::Named("The proxy's routes"),
    serves: Serves::Routed {
        plugin: "seerr",
        path: "/api/v1/status",
        carries: "version",
    },
    beside: &[],
    metered: [&["caddy"], &["traefik"]],
};

/// The dashboard, proved through the page it serves holding the media server's entry, and,
/// for it and for the one it stands in for, a browser drawing every picture on the page from
/// the stack alone and finding every service that runs up, one asking its caller to sign in
/// among them; the one it stands in for answers where the household opens it with nothing set
/// for it, and nowhere nobody named.
pub const SHOWN: Part = Part {
    forms: &["full"],
    connection: Connection::Named("The dashboard's panels"),
    serves: Serves::Shown {
        path: "/conf.yml",
        entry: ("jellyfin", "jellyfin"),
        api: "/api/services",
    },
    beside: &["autobrr"],
    metered: [
        &[
            "autobrr",
            "jellyfin-adapter",
            "navidrome-adapter",
            "unpackerr",
        ],
        &[],
    ],
};

/// The quality sync, proved through every curator's profiles held to the preset.
pub const SYNCED: Part = Part {
    forms: &["auto", "library"],
    connection: Connection::EachEnding("'s quality profiles"),
    serves: Serves::Held,
    beside: &[],
    metered: [&[], &[]],
};

/// The subtitle finder, proved through every curator the seed tells it to watch held.
pub const SUBTITLED: Part = Part {
    forms: &["movies"],
    connection: Connection::EachEnding(" watched for subtitles"),
    serves: Serves::Held,
    beside: &[],
    metered: [&[], &[]],
};

/// The outside watcher, proved through what the core reads it seeing once it holds the
/// monitors the stack owes it.
pub const WATCHED: Part = Part {
    forms: &["library"],
    connection: Connection::Named("The outside watcher's monitors"),
    serves: Serves::Watched,
    beside: &[],
    metered: [&[], &["gatus"]],
};

/// Run `substitution` live as `part` says, through a stack this build sets up beneath
/// `root`.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &std::path::Path, part: &Part, substitution: &Substitution) {
    let household = bridged();
    assert!(household.is_some(), "no address the household reaches");
    let Some(household) = household else {
        return;
    };
    let settings = [(lemonfiber_manifest::container::DOMAIN, DOMAIN)];
    let Some(core) = started_with(root, (part.forms, &settings), USENET.protocol, &[]) else {
        return;
    };
    if let Serves::Shown { entry, api, .. } = part.serves {
        super::refusing::installed(&core, root, &substitution.stands_in_for);
        let answered = answering(&substitution.stands_in_for, &household, api);
        assert!(
            answered.is_ok(),
            "{}: {answered:?}",
            substitution.stands_in_for
        );
        let drawn = drawn(&core, &substitution.stands_in_for, &household, entry.1, &[]);
        assert!(drawn.is_ok(), "{}: {drawn:?}", substitution.stands_in_for);
    }
    for plugin in part.beside {
        super::metered::beside(&core, plugin);
    }
    let [before, after] = part.metered;
    let metered = super::metered::held(&core, before, &[]);
    assert!(metered.is_ok(), "{metered:?}");
    let forms = active(&core);
    assert!(
        !forms.is_empty(),
        "no form reads as up over {:?}",
        part.forms
    );
    if let Serves::Routed { .. } = part.serves {
        let kept = goes_on_serving(part.serves, substitution, &household, &core);
        assert!(kept.is_ok(), "{substitution:?}: {kept:?}");
    }
    substituted(&core, std::slice::from_ref(substitution));
    for service in substitution.passed_over() {
        assert!(
            !running(&service),
            "{service} of {} still runs",
            substitution.stands_in_for
        );
    }
    assert_eq!(active(&core), forms, "the forms up are others since");
    held(&core, part.connection);
    let served = served(part.serves, substitution, &household, &core);
    assert!(served.is_ok(), "{substitution:?}: {served:?}");
    let metered = super::metered::held(&core, after, &substitution.passed_over());
    assert!(metered.is_ok(), "{metered:?}");
    undone(&core);
}

/// Every form `core` reads as up, and nothing where its status names none.
fn active(core: &Core) -> Vec<String> {
    core.run(&["status"], "")
        .said
        .pointer("/data/active_forms")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|form| form.as_str().map(str::to_owned))
        .collect()
}

/// The page's own API of the dashboard `plugin`, held to answering at `household` with
/// nothing set for it, and to refusing a host nobody named.
///
/// # Errors
///
/// Why it did not answer, or that it answered the other host.
fn answering(plugin: &str, household: &str, api: &str) -> Result<(), String> {
    let port =
        super::published(plugin, plugin).ok_or_else(|| format!("{plugin} publishes no port"))?;
    let at = format!("http://{household}:{port}{api}");
    fetched(&at, &[])?;
    let host = format!("Host: {ELSEWHERE}:{port}");
    match fetched(&at, &["--header", &host]) {
        Err(why) if why.contains("400") => Ok(()),
        other => Err(format!("{at} as {ELSEWHERE}: {other:?}")),
    }
}

/// Every connection `connection` names in the report of a seed run again, held to there
/// being one and each being held.
///
/// # Panics
///
/// Where the seed fails, names no such connection, or one is in any other state.
fn held(core: &Core, connection: Connection) {
    let seeded = core.run(&["seed"], "");
    step(&seeded, "seed again");
    let states: Vec<(String, String)> = seeded
        .said
        .pointer("/data/wirings")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|wiring| {
            let named = wiring.get("connection")?.as_str()?;
            let state = wiring.pointer("/state/state")?.as_str()?;
            let ours = match connection {
                Connection::Named(name) => named == name,
                Connection::EachEnding(ending) => named.ends_with(ending),
            };
            ours.then(|| (named.to_owned(), state.to_owned()))
        })
        .collect();
    assert!(
        !states.is_empty()
            && states
                .iter()
                .all(|(_, state)| HELD.contains(&state.as_str())),
        "{connection:?} came to {states:?}:\n{}",
        seeded.printed
    );
}

/// Whether the engine runs the container of `service`.
fn running(service: &str) -> bool {
    Command::new("docker")
        .args([
            "inspect",
            "--format",
            "{{.State.Running}}",
            &container(service),
        ])
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "true")
}

/// What a routed page answers through the proxy `through`, reached at `household`; nothing
/// asked where `serves` routes none.
///
/// # Errors
///
/// What was answered, where it is not what the page carries.
fn routed(serves: Serves, through: &str, household: &str) -> Result<(), String> {
    let Serves::Routed {
        plugin,
        path,
        carries,
    } = serves
    else {
        return Ok(());
    };
    let label = hostname_of(plugin)
        .ok_or_else(|| format!("the bundle's {plugin} names no household name"))?;
    let port = tls_port(through).ok_or_else(|| format!("{through} publishes no TLS port"))?;
    let name = format!("{label}.{DOMAIN}");
    let answered = fetched(
        &format!("https://{name}:{port}{path}"),
        &[
            "--insecure",
            "--resolve",
            &format!("{name}:{port}:{household}"),
        ],
    )?;
    json_carrying(&answered, carries)
}

/// The substitute installed and not chosen: its reading names the part it stands in for as
/// the one that goes on, every service asking for what the two do still reaches that part,
/// and the page is still answered through it.
///
/// # Errors
///
/// The first of those that is not so, with what was said.
fn goes_on_serving(
    serves: Serves,
    substitution: &Substitution,
    household: &str,
    core: &Core,
) -> Result<(), String> {
    let stays = super::providing(&substitution.stands_in_for, &substitution.capability)
        .ok_or_else(|| {
            format!(
                "no service of {} provides {}",
                substitution.stands_in_for, substitution.capability
            )
        })?;
    let source = substitution.tree.as_ref().map_or_else(
        || substitution.plugin.clone(),
        |tree| tree.display().to_string(),
    );
    let read = core.run(&["plugin", "install", &source], "");
    let named = read
        .said
        .pointer("/data/install/standing_by")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .any(|one| {
            let says = |at: &str, what: &str| {
                one.pointer(at).and_then(serde_json::Value::as_str) == Some(what)
            };
            says("/capability", &substitution.capability) && says("/filler/service", &stays)
        });
    if !named {
        return Err(format!("{stays} is not said to go on:\n{}", read.printed));
    }
    substitution.installed(core)?;
    let wiring = core.run(&["wiring"], "");
    let asks: Vec<&serde_json::Value> = wiring
        .said
        .pointer("/data/wired")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|one| {
            one.pointer("/reaches/capability")
                .and_then(serde_json::Value::as_str)
                == Some(substitution.capability.as_str())
        })
        .collect();
    let reached = serde_json::json!([stays]);
    if asks.is_empty()
        || asks
            .iter()
            .any(|one| one.pointer("/reaches/services") != Some(&reached))
    {
        return Err(format!(
            "not every ask reaches {stays}:\n{}",
            wiring.printed
        ));
    }
    routed(serves, &substitution.stands_in_for, household)
}

/// What `serves` asks of the part `substitution` put in place, reached at `household` or
/// read through `core`.
///
/// # Errors
///
/// What was answered, where it is not what the part serves out of what the core applied.
fn served(
    serves: Serves,
    substitution: &Substitution,
    household: &str,
    core: &Core,
) -> Result<(), String> {
    match serves {
        Serves::Routed { .. } => routed(serves, &substitution.plugin, household),
        Serves::Shown {
            path,
            entry: (plugin, service),
            ..
        } => {
            let port = super::published(&substitution.plugin, &substitution.plugin)
                .ok_or_else(|| format!("{} publishes no port", substitution.plugin))?;
            let named = declared(plugin, service, "name")
                .and_then(|name| name.as_str().map(str::to_owned))
                .ok_or_else(|| format!("the bundle's {plugin} names no {service}"))?;
            let answered = fetched(&format!("http://{household}:{port}{path}"), &[])?;
            let titles = titles(&answered)?;
            if titles.contains(&named) {
                let stopped = substitution.passed_over();
                drawn(core, &substitution.plugin, household, service, &stopped)
            } else {
                Err(format!("no entry {named} among {titles:?}"))
            }
        }
        Serves::Held => Ok(()),
        Serves::Watched => watched(core, &substitution.plugin),
    }
}

/// The browser the page is loaded in, which the runner's image carries.
const BROWSER: &str = "google-chrome";

/// The page the dashboard `plugin` serves `household`, held to it asking no other host for
/// anything, drawing every picture it shows, the one of `service` among them, asking of every
/// service `core` lists on it whether it is up, and each but one of `stopped` coming back up.
///
/// # Errors
///
/// What it asked, left undrawn, left unasked or found down, or why the page could not be
/// loaded.
fn drawn(
    core: &Core,
    plugin: &str,
    household: &str,
    service: &str,
    stopped: &[String],
) -> Result<(), String> {
    let port =
        super::published(plugin, plugin).ok_or_else(|| format!("{plugin} publishes no port"))?;
    let page = format!("http://{household}:{port}/");
    let read = loaded(&page)?;
    let named = |field: &str| strings(&read, field);
    let (up, down) = (named("up"), named("down"));
    let of = |check: &str, id: &str, name: &str| {
        check.contains(&format!("//{id}:"))
            || check.contains(&format!("//{id}/"))
            || check.ends_with(&format!("serviceName={name}"))
    };
    let expected = checkable(core);
    let unasked: Vec<&str> = expected
        .iter()
        .filter(|(id, name)| !up.iter().chain(&down).any(|check| of(check, id, name)))
        .map(|(id, _)| id.as_str())
        .collect();
    if expected.is_empty() || !unasked.is_empty() {
        return Err(format!("{page} asks nothing of {unasked:?}: {read}"));
    }
    let fallen: Vec<&&str> = down
        .iter()
        .filter(|check| {
            !expected
                .iter()
                .any(|(id, name)| stopped.contains(id) && of(check, id, name))
        })
        .collect();
    if !fallen.is_empty() {
        return Err(format!("{page} finds {fallen:?} down: {read}"));
    }
    let picture = format!("{service}.png");
    if named("outside").is_empty()
        && named("undrawn").is_empty()
        && named("drawn").iter().any(|at| at.contains(&picture))
    {
        Ok(())
    } else {
        Err(format!(
            "{page} shows no {picture} from the stack alone: {read}"
        ))
    }
}

/// What a browser asked and drew of `page`, as [`BROWSER`] loads it.
///
/// # Errors
///
/// Why it could not be loaded.
fn loaded(page: &str) -> Result<serde_json::Value, String> {
    let loaded = Command::new("node")
        .arg(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/substitutes/live/page.mjs"),
        )
        .args([BROWSER, page])
        .output()
        .map_err(|why| format!("node: {why}"))?;
    let said = String::from_utf8_lossy(&loaded.stdout);
    serde_json::from_str(said.trim()).map_err(|why| {
        format!(
            "{page}: {why}: {said}{}",
            String::from_utf8_lossy(&loaded.stderr)
        )
    })
}

/// The strings `read` lists under `field`.
fn strings<'r>(read: &'r serde_json::Value, field: &str) -> Vec<&'r str> {
    read.get(field)
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(serde_json::Value::as_str)
        .collect()
}

/// The id and the name of every service `core` runs from a plugin that answers its health
/// over HTTP on a port of its own and that no wiring hides: each a dashboard shows the status
/// of.
fn checkable(core: &Core) -> Vec<(String, String)> {
    let read = core.run(&["plugin", "installed"], "");
    read.said
        .pointer("/data/installed")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|one| one.get("services")?.as_array())
        .flatten()
        .filter(|placed| {
            placed
                .get("hidden")
                .and_then(serde_json::Value::as_bool)
                .is_none_or(|hidden| !hidden)
        })
        .filter(|placed| {
            placed
                .get("reached")
                .is_some_and(|reached| !reached.is_null())
        })
        .filter_map(|placed| {
            let text = |field: &str| placed.get(field)?.as_str().map(str::to_owned);
            text("health")?;
            Some((text("service")?, text("name")?))
        })
        .collect()
}

/// What the core reads the watcher seeing, held to `plugin` filling it, answering, holding
/// a monitor and leaving nothing uncovered.
///
/// # Errors
///
/// What was read, where it is anything else.
fn watched(core: &Core, plugin: &str) -> Result<(), String> {
    let read = core.run(&["watcher"], "");
    let said = &read.said;
    let held = read.succeeded
        && said
            .pointer("/data/watcher")
            .and_then(serde_json::Value::as_str)
            == Some(plugin)
        && said.pointer("/data/reachable") == Some(&serde_json::Value::Bool(true))
        && said
            .pointer("/data/monitors")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|monitors| !monitors.is_empty())
        && said
            .pointer("/data/uncovered")
            .and_then(serde_json::Value::as_array)
            .is_some_and(Vec::is_empty);
    if held {
        Ok(())
    } else {
        Err(read.printed)
    }
}

/// The household name the bundle's `plugin` is reached at through the proxy.
fn hostname_of(plugin: &str) -> Option<String> {
    super::super::read::<toml::Value>(&super::bundled(plugin).join("plugin.toml"))
        .ok()?
        .get("wiring")?
        .as_array()?
        .iter()
        .find_map(|wiring| wiring.get("hostname")?.as_str().map(str::to_owned))
}

/// The further port the bundle's `plugin` publishes for its service of the same name,
/// which a proxy serves TLS on.
fn tls_port(plugin: &str) -> Option<u16> {
    declared(plugin, plugin, "publish")?
        .as_array()?
        .iter()
        .find_map(|published| published.get("port")?.as_integer())
        .and_then(|port| u16::try_from(port).ok())
}

/// The body `url` answers with a success, asked with `curl` and `args`.
///
/// # Errors
///
/// Where it cannot be asked, or answers with anything but a success.
fn fetched(url: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--max-time", "60"])
        .args(args)
        .arg(url)
        .output()
        .map_err(|why| format!("{url}: {why}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        Err(format!(
            "{url}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// `answered` held to being a JSON object carrying `key`.
///
/// # Errors
///
/// Where it is not JSON, or carries no `key`.
fn json_carrying(answered: &str, key: &str) -> Result<(), String> {
    serde_json::from_str::<serde_json::Value>(answered)
        .ok()
        .filter(|said| said.get(key).is_some())
        .map(|_| ())
        .ok_or_else(|| format!("no {key} in {answered}"))
}

/// The title of every entry in every section of the dashboard's page, which is JSON beneath
/// the comment it may open with.
///
/// # Errors
///
/// Where the page does not read as JSON.
fn titles(page: &str) -> Result<Vec<String>, String> {
    let json: String = page
        .lines()
        .skip_while(|line| line.starts_with('#'))
        .collect();
    let page: serde_json::Value =
        serde_json::from_str(&json).map_err(|why| format!("{why}: {page}"))?;
    Ok(page
        .get("sections")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|section| section.get("items")?.as_array())
        .flatten()
        .filter_map(|item| item.get("title")?.as_str().map(str::to_owned))
        .collect())
}
