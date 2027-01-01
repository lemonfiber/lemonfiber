use base64::Engine as _;

use super::super::Took;
use super::asking::{SERVED, answering, field, json, noted, recorded, sonarr, source, took};

const GUARDED: &str = "recordings/sonarr/library-curate-guarded.json";
const WANTED: &str = "recordings/sonarr/library-curate-wanted.json";

const DECLARED: &str = r#"
[service.env]
PROVIDER   = { setting = "sonarr:provider", default = "", recorded_with = "custom" }
ENDPOINT   = { setting = "sonarr:endpoint", default = "", recorded_with = "192.0.2.1" }
TUNNEL_KEY = { setting = "sonarr:tunnel-key", default = "", recorded_with = "minted" }
PLAIN      = { setting = "sonarr:plain", default = "declared" }
UNNEEDED   = { setting = "sonarr:unneeded", default = "declared", needs = { "sonarr:plain" = ["other"] } }
VPN_KEY    = { secret = "wireguard-key" }
VPN_USER   = { secret = "openvpn-user" }
LOADER_KEY = { secret = "loader-key" }

[[secret]]
id            = "wireguard-key"
of            = "sonarr"
why           = "Dial the tunnel to your VPN provider"
recorded_with = "minted"
needs         = { "sonarr:provider" = ["custom"] }

[[secret]]
id            = "openvpn-user"
of            = "sonarr"
why           = "Sign in to your VPN provider"
recorded_with = "minted"
needs         = { "sonarr:plain" = ["other"] }

[[secret]]
id     = "loader-key"
of     = "sonarr"
why    = "Its loader answers to it"
minted = true
needs  = { "sonarr:plain" = ["other"] }
"#;

const SAID: &str = "Taken with the stand-ins the manifest declares for ENDPOINT, PROVIDER, \
                    TUNNEL_KEY, VPN_KEY, never with an operator's value.";

fn standing_in() -> String {
    SERVED.replacen("\n[[proof]]", &format!("{DECLARED}\n[[proof]]"), 1)
}

fn made() -> String {
    base64::engine::general_purpose::STANDARD.encode([7_u8; 32])
}

#[tokio::test]
async fn a_service_is_served_the_stand_ins_and_the_defaults_its_manifest_declares() {
    let at = source("standing-in-served", &standing_in());
    noted(&at, GUARDED, "Refused without the key.");
    noted(&at, WANTED, "Read as nobody.");
    let serving = sonarr();
    let read = recorded(&at, &serving, &answering("{\"records\": []}")).await;
    assert_eq!(took(read.as_ref()), vec![Took::Written, Took::Written]);
    let asked = serving.asked();
    let env = asked
        .first()
        .map(|served| served.env.clone())
        .unwrap_or_default();
    for given in [
        "PROVIDER=custom".to_owned(),
        "ENDPOINT=192.0.2.1".to_owned(),
        "PLAIN=declared".to_owned(),
        format!("TUNNEL_KEY={}", made()),
        format!("VPN_KEY={}", made()),
    ] {
        assert!(
            env.contains(&given),
            "{} is given what its manifest declares",
            given.split('=').next().unwrap_or_default()
        );
    }
    assert!(
        !env.iter().any(|one| {
            ["UNNEEDED=", "VPN_USER=", "LOADER_KEY="]
                .iter()
                .any(|name| one.starts_with(name))
        }),
        "neither a setting nor a secret whose needs are unmet is written"
    );
}

#[tokio::test]
async fn a_recording_taken_with_stand_ins_says_so_in_its_note_once_however_often_taken() {
    let at = source("standing-in-noted", &standing_in());
    noted(&at, GUARDED, "Refused without the key.");
    noted(&at, WANTED, "Read as nobody.");
    let http = answering("{\"records\": []}");
    let _ = recorded(&at, &sonarr(), &http).await;
    let said = format!("Refused without the key. {SAID}");
    assert_eq!(field(&json(&at, GUARDED), "/note"), said.as_str());

    let again = recorded(&at, &sonarr(), &answering("{\"records\": []}")).await;
    assert_eq!(
        took(again.as_ref()),
        vec![Took::Reproduced, Took::Reproduced]
    );
    assert_eq!(field(&json(&at, GUARDED), "/note"), said.as_str());
}

#[tokio::test]
async fn a_recording_whose_only_note_names_its_stand_ins_is_still_unnoted() {
    let at = source("standing-in-unnoted", &standing_in());
    let read = recorded(&at, &sonarr(), &answering("{\"records\": []}")).await;
    assert_eq!(took(read.as_ref()), vec![Took::Unnoted, Took::Unnoted]);
    assert_eq!(field(&json(&at, WANTED), "/note"), SAID);

    let again = recorded(&at, &sonarr(), &answering("{\"records\": []}")).await;
    assert_eq!(took(again.as_ref()), vec![Took::Unnoted, Took::Unnoted]);
}

#[tokio::test]
async fn a_stand_in_made_for_the_run_is_written_as_redacted_wherever_an_answer_echoes_it() {
    let at = source("standing-in-scrubbed", &standing_in());
    let echo = format!("{{\"records\": [\"{}\", \"custom\"]}}", made());
    let read = recorded(&at, &sonarr(), &answering(&echo)).await;
    assert!(read.is_some_and(|read| read.failed.is_empty()));
    assert_eq!(
        field(&json(&at, WANTED), "/response/json/records"),
        serde_json::json!(["<redacted>", "custom"]),
        "a declared constant reaches no third party and is kept"
    );
}
