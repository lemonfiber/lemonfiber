use base64::Engine as _;
use lemonfiber_fixtures::http::Answer;
use lemonfiber_fixtures::serving::Serves;

use super::rehearsing::rehearsing;
use super::{
    FRONTED, WATCH, WATCHING, adapter, answering, engine, failed_at, fetching, json_at, recorded,
    source,
};

const DECLARED: &str = r#"
[service.env]
REGION = { setting = "jellyfin:region", default = "", recorded_with = "eu" }
TOKEN  = { secret = "tunnel-token" }
"#;

const SECRET: &str = r#"
[[secret]]
id            = "tunnel-token"
of            = "jellyfin"
why           = "Reach the tunnel the server sits behind"
recorded_with = "a-documented-token"
"#;

fn standing_in() -> String {
    FRONTED.replacen(
        "\n[[service]]\nid          = \"jellyfin-adapter\"",
        &format!("{DECLARED}\n[[service]]\nid          = \"jellyfin-adapter\""),
        1,
    ) + SECRET
}

#[tokio::test]
async fn an_upstream_fronted_by_an_adapter_is_served_the_stand_ins_its_manifest_declares() {
    let at = source("fronted-standing-in", &standing_in());
    let serving = engine();
    let _ = recorded(&at, &serving, &answering(), Some(7)).await;
    let asked = serving.asked();
    let env = asked
        .first()
        .map(|served| served.env.clone())
        .unwrap_or_default();
    for given in ["REGION=eu", "TOKEN=a-documented-token"] {
        assert!(
            env.contains(&given.to_owned()),
            "{} is given its stand-in",
            given.split('=').next().unwrap_or_default()
        );
    }
    assert_eq!(
        env.iter().filter(|one| one.starts_with("TOKEN=")).count(),
        1,
        "a secret stood in for is given once"
    );
}

const MIRROR: &str = r#"{ "port": 80, "tls": false, "headers": {}, "answers": [] }"#;

#[tokio::test]
async fn an_adapter_is_told_the_address_of_its_upstream_s_stand_in_and_its_upstream_is_not() {
    let manifest = FRONTED
        .replacen(
            "replaces    = \"jellyfin\"\n",
            "replaces    = \"jellyfin\"\nstand_ins   = { \"mirror.jellyfin.org\" = \"mirror.json\" }\n",
            1,
        )
        .replacen(
            "fronts      = \"jellyfin\"\n",
            "fronts      = \"jellyfin\"\nstand_in_env = { MIRROR_URL = \"mirror.jellyfin.org\" }\n",
            1,
        );
    let at = source("fronted-told", &manifest);
    let _ = std::fs::write(at.join("mirror.json"), MIRROR);
    let serving = engine();
    let _ = recorded(&at, &serving, &answering(), Some(7)).await;
    let asked = serving.asked();
    let told = "MIRROR_URL=http://mirror.jellyfin.org:80".to_owned();
    let adapter = asked
        .iter()
        .find(|served| served.image.contains("jellyfin-adapter"));
    assert!(
        adapter.is_some_and(|adapter| adapter.env.contains(&told)),
        "{asked:?}"
    );
    assert!(
        asked
            .iter()
            .filter(|served| !served.image.contains("jellyfin-adapter"))
            .all(|served| !served.env.iter().any(|one| one.starts_with("MIRROR_URL="))),
        "{asked:?}"
    );
}

/// The environment each container of `serving` was given, by the name it answers to.
fn given(serving: &Serves, alias: &str) -> Vec<String> {
    serving
        .asked()
        .into_iter()
        .find(|served| served.alias == alias)
        .map(|served| served.env)
        .unwrap_or_default()
}

#[tokio::test]
async fn an_adapter_and_its_rehearsal_are_served_what_their_manifest_declares() {
    let manifest = rehearsing()
        .replacen(
            "fronts      = \"jellyfin\"\n",
            "fronts      = \"jellyfin\"\n\
             env         = { STUCK_AFTER = { setting = \"jellyfin:stuck-after\", default = 60 }, \
             ACCOUNT = { setting = \"jellyfin:account\", default = \"\", recorded_with = \"minted\" }, \
             TUNNEL = { secret = \"tunnel-token\" } }\n",
            1,
        )
        .replacen(
            "network     = { internal = true }\n",
            "network     = { internal = true }\n\
             env         = { LOG_LEVEL = { setting = \"jellyfin:log-level\", default = \"info\" } }\n",
            1,
        )
        + SECRET;
    let at = source("fronted-adapter-settings", &manifest);
    let serving = Serves::on(49153).besides(Ok(adapter(Some(49154))));
    let _ = recorded(&at, &serving, &answering(), Some(7)).await;

    let beside = given(&serving, "jellyfin-adapter");
    for held in ["STUCK_AFTER=60", "TUNNEL=a-documented-token"] {
        assert!(beside.contains(&held.to_owned()), "{beside:?}");
    }
    assert_eq!(
        beside
            .iter()
            .filter(|one| one.starts_with("ACCOUNT=") && one.len() > "ACCOUNT=".len())
            .count(),
        1
    );
    let rehearsal = given(&serving, "jellyfin-rehearsal");
    assert!(
        rehearsal.contains(&"LOG_LEVEL=info".to_owned()),
        "{rehearsal:?}"
    );
    let upstream = given(&serving, "jellyfin");
    assert!(
        !upstream.is_empty()
            && !upstream
                .iter()
                .any(|one| one.starts_with("STUCK_AFTER=") || one.starts_with("LOG_LEVEL=")),
        "{upstream:?}"
    );
    assert_eq!(
        json_at(&at, WATCH).pointer("/note"),
        Some(&serde_json::json!(
            "Taken with the stand-ins the manifest declares for ACCOUNT, TUNNEL, never with an \
             operator's value."
        ))
    );
}

const JOINED: &str = r#"
[[service]]
id          = "jellyfin-cache"
name        = "Redis"
image       = "docker.io/library/redis"
digest      = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
tag         = "7.4.1"
criticality = "core"
memory_mib  = 64

[service.env]
CACHE_KEY = { setting = "jellyfin:cache-key", default = "", recorded_with = "minted" }
"#;

#[tokio::test]
async fn a_stand_in_made_for_a_joined_sibling_is_redacted_and_named_in_every_case() {
    let manifest = FRONTED
        .replacen(
            "replaces    = \"jellyfin\"\n",
            "replaces    = \"jellyfin\"\njoins       = [\"jellyfin-cache\"]\n",
            1,
        )
        .replacen("\n[[proof]]", &format!("{JOINED}\n[[proof]]"), 1);
    let at = source("fronted-joined-stand-in", &manifest);
    let made = base64::engine::general_purpose::STANDARD.encode([7_u8; 32]);
    let http = fetching(
        vec![
            Answer::served(401, "text/plain", "Unauthorized"),
            Answer::served(200, "application/json", format!("[\"{made}\"]")),
        ],
        Answer::served(200, "application/json", "null"),
    );
    let read = recorded(&at, &engine(), &http, Some(7)).await;

    assert_eq!(failed_at(&read), Vec::new());
    let watching = json_at(&at, WATCHING);
    assert_eq!(
        watching.pointer("/response/json"),
        Some(&serde_json::json!(["<redacted>"]))
    );
    assert_eq!(
        watching.pointer("/note"),
        Some(&serde_json::json!(
            "Taken with the stand-ins the manifest declares for CACHE_KEY, never with an \
             operator's value."
        ))
    );
}
