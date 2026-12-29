//! An indexer source standing in: Jackett put in Trackarr's place once the stack is first
//! seeded, given the site as its operator gives it one, handed to the stack's indexer by
//! the core's wiring pass alone, the household's request carried through it to a grab, and
//! the plugin removed, after which the wiring pass takes it back out of the indexer.
//!
//! Jackett lists no site that answers Torznab as it is, so the site is given to it as a
//! definition of its own: written where Jackett reads the definitions its operator adds,
//! Jackett started again to read it, and the site then configured through Jackett's web
//! interface.

use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::Duration;

use lemonfiber_contract::capabilities::indexer::SOURCE_TAG;

use super::core::{strings_under, Core};
use super::site::{Release, Site, KEY};
use super::{
    container, gateway, grabbed, http, indexer, member_asked, services_in, started, step, undone,
    waited, Asked, Substitution, TORRENT,
};

/// The plugin standing in, and its service the site is given to.
pub const PLUGIN: &str = "jackett";

/// The credential the password on Jackett's web interface is held under.
const PASSWORD: &str = "jackett:admin-password";

/// Where Jackett reads each definition its operator adds as it starts: beneath the folder
/// its image names as the home of its configuration (`XDG_CONFIG_HOME`).
const DEFINITIONS: &str = "/config/cardigann/definitions";

/// The id the site is defined and configured under in Jackett.
const DEFINED: &str = "lemonfiber-arm";

/// Where Jackett signs a browser in to its web interface.
const SIGN_IN: &str = "/UI/Dashboard";

/// Where Jackett reads and takes an indexer's configuration, around the indexer's id.
const CONFIGURED: (&str, &str) = ("/api/v2.0/indexers/", "/config");

/// Where Jackett answers whether it is up.
const HEALTH: &str = "/health";

/// How long Jackett may take to start again.
const RESTARTED_WITHIN: Duration = Duration::from_secs(180);

/// The Torznab API Jackett serves for every indexer it holds at once.
const TORZNAB: &str = "/api/v2.0/indexers/all/results/torznab";

/// What the indexer search lists its indexers and its tags at.
const LISTED: (&str, &str) = ("/api/v1/indexer", "/api/v1/tag");

/// Run `asked` live through a stack this build sets up beneath `root`, downloading
/// torrents, with `substitution` put in place once it is first seeded.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &std::path::Path, asked: &Asked, substitution: &Substitution) {
    let site = Site::serving(Release {
        title: asked.release.to_owned(),
        category: asked.category,
        size: asked.size,
        carried: TORRENT.carried,
        nzb: None,
    });
    let Some(core) = started(
        root,
        asked.forms,
        TORRENT.protocol,
        std::slice::from_ref(substitution),
    ) else {
        return;
    };
    let gateway = gateway(PLUGIN);
    assert!(
        gateway.is_some(),
        "no gateway reaches this machine from {PLUGIN}"
    );
    let Some(gateway) = gateway else {
        return;
    };
    let given = site_given(
        &core,
        substitution,
        &format!("http://{gateway}:{}/", site.port),
    );
    assert!(given.is_ok(), "{given:?}");
    step(&core.run(&["seed"], ""), "seed after the site");
    let Some((key, port)) = indexer(&core) else {
        return;
    };
    let named = format!("lemonfiber: {PLUGIN}/{PLUGIN}");
    let held = indexers(&key, port);
    assert!(
        held.as_ref().is_ok_and(|held| {
            held.iter().filter(|one| one.name == named).count() == 1
                && held
                    .iter()
                    .any(|one| one.name == named && one.tagged && one.at.contains(TORZNAB))
        }),
        "the indexer holds {held:?}, not {named} once, under {SOURCE_TAG}, at {PLUGIN}'s \
         Torznab API"
    );

    member_asked(&core, asked);
    grabbed(&core, &site, asked);

    undone(&core);
    let removed = core.agreed(&["plugin", "remove", PLUGIN]);
    let listed = core.run(&["plugin", "installed"], "");
    step(&listed, "plugin installed");
    assert!(
        !strings_under(&listed.said, "plugin")
            .iter()
            .any(|one| one == PLUGIN),
        "{PLUGIN} is still installed:\n{}",
        removed.printed
    );
    step(&core.run(&["seed"], ""), "seed after the removal");
    let held = indexers(&key, port);
    assert!(
        held.as_ref()
            .is_ok_and(|held| held.iter().all(|one| one.name != named)),
        "the indexer still holds {named}: {held:?}"
    );
}

