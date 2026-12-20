use super::{answering, engine, recorded, source, FRONTED};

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
