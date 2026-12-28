//! A metrics renderer standing in: the one the bundle offers draws the stack's own numbers
//! first, the substitute is chosen in its place and draws the same, the key the replaced one
//! read them with opens nothing any more, and the choice undone has the first one draw again.

use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use lemonfiber_contract::capabilities::metrics::render::CAPABILITY;
use serde_json::{json, Value};

use super::core::{strings_under, Core, Ran};
use super::http::{self, Answered};
use super::{
    applied, bridged, providing, published, started, step, waited_every, Substitution, USENET,
};

/// The form each renderer runs in, whose own services have numbers to draw.
const FORMS: [&str; 1] = ["full"];

/// The series every scraped service has, whose value is one while it answers.
const SERIES: &str = "up";

/// The states of a service whose scrape did not answer, and of one that did.
const DOWN: &str = "down";
const UP: &str = "up";

/// How far back a chart is drawn, and how far apart its points are, in whole seconds.
const DRAWN_OVER: u64 = 600;
const STEP: u64 = 30;

/// How long a number may take to be scraped and drawn.
const WITHIN: Duration = Duration::from_secs(5 * 60);

/// How often a wait looks again.
const LOOKING: Duration = Duration::from_secs(5);

/// What the operation that records a choice is called in the history.
const CHOSEN: &str = "substitute";

/// The statuses the core answers a query with: under the renderer's key, and under any other.
const ANSWERED: &str = "200";
const REFUSED: &str = "401";

/// One renderer, asked as a person's browser asks it.
struct Renderer {
    /// Its plugin, and its service of the same name.
    plugin: &'static str,
    /// The credential its administrator's password is held under.
    password: &'static str,
    /// The file its adapter writes the datasource in, beneath its own directory.
    source: &'static str,
    /// Where that file holds the key the core minted for it.
    key: &'static str,
    /// Every dashboard it holds, by its name, asked at a port with the password.
    holds: fn(u16, &str) -> Result<Vec<String>, String>,
    /// Every value a panel reading [`SERIES`] draws from the datasource.
    draws: fn(u16, &str) -> Result<Vec<f64>, String>,
}

/// The renderers an arm runs.
const RENDERERS: [Renderer; 2] = [
    Renderer {
        plugin: "grafana",
        password: "grafana:admin-password",
        source: "provisioning/datasources/lemonfiber.yaml",
        key: "/datasources/0/secureJsonData/httpHeaderValue1",
        holds: grafana_holds,
        draws: grafana_draws,
    },
    Renderer {
        plugin: "perses",
        password: "perses:admin-password",
        source: "provisioning/datasource.json",
        key: "/0/spec/authorization/credentials",
        holds: perses_holds,
        draws: perses_draws,
    },
];

/// The account each renderer's first start makes.
const ADMINISTRATOR: &str = "admin";

/// Run `substitution` live through a stack this build sets up beneath `root`, put in the place
/// of the renderer the bundle offers once that one draws.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &std::path::Path, substitution: &Substitution) {
    let (first, second) = (
        renderer(&substitution.stands_in_for),
        renderer(&substitution.plugin),
    );
    let Some(core) = started(root, &FORMS, USENET.protocol, &[]) else {
        return;
    };
    let _scraping = core.running(&["metrics", "scrape"]);
    scraped(&core);
    step(
        &core.approved_installs(&["plugin", "install", first.plugin]),
        first.plugin,
    );
    step(&core.run(&["seed"], ""), "seed");
    drawing(&core, first);
    let replaced = key(&core, first);
    let at = address(&core);
    assert_eq!(asked(&at, &replaced), Ok(ANSWERED.to_owned()));

    step(
        &core.approved_installs(&["plugin", "install", second.plugin]),
        second.plugin,
    );
    let _ = chosen(&core, first);
    step(&core.run(&["seed"], ""), "seed with both installed");
    drawing(&core, first);
    let replaced_since = key(&core, first);

    unkeyed(&chosen(&core, second), second);
    stopped(first);
    refused(&at, &[&replaced, &replaced_since], "once chosen over");
    step(&core.run(&["seed"], ""), "seed after the substitution");
    step(
        &core.agreed(&["plugin", "prove", second.plugin]),
        "conformance",
    );
    drawing(&core, second);
    let standing_in = key(&core, second);
    assert_eq!(asked(&at, &standing_in), Ok(ANSWERED.to_owned()));
    refused(&at, &[&replaced, &replaced_since], "once replaced");

    let undone = core.agreed(&["undo", &choice(&core)]);
    step(&undone, "undo");
    unkeyed(&undone, first);
    stopped(second);
    refused(&at, &[&standing_in], "once undone");
    step(&core.run(&["seed"], ""), "seed after the undo");
    drawing(&core, first);
    assert_eq!(asked(&at, &key(&core, first)), Ok(ANSWERED.to_owned()));
    refused(&at, &[&standing_in], "once the first draws again");
}