/// The site at `site` given to the `substitution` put in place, as Jackett's operator gives
/// it one: its definition written where Jackett reads it, Jackett started again, and the
/// site configured through Jackett's web interface, signed in with the password lemonfiber
/// minted for it.
///
/// # Errors
///
/// Where any of those steps does not come to what it should, with what was said.
fn site_given(core: &Core, substitution: &Substitution, site: &str) -> Result<(), String> {
    let port = substitution
        .tree
        .as_deref()
        .map(services_in)
        .and_then(|services| {
            services
                .iter()
                .find(|one| one.get("id").and_then(toml::Value::as_str) == Some(PLUGIN))
                .and_then(|one| one.get("port")?.as_integer())
        })
        .and_then(|port| u16::try_from(port).ok())
        .ok_or_else(|| format!("{substitution:?} names no port for {PLUGIN}"))?;
    let inside = container(PLUGIN);
    let mut writing = Command::new("docker")
        .args([
            "exec",
            "-i",
            &inside,
            "sh",
            "-c",
            &format!("mkdir -p {DEFINITIONS} && cat > {DEFINITIONS}/{DEFINED}.yml"),
        ])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|why| format!("docker exec {inside}: {why}"))?;
    if let Some(mut input) = writing.stdin.take() {
        input
            .write_all(definition(site).as_bytes())
            .map_err(|why| format!("writing the definition: {why}"))?;
    }
    let wrote = writing
        .wait()
        .map_err(|why| format!("docker exec {inside}: {why}"))?;
    if !wrote.success() {
        return Err(format!("writing the definition into {inside}: {wrote}"));
    }
    let restarted = Command::new("docker")
        .args(["restart", &inside])
        .status()
        .map_err(|why| format!("docker restart {inside}: {why}"))?;
    if !restarted.success() {
        return Err(format!("docker restart {inside}: {restarted}"));
    }
    if !waited(RESTARTED_WITHIN, || {
        http::call("GET", port, HEALTH, "", None).is_ok_and(|answered| answered.status == 200)
    }) {
        return Err(format!(
            "{PLUGIN} did not answer on {HEALTH} once started again"
        ));
    }
    let revealed = core.run(&["credentials", "--reveal", PASSWORD, "--confirm"], "");
    let password = strings_under(&revealed.said, "value")
        .into_iter()
        .next()
        .ok_or_else(|| format!("{PASSWORD} is not revealed:\n{}", revealed.printed))?;
    let cookie = http::signed_in(port, SIGN_IN, &format!("password={}", encoded(&password)))?;
    let at = format!("{}{DEFINED}{}", CONFIGURED.0, CONFIGURED.1);
    let read = http::call_signed_in("GET", port, &at, &cookie, None)?;
    if read.status != 200 {
        return Err(format!("{at}: {}: {}", read.status, read.body));
    }
    let mut settings: serde_json::Value =
        serde_json::from_str(&read.body).map_err(|why| format!("{why}: {}", read.body))?;
    let linked = settings
        .as_array_mut()
        .into_iter()
        .flatten()
        .find(|one| one.get("id").and_then(serde_json::Value::as_str) == Some("sitelink"))
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| format!("no site link among {}", read.body))?;
    linked.insert("value".to_owned(), site.into());
    let taken = http::call_signed_in("POST", port, &at, &cookie, Some(&settings.to_string()))?;
    if taken.status / 100 == 2 {
        Ok(())
    } else {
        Err(format!("{at}: {}: {}", taken.status, taken.body))
    }
}

