use std::collections::BTreeMap;

use lemonfiber_fixtures::ports::Chance;
use lemonfiber_manifest::container::{
    Constant, Minted, RecordedWith, Secret, SecretOf, Setting, Value,
};

use super::{named, named_beside, needed, StandIns, UNMADE};

fn secret(id: &str, recorded_with: Option<RecordedWith>) -> Secret {
    Secret {
        id: id.to_owned(),
        of: "gluetun".to_owned(),
        why: "Dial the tunnel".to_owned(),
        minted: Minted::Not,
        serves: None,
        carried_from: None,
        lapses_s: None,
        recorded_with,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        tried: None,
    }
}

fn setting(name: &str, recorded_with: Option<RecordedWith>) -> Value {
    Value::Setting(Setting {
        setting: name.to_owned(),
        default: Constant::Text(String::new()),
        recorded_with,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        one_of: None,
        description: None,
        reached_at: false,
    })
}

fn guard() -> crate::plugin::Placed {
    let mut placed = crate::test_support::a_placed("gluetun", &[], None);
    placed.fields.env = BTreeMap::from([
        (
            "PROVIDER".to_owned(),
            setting(
                "gluetun:provider",
                Some(RecordedWith::Constant(Constant::Text("custom".to_owned()))),
            ),
        ),
        (
            "PORT".to_owned(),
            setting(
                "gluetun:port",
                Some(RecordedWith::Constant(Constant::Number(51820))),
            ),
        ),
        (
            "PUBLIC_KEY".to_owned(),
            setting("gluetun:endpoint-key", Some(RecordedWith::Minted)),
        ),
        ("COUNTRIES".to_owned(), setting("gluetun:countries", None)),
        (
            "PRIVATE_KEY".to_owned(),
            Value::Secret(SecretOf {
                secret: "wireguard-key".to_owned(),
                within: None,
            }),
        ),
        (
            "ENTERED".to_owned(),
            Value::Secret(SecretOf {
                secret: "entered".to_owned(),
                within: None,
            }),
        ),
        ("TZ_NAME".to_owned(), Value::Constant(Constant::Flag(true))),
    ]);
    placed
}

fn secrets() -> Vec<Secret> {
    vec![
        secret("wireguard-key", Some(RecordedWith::Minted)),
        secret("entered", None),
    ]
}

#[test]
fn each_setting_declaring_a_stand_in_is_given_it_and_only_one_made_is_scrubbed() {
    let random = Chance::exactly(Some(vec![0xfb; 32]));
    let mut stand_ins = StandIns::of(&[], &random).unwrap_or_default();
    let env = stand_ins.settings(&guard(), &random);
    let made = "+/v7".repeat(10) + "+/s=";
    assert_eq!(
        env,
        Ok(vec![
            "COUNTRIES=".to_owned(),
            "PORT=51820".to_owned(),
            "PROVIDER=custom".to_owned(),
            format!("PUBLIC_KEY={made}"),
        ])
    );
    assert_eq!(stand_ins.made, vec![made]);
}

/// A service whose environment is `env`, written as a manifest writes it.
fn reading(env: &str) -> crate::plugin::Placed {
    let mut placed = crate::test_support::a_placed("gluetun", &[], None);
    placed.fields.env = toml::from_str(env).unwrap_or_default();
    assert!(!placed.fields.env.is_empty(), "the environment reads");
    placed
}

const CHOOSING: &str = r#"
ADDRESSES = { setting = "gluetun:addresses", default = "", recorded_with = "10.64.0.2/32", needs = { "gluetun:type" = ["wireguard"] } }
CIPHER    = { setting = "gluetun:cipher", default = "aes", recorded_with = "none", needs = { "gluetun:type" = ["openvpn"] } }
COUNTRIES = { setting = "gluetun:countries", default = "Netherlands", needs = { "gluetun:provider" = ["mullvad"] } }
FORWARD   = { setting = "gluetun:forwarding", default = "off", one_of = ["off", { values = ["on"], needs = { "gluetun:provider" = ["mullvad"] } }] }
ONLY      = { setting = "gluetun:forwarding", default = "off", needs = { "gluetun:provider" = ["custom"] } }
PRICE     = { setting = "gluetun:price", default = "$5" }
PROVIDER  = { setting = "gluetun:provider", default = "mullvad", recorded_with = "custom" }
RETRIES   = { setting = "gluetun:retries", default = 3 }
TYPE      = { setting = "gluetun:type", default = "wireguard", one_of = ["wireguard", "openvpn"] }
"#;

#[test]
fn a_setting_holds_its_default_and_is_left_out_where_the_run_leaves_its_needs_unmet() {
    let env = StandIns::default().settings(&reading(CHOOSING), &Chance::exactly(None));
    assert_eq!(
        env,
        Ok([
            "ADDRESSES=10.64.0.2/32",
            "FORWARD=off",
            "ONLY=off",
            "PRICE=$5",
            "PROVIDER=custom",
            "RETRIES=3",
            "TYPE=wireguard",
        ]
        .map(str::to_owned)
        .to_vec())
    );
}

#[test]
fn neither_a_default_nor_a_stand_in_left_out_is_named_as_a_stand_in() {
    assert_eq!(
        named(&reading(CHOOSING), &[]),
        vec!["ADDRESSES", "PROVIDER"]
    );
}