/// The renderer `plugin` brings.
///
/// # Panics
///
/// Where no arm runs one of that name.
fn renderer(plugin: &str) -> &'static Renderer {
    let one = RENDERERS.iter().find(|one| one.plugin == plugin);
    let Some(one) = one else {
        unreachable!("no arm knows how {plugin} is asked");
    };
    one
}

/// Wait until every service of the stack that is scraped answered, and one is.
///
/// # Panics
///
/// Where they do not within [`WITHIN`].
fn scraped(core: &Core) {
    let mut last = String::new();
    let up = waited_every(WITHIN, LOOKING, || {
        let read = core.run(&["metrics"], "");
        last = read.printed;
        let states: Vec<&str> = read
            .said
            .pointer("/data/targets")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|target| target.get("state")?.as_str())
            .collect();
        states.contains(&UP) && !states.contains(&DOWN)
    });
    assert!(up, "not every service was scraped:\n{last}");
}

/// Hold `renderer` to filling the capability, holding every dashboard the stack generates and
/// no other, and drawing a number the core scraped.
///
/// # Panics
///
/// Where it does not within [`WITHIN`], with what it came to.
fn drawing(core: &Core, renderer: &Renderer) {
    let port = published(renderer.plugin, renderer.plugin);
    let password = password(core, renderer);
    let (Some(port), Some(password)) = (port, password) else {
        unreachable!("{} has no port or no password", renderer.plugin);
    };
    let proved = core.run(&["metrics", "prove"], "");
    assert_eq!(
        proved.said.pointer("/data/renderer"),
        Some(&json!({ "service": renderer.plugin })),
        "{}",
        proved.printed
    );
    let mut generated: Vec<String> = proved
        .said
        .pointer("/data/dashboards")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|one| one.get("name")?.as_str().map(str::to_owned))
        .collect();
    generated.sort();
    assert!(!generated.is_empty(), "{}", proved.printed);

    let mut last = Err("it was not asked".to_owned());
    let drew = waited_every(WITHIN, LOOKING, || {
        last = (renderer.holds)(port, &password).and_then(|mut held| {
            held.sort();
            (renderer.draws)(port, &password).map(|drawn| (held, drawn))
        });
        last.as_ref()
            .is_ok_and(|(held, drawn)| *held == generated && drawn.contains(&1.0))
    });
    assert!(
        drew,
        "{} came to {last:?}, not {generated:?}",
        renderer.plugin
    );
}

/// The password of `renderer`'s administrator.
fn password(core: &Core, renderer: &Renderer) -> Option<String> {
    let revealed = core.run(
        &["credentials", "--reveal", renderer.password, "--confirm"],
        "",
    );
    step(&revealed, renderer.password);
    strings_under(&revealed.said, "value").into_iter().next()
}

/// `renderer` chosen to fill the capability, and what that answered.
///
/// # Panics
///
/// Where none of its services provides it, or the choice does not succeed.
fn chosen(core: &Core, renderer: &Renderer) -> Ran {
    let Some(service) = providing(renderer.plugin, CAPABILITY) else {
        unreachable!("{} provides no {CAPABILITY}", renderer.plugin);
    };
    let made = core.agreed(&["wiring", "fill", CAPABILITY, &service]);
    step(&made, "the choice");
    made
}

