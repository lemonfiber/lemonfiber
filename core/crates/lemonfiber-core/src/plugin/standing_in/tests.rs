use std::path::Path;

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_plugin::Manifest;

use super::{refused, stood, unshared, Stood, Told};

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

const PLAIN: &str = r#"{"port": 80, "tls": false, "headers": {}, "answers": [{"method": "GET", "path": "/", "status": 200}]}"#;

const ENCRYPTED: &str = r#"{"port": 443, "tls": true, "headers": {}, "answers": []}"#;

/// The plugin with `added` in its service's table.
fn plugin(added: &str) -> Option<Manifest> {
    Manifest::from_toml(&PLUGIN.replace(
        "media_types = [\"tv\"]\n",
        &format!("media_types = [\"tv\"]\n{added}"),
    ))
    .ok()
}

fn written(at: &Path, file: &str, text: &str) {
    let path = at.join(file);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(path, text);
}

#[test]
fn each_stand_in_is_read_from_beneath_the_source_for_the_service_naming_it() {
    let at = Scratch::new("standing-in-read");
    written(at.path(), "stand-ins/api.sonarr.tv.json", ENCRYPTED);
    written(at.path(), "stand-ins/plain.json", PLAIN);
    let manifest = plugin(
        "stand_ins   = { \"api.sonarr.tv\" = \"stand-ins/api.sonarr.tv.json\", \
         \"mirror.sonarr.tv\" = \"stand-ins/plain.json\" }\ntrusts      = \"/etc/ssl/cert.pem\"\n",
    );
    assert!(manifest.is_some(), "the fixture reads as a manifest");
    let Some(manifest) = manifest else {
        return;
    };

    let read = stood(&manifest, at.path(), &lemonfiber_adapters::Disk);

    let read: Vec<(String, String, u16, bool)> = read
        .unwrap_or_default()
        .into_iter()
        .map(|one| (one.service, one.host, one.stand_in.port, one.stand_in.tls))
        .collect();
    assert_eq!(
        read,
        [
            ("sonarr".to_owned(), "api.sonarr.tv".to_owned(), 443, true),
            (
                "sonarr".to_owned(),
                "mirror.sonarr.tv".to_owned(),
                80,
                false
            ),
        ]
    );
    assert!(refused(&manifest, at.path(), &lemonfiber_adapters::Disk).is_empty());
}

#[test]
fn a_stand_in_absent_unreadable_or_over_tls_with_nothing_trusted_is_refused_naming_it() {
    let at = Scratch::new("standing-in-refused");
    written(at.path(), "tls.json", ENCRYPTED);
    written(at.path(), "odd.json", "{\"port\": 80}");
    let _ = std::fs::create_dir_all(at.path().join("folder.json"));
    let manifest = plugin(
        "stand_ins   = { \"a.sonarr.tv\" = \"tls.json\", \"b.sonarr.tv\" = \"odd.json\", \
         \"c.sonarr.tv\" = \"gone.json\", \"d.sonarr.tv\" = \"folder.json\", \
         \"e.sonarr.tv\" = \"../above.json\" }\n",
    );
    assert!(manifest.is_some(), "the fixture reads as a manifest");
    let Some(manifest) = manifest else {
        return;
    };

    let said: Vec<String> = refused(&manifest, at.path(), &lemonfiber_adapters::Disk)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(
        said.len(),
        4,
        "the one above the source is the manifest's: {said:?}"
    );
    for words in [
        "a.sonarr.tv over TLS, and the service names no trusts",
        "b.sonarr.tv with odd.json, which is not a stand-in",
        "c.sonarr.tv with gone.json, which is not there",
        "d.sonarr.tv with folder.json, which is reached through a link or is not a plain file",
    ] {
        assert!(
            said.iter()
                .any(|one| one.contains("service sonarr.stand_ins") && one.contains(words)),
            "{words}: {said:?}"
        );
    }
}