/// One indexer the indexer search holds.
#[derive(Debug)]
struct Held {
    /// Its name.
    name: String,
    /// The address it searches: the base address and the path of the API beneath it.
    at: String,
    /// Whether it carries the core's tag.
    tagged: bool,
}

/// Every indexer the indexer search at `port`, asked with `key`, holds.
///
/// # Errors
///
/// Where its indexers or its tags cannot be read.
fn indexers(key: &str, port: u16) -> Result<Vec<Held>, String> {
    let listed = |path: &str| -> Result<Vec<serde_json::Value>, String> {
        let answered = http::call("GET", port, path, key, None)?;
        serde_json::from_str::<Vec<serde_json::Value>>(&answered.body)
            .map_err(|why| format!("{path}: {}: {why}: {}", answered.status, answered.body))
    };
    let tag = listed(LISTED.1)?
        .iter()
        .find(|one| one.get("label").and_then(serde_json::Value::as_str) == Some(SOURCE_TAG))
        .and_then(|one| one.get("id").and_then(serde_json::Value::as_i64));
    Ok(listed(LISTED.0)?
        .iter()
        .map(|one| {
            let field = |named: &str| {
                one.get("fields")
                    .and_then(serde_json::Value::as_array)
                    .into_iter()
                    .flatten()
                    .find(|field| {
                        field.get("name").and_then(serde_json::Value::as_str) == Some(named)
                    })
                    .and_then(|field| field.get("value").and_then(serde_json::Value::as_str))
                    .unwrap_or_default()
            };
            Held {
                name: one
                    .get("name")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
                at: format!("{}{}", field("baseUrl"), field("apiPath")),
                tagged: tag.is_some_and(|tag| {
                    one.get("tags")
                        .and_then(serde_json::Value::as_array)
                        .is_some_and(|tags| tags.iter().any(|one| one.as_i64() == Some(tag)))
                }),
            }
        })
        .collect())
}

/// The definition Jackett reads the site at `site` by: searched with the key the site
/// answers to, each release read out of the Torznab feed it answers with.
fn definition(site: &str) -> String {
    format!(
        r#"---
id: {DEFINED}
name: lemonfiber arm
description: "The indexer site a substitutes arm serves"
language: en-US
type: public
encoding: UTF-8
links:
  - {site}

caps:
  categorymappings:
    - {{id: 2000, cat: Movies, desc: "Movies"}}
    - {{id: 3000, cat: Audio, desc: "Audio"}}
    - {{id: 5000, cat: TV, desc: "TV"}}
    - {{id: 7020, cat: Books/EBook, desc: "EBook"}}

  modes:
    search: [q]
    tv-search: [q, season, ep]
    movie-search: [q]
    music-search: [q]
    book-search: [q]

settings:
  - name: info
    type: info
    label: About this site
    default: "The indexer site a substitutes arm serves"

search:
  paths:
    - path: api
      response:
        type: xml
  inputs:
    t: search
    q: "{{{{ .Keywords }}}}"
    apikey: {KEY}

  rows:
    selector: rss > channel > item

  fields:
    category:
      selector: "[name=category]"
      attribute: value
    title:
      selector: title
    details:
      text: /
    download:
      selector: enclosure
      attribute: url
    date:
      selector: pubDate
    size:
      selector: "[name=size]"
      attribute: value
    seeders:
      selector: "[name=seeders]"
      attribute: value
    leechers:
      selector: "[name=peers]"
      attribute: value
    downloadvolumefactor:
      text: 0
    uploadvolumefactor:
      text: 1
"#
    )
}

/// `value` as a form field carries it: every byte but the unreserved ones written as `%XX`.
fn encoded(value: &str) -> String {
    value
        .bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}