/// Hold `answered` to saying that `renderer` draws nothing until the stack is seeded.
///
/// # Panics
///
/// Where it does not say so.
fn unkeyed(answered: &Ran, renderer: &Renderer) {
    let said = answered.printed.lines().any(|line| {
        line.contains(renderer.plugin)
            && line.contains("lemonfiber seed")
            && line.contains("charts stay blank")
    });
    assert!(said, "{}", answered.printed);
}

/// Hold every service of `renderer`, and the fence each runs behind, to being stopped.
///
/// # Panics
///
/// Where one runs.
fn stopped(renderer: &Renderer) {
    for service in super::services_of(renderer.plugin) {
        let id = service.get("id").and_then(toml::Value::as_str);
        let Some(id) = id else {
            unreachable!("{} brings a service with no id", renderer.plugin);
        };
        for one in [id.to_owned(), format!("{id}-fence")] {
            assert!(!applied::running(&one), "{one} still runs");
        }
    }
}

/// The key the core minted for `renderer`, as its adapter wrote it.
///
/// # Panics
///
/// Where its datasource does not read.
fn key(core: &Core, renderer: &Renderer) -> String {
    let at = lemonfiber_core::plugin::configuration(&core.paths().stack(), renderer.plugin)
        .join(renderer.source);
    let written = std::fs::read(&at)
        .map_err(|why| why.kind().to_string())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).map_err(|why| why.to_string()));
    let key = written
        .as_ref()
        .ok()
        .and_then(|written| written.pointer(renderer.key)?.as_str())
        .map(|key| {
            key.strip_prefix("Bearer ")
                .unwrap_or(key)
                .replace("$$", "$")
        });
    let Some(key) = key else {
        unreachable!("{} holds no key: {:?}", at.display(), written.err());
    };
    key
}

/// Where the core last told a renderer to ask it.
///
/// # Panics
///
/// Where it keeps no address.
fn address(core: &Core) -> String {
    let record = core.paths().metrics_renderer();
    let kept = std::fs::read(&record)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .and_then(|kept| kept.get("address")?.as_str().map(str::to_owned));
    let Some(address) = kept else {
        unreachable!("{} names no address", record.display());
    };
    address
}

/// Hold the core to refusing a query at `address` under each of `keys`, `when`.
///
/// # Panics
///
/// Where it answers one, or could not be asked.
fn refused(address: &str, keys: &[&str], when: &str) {
    for key in keys {
        assert_eq!(asked(address, key), Ok(REFUSED.to_owned()), "{when}");
    }
}

/// The status the core answers a query of [`SERIES`] at `address` with under `key`.
///
/// # Errors
///
/// Where it could not be asked there.
fn asked(address: &str, key: &str) -> Result<String, String> {
    let host = address
        .strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
        .ok_or_else(|| format!("{address} is no https address"))?;
    let machine = bridged().ok_or("this machine has no address on the bridge")?;
    let mut asking = Command::new("curl")
        .args(["--silent", "--show-error", "--insecure", "--max-time", "60"])
        .args(["--output", "/dev/null", "--write-out", "%{http_code}"])
        .args(["--resolve", &format!("{host}:{machine}")])
        .args(["--header", "@-"])
        .arg(format!("{address}/api/v1/query?query={SERIES}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| format!("curl: {why}"))?;
    if let Some(mut headers) = asking.stdin.take() {
        writeln!(headers, "Authorization: Bearer {key}").map_err(|why| format!("curl: {why}"))?;
    }
    let answered = asking
        .wait_with_output()
        .map_err(|why| format!("curl: {why}"))?;
    if answered.status.success() {
        Ok(String::from_utf8_lossy(&answered.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&answered.stderr).into_owned())
    }
}

/// The stamp of the newest choice of what fills the capability, as the history shows it.
///
/// # Panics
///
/// Where the history shows none.
fn choice(core: &Core) -> String {
    let history = core.run(&["history"], "");
    let stamp = history
        .said
        .pointer("/data/changes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .find(|change| {
            let said = |key: &str| change.get(key).and_then(Value::as_str);
            said("operation") == Some(CHOSEN) && said("target") == Some(CAPABILITY)
        })
        .and_then(|change| change.get("at"))
        .map(ToString::to_string);
    assert!(stamp.is_some(), "{}", history.printed);
    stamp.unwrap_or_default()
}

/// The whole seconds a chart ends at.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// `answered` as JSON, where it is a success.
///
/// # Errors
///
/// What was answered, where it is not.
fn read(answered: Result<Answered, String>) -> Result<Value, String> {
    let answered = answered?;
    if answered.status != 200 {
        return Err(format!("{}: {}", answered.status, answered.body));
    }
    serde_json::from_str(&answered.body).map_err(|why| format!("{why}: {}", answered.body))
}

/// The text at `pointer` of each item `listed`.
fn each(listed: &Value, pointer: &str) -> Vec<String> {
    listed
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one.pointer(pointer)?.as_str().map(str::to_owned))
        .collect()
}