#[test]
fn each_variable_its_service_is_told_a_stand_in_s_address_in_is_read_with_that_address() {
    let at = Scratch::new("standing-in-told");
    written(at.path(), "api.json", ENCRYPTED);
    written(at.path(), "plain.json", PLAIN);
    let manifest = plugin(
        "stand_ins   = { \"api.sonarr.tv\" = \"api.json\", \"mirror.sonarr.tv\" = \"plain.json\" }\n\
         trusts      = \"/etc/ssl/cert.pem\"\n\
         stand_in_env = { API_URL = \"api.sonarr.tv\", MIRROR_URL = \"mirror.sonarr.tv\", \
         MIRROR_AGAIN = \"mirror.sonarr.tv\" }\n",
    );
    assert!(manifest.is_some(), "the fixture reads as a manifest");
    let Some(manifest) = manifest else {
        return;
    };

    let read: Vec<(String, Vec<Told>)> = stood(&manifest, at.path(), &lemonfiber_adapters::Disk)
        .unwrap_or_default()
        .into_iter()
        .map(|one| (one.address(), one.told))
        .collect();

    let told = |name: &str| Told {
        service: "sonarr".to_owned(),
        name: name.to_owned(),
    };
    assert_eq!(
        read,
        [
            (
                "https://api.sonarr.tv:443".to_owned(),
                vec![told("API_URL")]
            ),
            (
                "http://mirror.sonarr.tv:80".to_owned(),
                vec![told("MIRROR_AGAIN"), told("MIRROR_URL")]
            ),
        ]
    );
}

#[test]
fn no_service_lemonfiber_installs_is_written_with_what_stands_in_or_what_it_trusts() {
    let plain = plugin("");
    let standing = plugin(
        "stand_ins   = { \"skyhook.sonarr.tv\" = \"stand-ins/skyhook.json\" }\n\
         trusts      = \"/etc/ssl/cert.pem\"\n\
         stand_in_env = { SKYHOOK_URL = \"skyhook.sonarr.tv\" }\n",
    );
    assert!(
        plain.is_some() && standing.is_some(),
        "both read as manifests"
    );
    let (Some(plain), Some(standing)) = (plain, standing) else {
        return;
    };

    assert_eq!(
        crate::plugin::installed::Installed::of(&standing),
        crate::plugin::installed::Installed::of(&plain)
    );
}

#[test]
fn hosts_on_one_port_one_over_tls_and_one_in_the_clear_are_refused_naming_both() {
    let at = Scratch::new("standing-in-mixed");
    written(at.path(), "tls.json", ENCRYPTED);
    written(
        at.path(),
        "clear.json",
        &PLAIN.replace(
            "\"port\": 80, \"tls\": false",
            "\"port\": 443, \"tls\": false",
        ),
    );
    let manifest = plugin(
        "stand_ins   = { \"api.sonarr.tv\" = \"tls.json\", \"mirror.sonarr.tv\" = \"clear.json\" }\n\
         trusts      = \"/etc/ssl/cert.pem\"\n",
    );
    assert!(manifest.is_some(), "the fixture reads as a manifest");
    let Some(manifest) = manifest else {
        return;
    };

    let said: Vec<String> = refused(&manifest, at.path(), &lemonfiber_adapters::Disk)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said.iter()
            .all(|one| one.contains("service sonarr.stand_ins")
                && one.contains(
                    "stands in for api.sonarr.tv over TLS and mirror.sonarr.tv in the clear on \
                 port 443, which one port does not answer both ways"
                )),
        "{said:?}"
    );
}

#[test]
fn hosts_on_one_port_all_over_tls_are_read_as_named() {
    let at = Scratch::new("standing-in-shared");
    written(at.path(), "api.json", ENCRYPTED);
    written(at.path(), "update.json", ENCRYPTED);
    let manifest = plugin(
        "stand_ins   = { \"api.radarr.video\" = \"api.json\", \"radarr.servarr.com\" = \
         \"update.json\" }\ntrusts      = \"/etc/ssl/cert.pem\"\n",
    );
    assert!(manifest.is_some(), "the fixture reads as a manifest");
    let Some(manifest) = manifest else {
        return;
    };

    let read = stood(&manifest, at.path(), &lemonfiber_adapters::Disk);

    assert_eq!(read.map(|read| read.len()), Ok(2));
}

