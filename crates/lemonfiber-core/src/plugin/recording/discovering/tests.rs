use std::collections::BTreeMap;

use lemonfiber_plugin::Manifest;

use super::{discovered, dropped};

const PLUGIN: &str = r#"
schema_version = 1

[plugin]
id          = "sonarr"
name        = "Sonarr"
version     = "1.0.0"
description = "Watches for new episodes and fetches them"
without_it  = "Find and download episodes yourself"
upstream    = "https://github.com/Sonarr/Sonarr"
license     = "GPL-3.0-only"
forms       = ["tv", "auto", "full"]

[[service]]
id          = "sonarr"
name        = "Sonarr"
image       = "lscr.io/linuxserver/sonarr"
digest      = "sha256:dffc730adcb8b4f4342792fbb27fcad9c62fb8660523f2aeb082416980d7fe0c"
tag         = "4.0.20.3014-ls327"
port        = 8989
bind        = "loopback"
listens     = 8989
health      = { kind = "http", path = "/ping", timeout_s = 2 }
criticality = "core"
memory_mib  = 300
reaches     = "television metadata providers"
asks_for    = "Reads series, season and episode information."
takes_data  = true
user_mode   = "puid-env"
media_types = ["tv"]
replaces    = "sonarr"

"#;

/// The plugin, its service declaring `discovery` where it is given.
fn plugin(discovery: Option<&str>) -> Option<Manifest> {
    Manifest::from_toml(&PLUGIN.replace(
        "media_types = [\"tv\"]\n",
        &format!(
            "media_types = [\"tv\"]\n{}",
            discovery.map(|said| format!("discovery = {said}\n")).unwrap_or_default()
        ),
    ))
    .ok()
}

/// What each fence of a run of `manifest` starting `running` drops.
fn dropping(manifest: Option<&Manifest>, running: &[&str]) -> Option<BTreeMap<String, String>> {
    manifest.map(|manifest| dropped(&discovered(manifest), running))
}

/// `held`, as what each fence drops is held.
fn held(held: &[(&str, &str)]) -> BTreeMap<String, String> {
    held.iter()
        .map(|(holder, entries)| ((*holder).to_owned(), (*entries).to_owned()))
        .collect()
}

#[test]
fn a_service_declaring_discovery_is_handed_each_entry_by_its_kind() {
    let manifest = plugin(Some(
        r#"{ udp = ["239.255.255.250:1900", "255.255.255.255:65001"], igmp = ["224.0.0.22"] }"#,
    ));
    assert_eq!(
        dropping(manifest.as_ref(), &["sonarr"]),
        Some(held(&[(
            "sonarr",
            "igmp:224.0.0.22,udp:239.255.255.250:1900,udp:255.255.255.255:65001"
        )]))
    );
}

#[test]
fn a_service_declaring_none_is_handed_nothing() {
    assert_eq!(
        dropping(plugin(None).as_ref(), &["sonarr"]),
        Some(held(&[]))
    );
    assert_eq!(
        dropping(plugin(Some("{}")).as_ref(), &["sonarr"]),
        Some(held(&[]))
    );
    assert_eq!(
        dropping(plugin(Some("{ udp = [] }")).as_ref(), &["sonarr"]),
        Some(held(&[]))
    );
}

/// The plugin declaring SSDP, and an adapter fronting its service that declares mDNS beside
/// it, with `network` in the adapter's table.
fn fronted(network: &str) -> Option<Manifest> {
    let service = PLUGIN
        .split("[[service]]")
        .nth(1)
        .unwrap_or_default()
        .replace(
            "id          = \"sonarr\"",
            "id          = \"sonarr-adapter\"",
        )
        .replace("replaces    = \"sonarr\"\n", "");
    Manifest::from_toml(&format!(
        "{}[[service]]{service}fronts      = \"sonarr\"\n{network}discovery   = {{ udp = \
         [\"224.0.0.251:5353\", \"239.255.255.250:1900\"] }}\n",
        PLUGIN.replace(
            "media_types = [\"tv\"]\n",
            "media_types = [\"tv\"]\ndiscovery = { udp = [\"239.255.255.250:1900\"] }\n"
        )
    ))
    .ok()
}

#[test]
fn a_service_in_the_network_of_the_one_it_fronts_is_handed_to_that_one_s_fence_where_both_run() {
    let inside = fronted("network     = { fronted = true }\n");
    let own = "udp:239.255.255.250:1900";
    let both = "udp:224.0.0.251:5353,udp:239.255.255.250:1900";
    assert_eq!(
        dropping(inside.as_ref(), &["sonarr", "sonarr-adapter"]),
        Some(held(&[("sonarr", both)]))
    );
    assert_eq!(
        dropping(inside.as_ref(), &["sonarr"]),
        Some(held(&[("sonarr", own)]))
    );
    assert_eq!(
        dropping(inside.as_ref(), &["sonarr-adapter"]),
        Some(held(&[("sonarr-adapter", both)]))
    );
    assert_eq!(
        dropping(fronted("").as_ref(), &["sonarr", "sonarr-adapter"]),
        Some(held(&[("sonarr", own), ("sonarr-adapter", both)]))
    );
}