/// Every dashboard Grafana holds, by the identifier lemonfiber's name is.
fn grafana_holds(port: u16, password: &str) -> Result<Vec<String>, String> {
    let listed = read(http::call_as(
        "GET",
        port,
        "/api/search?type=dash-db&limit=1000",
        (ADMINISTRATOR, password),
        None,
    ))?;
    Ok(each(&listed, "/uid"))
}

/// Every value a panel of Grafana's reading [`SERIES`] draws, asked as a panel asks.
fn grafana_draws(port: u16, password: &str) -> Result<Vec<f64>, String> {
    let until = now();
    let asked = json!({
        "from": (until.saturating_sub(DRAWN_OVER) * 1000).to_string(),
        "to": (until * 1000).to_string(),
        "queries": [{
            "refId": "A",
            "datasource": { "type": "prometheus", "uid": "lemonfiber" },
            "expr": SERIES,
            "range": true,
            "intervalMs": STEP * 1000,
            "maxDataPoints": DRAWN_OVER / STEP,
        }],
    });
    let drawn = read(http::call_as(
        "POST",
        port,
        "/api/ds/query",
        (ADMINISTRATOR, password),
        Some(&asked.to_string()),
    ))?;
    let frames = drawn
        .pointer("/results/A/frames")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("no chart in {drawn}"))?;
    Ok(frames
        .iter()
        .filter_map(|frame| frame.pointer("/data/values/1")?.as_array())
        .flatten()
        .filter_map(Value::as_f64)
        .collect())
}

/// What Perses answers its administrator signing in with, presented from then on.
fn perses_signed_in(port: u16, password: &str) -> Result<String, String> {
    let account = json!({ "login": ADMINISTRATOR, "password": password });
    let answered = read(http::call(
        "POST",
        port,
        "/api/auth/providers/native/login",
        "",
        Some(&account.to_string()),
    ))
    .map_err(|_| "Perses did not sign its administrator in".to_owned())?;
    answered
        .get("access_token")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "Perses signed its administrator in with no token".to_owned())
}

/// Every dashboard Perses holds, by its name.
fn perses_holds(port: u16, password: &str) -> Result<Vec<String>, String> {
    let token = perses_signed_in(port, password)?;
    let listed = read(http::call_bearing(
        ("GET", port, "/api/v1/dashboards"),
        &token,
        None,
    ))?;
    Ok(each(&listed, "/metadata/name"))
}

/// Every value a panel of Perses' reading [`SERIES`] draws, asked as a panel asks: by a form
/// posted through its datasource.
fn perses_draws(port: u16, password: &str) -> Result<Vec<f64>, String> {
    let token = perses_signed_in(port, password)?;
    let until = now();
    let form = format!(
        "query={SERIES}&start={}&end={until}&step={STEP}",
        until.saturating_sub(DRAWN_OVER)
    );
    let drawn = read(http::call_bearing(
        (
            "POST",
            port,
            "/proxy/globaldatasources/lemonfiber/api/v1/query_range",
        ),
        &token,
        Some(&form),
    ))?;
    let series = drawn
        .pointer("/data/result")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("no chart in {drawn}"))?;
    Ok(series
        .iter()
        .filter_map(|one| one.get("values")?.as_array())
        .flatten()
        .filter_map(|point| point.get(1)?.as_str()?.parse().ok())
        .collect())
}
