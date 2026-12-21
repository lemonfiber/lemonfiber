use lemonfiber_plugin::Manifest;

use super::discovered;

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

#[test]
fn a_service_declaring_discovery_is_handed_each_entry_by_its_kind() {
    let manifest = plugin(Some(
        r#"{ udp = ["239.255.255.250:1900", "255.255.255.255:65001"], igmp = ["224.0.0.22"] }"#,
    ));
    assert_eq!(
        manifest.as_ref().map(discovered),
        Some(
            [(
                "sonarr".to_owned(),
                "igmp:224.0.0.22,udp:239.255.255.250:1900,udp:255.255.255.255:65001".to_owned()
            )]
            .into_iter()
            .collect()
        )
    );
}

#[test]
fn a_service_declaring_none_is_handed_nothing() {
    assert_eq!(
        plugin(None).as_ref().map(discovered),
        Some(super::Discovered::new())
    );
    assert_eq!(
        plugin(Some("{}")).as_ref().map(discovered),
        Some(super::Discovered::new())
    );
}

#[test]
fn a_service_in_the_network_of_the_one_it_fronts_is_handed_to_that_one_s_fence() {
    let service = PLUGIN
        .split("[[service]]")
        .nth(1)
        .unwrap_or_default()
        .replace(
            "id          = \"sonarr\"",
            "id          = \"sonarr-adapter\"",
        )
        .replace("replaces    = \"sonarr\"\n", "");
    let adapter = |network: &str| {
        format!(
            "[[service]]{service}fronts      = \"sonarr\"\n{network}discovery   = {{ udp = \
             [\"224.0.0.251:5353\", \"239.255.255.250:1900\"] }}\n"
        )
    };
    let manifest = |network: &str| {
        Manifest::from_toml(&format!(
            "{}{}",
            PLUGIN.replace(
                "media_types = [\"tv\"]\n",
                "media_types = [\"tv\"]\ndiscovery = { udp = [\"239.255.255.250:1900\"] }\n"
            ),
            adapter(network)
        ))
        .ok()
    };
    assert_eq!(
        manifest("network     = { fronted = true }\n")
            .as_ref()
            .map(discovered),
        Some(
            [(
                "sonarr".to_owned(),
                "udp:224.0.0.251:5353,udp:239.255.255.250:1900".to_owned()
            )]
            .into_iter()
            .collect()
        )
    );
    assert_eq!(
        manifest("")
            .as_ref()
            .map(discovered)
            .map(|held| held.into_keys().collect::<Vec<_>>()),
        Some(vec!["sonarr".to_owned(), "sonarr-adapter".to_owned()])
    );
}