#[test]
fn the_zone_and_the_locale_are_what_the_core_publishes_and_never_named_as_stand_ins() {
    let house = reading(
        r#"
LANGUAGE = { setting = "locale", default = "fr-FR" }
LOCAL    = { setting = "guard:local", default = "on", needs = { "locale" = ["en-US"] } }
SITE     = { setting = "domain", default = "home.local" }
ZONE     = { setting = "timezone", default = "UTC" }
"#,
    );
    assert_eq!(
        StandIns::default().settings(&house, &Chance::exactly(None)),
        Ok(vec![
            format!("LANGUAGE={}", crate::locale::DEFAULT),
            "LOCAL=on".to_owned(),
            "SITE=home.local".to_owned(),
            format!("ZONE={}", crate::config::DEFAULT_ZONE),
        ])
    );
    assert!(named(&house, &[]).is_empty());
}

#[test]
fn a_secret_is_given_and_named_only_where_the_run_meets_what_it_needs() {
    let keyed = reading(
        r#"
KEY      = { secret = "wireguard-key" }
PROVIDER = { setting = "gluetun:provider", default = "", recorded_with = "custom" }
TYPE     = { setting = "gluetun:type", default = "wireguard" }
USER     = { secret = "openvpn-user" }
"#,
    );
    let needing = |id: &str, needs: &str| Secret {
        needs: toml::from_str(needs).unwrap_or_default(),
        ..secret(id, Some(RecordedWith::Minted))
    };
    let secrets = [
        needing(
            "wireguard-key",
            "\"gluetun:type\" = [\"wireguard\"]\n\"gluetun:provider\" = [\"custom\"]",
        ),
        needing("openvpn-user", "\"gluetun:type\" = [\"openvpn\"]"),
    ];
    assert!(needed(&keyed, &secrets, "wireguard-key"));
    assert!(!needed(&keyed, &secrets, "openvpn-user"));
    assert!(
        needed(&keyed, &secrets, "undeclared"),
        "a secret nothing declares needs nothing"
    );
    assert_eq!(named(&keyed, &secrets), vec!["KEY", "PROVIDER"]);
    assert_eq!(
        named_beside(&reading(CHOOSING), &secrets, [&keyed].into_iter()),
        vec!["ADDRESSES", "KEY", "PROVIDER"]
    );
}

#[test]
fn a_setting_read_twice_holds_one_stand_in_in_every_container_of_the_run() {
    let twice = reading(
        r#"
FIRST  = { setting = "gluetun:key", default = "" }
SECOND = { setting = "gluetun:key", default = "", recorded_with = "minted" }
"#,
    );
    let random = Chance::turning(1);
    let mut stand_ins = StandIns::default();
    let env = stand_ins.settings(&twice, &random).unwrap_or_default();
    let again = stand_ins.settings(&twice, &random).unwrap_or_default();
    let made = stand_ins.made.first().cloned().unwrap_or_default();
    assert_eq!(stand_ins.made.len(), 1);
    assert_eq!(env, vec![format!("FIRST={made}"), format!("SECOND={made}")]);
    assert_eq!(again, env);
    assert_eq!(named(&twice, &[]), vec!["FIRST", "SECOND"]);
}

#[test]
fn each_secret_declaring_a_stand_in_is_given_it_wherever_the_service_names_it() {
    let random = Chance::exactly(Some(vec![0x00; 32]));
    let stand_ins = StandIns::of(&secrets(), &random).unwrap_or_default();
    let made = "A".repeat(43) + "=";
    assert_eq!(
        stand_ins.held().collect::<Vec<_>>(),
        vec![("wireguard-key", made.as_str())]
    );
    assert_eq!(stand_ins.made, vec![made]);
}

#[test]
fn a_stand_in_to_be_made_without_random_bytes_is_refused_and_a_constant_needs_none() {
    let none = Chance::exactly(None);
    assert_eq!(
        StandIns::of(&secrets(), &none).map(|_| ()),
        Err(UNMADE.to_owned())
    );
    assert_eq!(
        StandIns::default().settings(&guard(), &none),
        Err(UNMADE.to_owned())
    );
    let constant = [secret(
        "token",
        Some(RecordedWith::Constant(Constant::Text(
            "documented".to_owned(),
        ))),
    )];
    let stand_ins = StandIns::of(&constant, &none).unwrap_or_default();
    assert_eq!(
        stand_ins.held().collect::<Vec<_>>(),
        vec![("token", "documented")]
    );
    assert!(
        stand_ins.made.is_empty(),
        "a declared constant is not scrubbed"
    );
}

#[test]
fn the_variables_a_recording_stands_in_for_are_named_in_order() {
    assert_eq!(
        named(&guard(), &secrets()),
        vec!["PORT", "PRIVATE_KEY", "PROVIDER", "PUBLIC_KEY"]
    );
    assert_eq!(
        named(&guard(), &[]),
        vec!["PORT", "PROVIDER", "PUBLIC_KEY"],
        "a secret the plugin does not declare is not stood in for"
    );
}

#[test]
fn a_code_that_lapses_is_stood_in_for_by_its_declared_stand_in() {
    let code = Secret {
        lapses_s: Some(240),
        ..secret(
            "claim-code",
            Some(RecordedWith::Constant(Constant::Text(
                "claim-0000".to_owned(),
            ))),
        )
    };
    let stand_ins = StandIns::of(&[code], &Chance::exactly(None)).unwrap_or_default();
    assert_eq!(
        stand_ins.held().collect::<Vec<_>>(),
        vec![("claim-code", "claim-0000")]
    );
}
