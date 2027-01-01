//! Every plugin the bundle pins answers every case of the contracts it speaks, and the
//! build's check names each case one does not.

use std::path::{Path, PathBuf};

#[path = "../build/conforming.rs"]
mod conforming;

const COPIES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/plugins/bundle/plugins"
);

/// A plugin whose copy speaks one contract.
const SPEAKER: &str = "unpackerr";

/// The pinned plugins whose adapter does not say yet what it offers of the contracts it speaks.
const UNSTATED: &[&str] = &[
    "audiobookshelf",
    "autobrr",
    "bazarr",
    "bindery",
    "byparr",
    "caddy",
    "calibre-web-automated",
    "configarr",
    "cross-seed",
    "dashy",
    "decline",
    "door",
    "emby",
    "flaresolverr",
    "gatus",
    "gluetun",
    "homepage",
    "jellyfin",
    "komga",
    "lidarr",
    "medusa",
    "navidrome",
    "nzbget",
    "nzbhydra2",
    "prowlarr",
    "qbittorrent",
    "radarr",
    "recyclarr",
    "request-gate",
    "sabnzbd",
    "seerr",
    "sonarr",
    "trackarr",
    "traefik",
    "transmission",
    "unpackerr",
    "uptime-kuma",
];

/// `from`, file for file, at `to`.
fn copied(from: &Path, to: &Path) {
    let _ = std::fs::create_dir_all(to);
    for entry in std::fs::read_dir(from).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            copied(&path, &to.join(entry.file_name()));
        } else {
            let _ = std::fs::copy(&path, to.join(entry.file_name()));
        }
    }
}