/// `host` stood in for by `service` with `stand_in`.
fn standing(service: &str, host: &str, stand_in: &str) -> Option<Stood> {
    Some(Stood {
        service: service.to_owned(),
        host: host.to_owned(),
        stand_in: lemonfiber_plugin::standing_in::read(stand_in.as_bytes()).ok()?,
        trusts: Some("/etc/ssl/cert.pem".to_owned()),
        told: Vec::new(),
    })
}

#[test]
fn a_host_two_services_stand_in_for_on_one_port_is_refused_only_where_they_differ() {
    let other = ENCRYPTED.replace("\"headers\": {}", "\"headers\": {\"X-Other\": \"1\"}");
    let alike = [
        standing("sonarr", "api.sonarr.tv", ENCRYPTED),
        standing("sonarr-adapter", "API.sonarr.tv", ENCRYPTED),
    ];
    let differing = [
        standing("sonarr", "api.sonarr.tv", ENCRYPTED),
        standing("sonarr-adapter", "api.sonarr.tv", &other),
    ];
    assert!(
        alike.iter().chain(&differing).all(Option::is_some),
        "the fixtures read as stand-ins"
    );
    let alike: Vec<Stood> = alike.into_iter().flatten().collect();
    let differing: Vec<Stood> = differing.into_iter().flatten().collect();

    let said: Vec<String> = unshared(&differing)
        .iter()
        .map(ToString::to_string)
        .collect();

    assert!(unshared(&alike).is_empty());
    assert_eq!(
        said,
        [
            "service sonarr-adapter.stand_ins: stands in for api.sonarr.tv on port 443 other than \
          service sonarr stands in for it"
                .to_owned()
        ]
    );
}

#[test]
fn one_host_stood_in_for_on_two_ports_over_tls_on_one_and_in_the_clear_on_the_other_is_held() {
    let apart = [
        standing("plex", "plex.tv", ENCRYPTED),
        standing("plex-adapter", "plex.tv", PLAIN),
    ];
    assert!(
        apart.iter().all(Option::is_some),
        "the fixtures read as stand-ins"
    );
    let apart: Vec<Stood> = apart.into_iter().flatten().collect();

    assert!(unshared(&apart).is_empty(), "{:?}", unshared(&apart));
}

#[test]
fn a_host_a_host_beneath_a_suffix_on_its_port_stands_for_too_is_refused_and_held_elsewhere() {
    let beneath = [
        standing("plex", "*.hash.plex.direct", ENCRYPTED),
        standing("plex", "10-0-0-5.hash.plex.direct", ENCRYPTED),
        standing("plex", "*.other.plex.direct", ENCRYPTED),
        standing("plex", "a.b.hash.plex.direct", ENCRYPTED),
    ];
    let elsewhere = [
        standing("plex", "*.hash.plex.direct", ENCRYPTED),
        standing(
            "plex",
            "10-0-0-5.hash.plex.direct",
            &ENCRYPTED.replace("443", "8443"),
        ),
    ];
    assert!(
        beneath.iter().chain(&elsewhere).all(Option::is_some),
        "the fixtures read as stand-ins"
    );
    let beneath: Vec<Stood> = beneath.into_iter().flatten().collect();
    let elsewhere: Vec<Stood> = elsewhere.into_iter().flatten().collect();

    let said: Vec<String> = unshared(&beneath).iter().map(ToString::to_string).collect();

    assert_eq!(
        said,
        [
            "service plex.stand_ins: stands in for 10-0-0-5.hash.plex.direct on port 443, which \
             *.hash.plex.direct on that port stands for too"
                .to_owned()
        ]
    );
    assert!(
        unshared(&elsewhere).is_empty(),
        "{:?}",
        unshared(&elsewhere)
    );
}