/// A directory of copies of this test's own, holding [`SPEAKER`]'s.
fn copies(tag: &str) -> PathBuf {
    let at = std::env::temp_dir()
        .join("lemonfiber-bundled-tests")
        .join(format!("conforming-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    copied(&Path::new(COPIES).join(SPEAKER), &at.join(SPEAKER));
    at
}

#[test]
fn every_plugin_the_bundle_pins_answers_every_case_of_the_contracts_it_speaks() {
    let pinned = lemonfiber_bundled::PINNED
        .iter()
        .map(|one| one.first_party.plugin);

    assert_eq!(
        conforming::unpassed(Path::new(COPIES), pinned),
        Vec::<String>::new()
    );
}

/// The recordings the judge passes over are ones a pinned plugin still carries: once none does,
/// the list of them has to go.
#[test]
fn a_pinned_plugin_still_carries_each_recording_that_is_passed_over() {
    for left in lemonfiber_conformance::LEFT {
        let carried = lemonfiber_bundled::PINNED.iter().any(|one| {
            Path::new(COPIES)
                .join(one.first_party.plugin)
                .join("conformance")
                .join(left)
                .is_file()
        });

        assert!(
            carried,
            "no pinned plugin carries {left}: take it out of lemonfiber_conformance::LEFT"
        );
    }
}

#[test]
fn a_case_no_recording_answers_or_one_that_fails_is_named_and_a_missing_copy_too() {
    let at = copies("unpassed");
    let cases = at
        .join(SPEAKER)
        .join("conformance")
        .join("archive.extract@1");
    let _ = std::fs::remove_file(cases.join("watch-answers.json"));
    let _ = std::fs::write(cases.join("working-answers.json"), "not a recording");

    let unpassed = conforming::unpassed(&at, [SPEAKER, "nowhere"]);

    assert_eq!(unpassed.len(), 3, "{unpassed:?}");
    assert!(unpassed
        .iter()
        .any(|one| one == "unpackerr archive.extract@1/watch-answers — no recording answers it"));
    assert!(
        unpassed
            .iter()
            .any(|one| one.starts_with("unpackerr archive.extract@1/working-answers — unproven:"))
    );
    assert!(
        unpassed
            .iter()
            .any(|one| one.starts_with("nowhere: ") && one.contains("could not be read"))
    );
}

#[test]
fn an_answer_outside_the_contract_fails_the_build_saying_why() {
    let at = copies("failing");
    let case = at
        .join(SPEAKER)
        .join("conformance")
        .join("archive.extract@1")
        .join("watch-answers.json");
    let recorded = std::fs::read_to_string(&case).unwrap_or_default();
    let mut answer: serde_json::Value = serde_json::from_str(&recorded).unwrap_or_default();
    if let Some(response) = answer.get_mut("response") {
        *response = serde_json::json!({ "status": 200, "json": 7 });
    }
    let _ = std::fs::write(&case, answer.to_string());

    let unpassed = conforming::unpassed(&at, [SPEAKER]);

    assert!(
        matches!(&unpassed[..], [one] if one.starts_with("unpackerr archive.extract@1/watch-answers — failed:")),
        "{unpassed:?}"
    );
}

/// Whether a service of `plugin`'s copy speaks a contract, and whether each that does says what
/// it offers.
fn speaks_and_states(plugin: &str) -> (bool, bool) {
    let text = std::fs::read_to_string(
        Path::new(COPIES)
            .join(plugin)
            .join(lemonfiber_bundle::MANIFEST),
    )
    .unwrap_or_default();
    let manifest: toml::Table = toml::from_str(&text).unwrap_or_default();
    let speaking: Vec<&toml::Value> = manifest
        .get("service")
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter(|service| {
            service
                .get("speaks")
                .and_then(toml::Value::as_array)
                .is_some_and(|speaks| !speaks.is_empty())
        })
        .collect();
    (
        !speaking.is_empty(),
        speaking
            .iter()
            .all(|service| service.get("offers").is_some()),
    )
}

/// Every pinned plugin whose adapter speaks says what it offers, but for the ones listed, and
/// each of those does not: once one does, it leaves the list, and once none is left the list
/// goes.
#[test]
fn every_pinned_adapter_says_what_it_offers_but_for_the_ones_listed() {
    let unstated: Vec<&str> = lemonfiber_bundled::PINNED
        .iter()
        .map(|one| one.first_party.plugin)
        .filter(|plugin| matches!(speaks_and_states(plugin), (true, false)))
        .collect();
    let (mut unstated, mut listed) = (unstated, UNSTATED.to_vec());
    unstated.sort_unstable();
    listed.sort_unstable();

    assert_eq!(unstated, listed);
    assert!(!listed.is_empty(), "take UNSTATED out");
}

/// The build's own reading of a copy's manifest holds its recordings to what it says it offers,
/// and names one whose `offers` does not read.
#[test]
fn what_a_copy_says_it_offers_is_held_to_its_recordings_when_the_build_reads_it() {
    let offering = |tag: &str, offers: &str| {
        let at = copies(tag);
        let manifest = at.join(SPEAKER).join(lemonfiber_bundle::MANIFEST);
        let text = std::fs::read_to_string(&manifest).unwrap_or_default();
        let said: Vec<String> = text
            .lines()
            .map(|line| {
                if line.starts_with("speaks ") {
                    format!("{line}\noffers = {offers}")
                } else {
                    line.to_owned()
                }
            })
            .collect();
        let _ = std::fs::write(&manifest, said.join("\n"));
        conforming::unpassed(&at, [SPEAKER])
    };

    let whole = r#"{ "archive.extract@1" = { operations = ["watch", "working"] } }"#;
    assert_eq!(offering("offers-whole", whole), Vec::<String>::new());
    let less = offering(
        "offers-less",
        r#"{ "archive.extract@1" = { operations = ["working"] } }"#,
    );
    assert!(
        matches!(&less[..], [one] if one.contains("watch-answers") && one.contains("does not say it offers")),
        "{less:?}"
    );
    let unread = offering("offers-unread", "7");
    assert!(
        matches!(&unread[..], [one] if one.contains("does not read")),
        "{unread:?}"
    );
}
