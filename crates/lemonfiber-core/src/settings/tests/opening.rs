//! A setting a service names only to open hosts to it is one the operator can read, set
//! and clear, and changing it writes the service's way out of the machine anew.

use std::collections::BTreeMap;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::Reporting;
use lemonfiber_manifest::container::egressed::{Egress, Host, Opens};

use super::changing::{agreed, asked, change, holding, journal, recorded, running, Machine};
use crate::app::{Command, Outcome, Settling};
use crate::egress::{HOSTS, OPEN};
use crate::error::codes::setting::UNWRITABLE_VALUE;
use crate::journal::Kind;
use crate::model::{SettingDefault, SettingRead, SettingsReport};
use crate::settings::opening::{meaning, openings, Opening};

/// The setting opening one host.
const SHOTS: &str = "comics:shots";

/// The setting opening one host by itself and another beside [`SHOTS`].
const COVERS: &str = "comics:covers";

/// The egress written beside the service while it is carried to a host.
const ITS_EGRESS: &str = "komga-egress";

/// A plugin whose service reaches no host until a setting opens one, with `env` as its
/// environment.
fn plugin(env: &str) -> String {
    format!(
        r#"
schema_version = 1

[plugin]
id          = "comics"
name        = "Comics"
version     = "1.0.0"
description = "Reads your comics"
without_it  = "Comics on disk"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "komga"
name        = "Komga"
image       = "example.invalid/komga"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
port        = 25600
bind        = "lan"
criticality = "important"
takes_data  = true
config_path = "/config"

[service.env]
{env}

[service.egress]
read_at = "1.11.0"
hosts   = []

[[service.egress.opens]]
name     = "Screenshot hosting"
settings = ["comics:shots"]
hosts    = [{{ host = "api.pixhost.to", read_from = ["src/shots.ts:8"] }}]

[[service.egress.opens]]
name     = "Cover lookup"
settings = ["comics:covers"]
hosts    = [{{ host = "covers.pixhost.to", read_from = ["src/covers.ts:8"] }}]

[[service.egress.opens]]
name     = "Cover artwork"
settings = ["comics:covers", "comics:shots"]
hosts    = [
  {{ host = "art.pixhost.to", read_from = ["src/art.ts:8"] }},
  {{ host = "fonts.pixhost.to", read_from = ["src/art.ts:9"] }},
]
"#
    )
}

/// A machine with [`plugin`] installed, reading `env`, whose engine's host is known.
#[track_caller]
fn machine(name: &str, engine: Reporting, env: &str) -> Machine {
    let mut machine = holding(&format!("opening-{name}"), engine, &plugin(env));
    machine.ctx = machine.ctx.with_program(Proving::fencing());
    let directory = crate::app::project::directory(&machine.ctx).unwrap_or_default();
    assert!(std::fs::write(directory.join(crate::fence::HELD), "192.168.65.254\n").is_ok());
    machine
}

/// What `machine`'s project says of the service `named`.
fn entry(machine: &Machine, named: &str) -> serde_json::Value {
    let text = std::fs::read_to_string(&machine.document).unwrap_or_default();
    serde_norway::from_str::<serde_json::Value>(&text)
        .ok()
        .and_then(|project| project.pointer(&format!("/services/{named}")).cloned())
        .unwrap_or_default()
}

/// The hosts `machine`'s project hands the service's egress, where it writes one.
fn handed(machine: &Machine) -> Option<String> {
    entry(machine, ITS_EGRESS)
        .pointer(&format!("/environment/{HOSTS}"))
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// What `lemonfiber settings set` answers for `setting` and `value`, unanswered.
async fn set(machine: &Machine, setting: &str, value: &str) -> Option<SettingsReport> {
    let command = Command::Settings(Settling::Set {
        values: BTreeMap::from([(setting.to_owned(), value.to_owned())]),
        agreement: None,
    });
    match crate::app::dispatch(command, &machine.ctx).await {
        Ok(Outcome::Settings(report)) => Some(report),
        _ => None,
    }
}

#[tokio::test]
async fn a_setting_named_only_to_open_a_host_can_be_set() {
    let machine = machine("set", running(&["komga"]), "");

    let offered = set(&machine, SHOTS, OPEN)
        .await
        .and_then(|report| report.change);

    assert_eq!(
        offered.as_ref().map(|change| change.regenerates.clone()),
        Some(vec!["komga".to_owned()])
    );
    assert_eq!(
        offered.map(|change| change.restarts),
        Some(vec!["komga".to_owned()])
    );
}

/// The setting named `name` as `lemonfiber settings` lists it.
async fn listed(machine: &Machine, name: &str) -> Option<SettingRead> {
    match crate::app::dispatch(Command::Settings(Settling::Read), &machine.ctx).await {
        Ok(Outcome::Settings(report)) => report.settings.into_iter().find(|one| one.name == name),
        _ => None,
    }
}

/// Each of `read`'s readers, as its service, what it reads the setting as and its default.
fn readers(read: Option<&SettingRead>) -> Vec<(&str, &str, Option<&str>)> {
    read.into_iter()
        .flat_map(|read| &read.readers)
        .map(|one| {
            (
                one.service.as_str(),
                one.variable.as_str(),
                one.default.as_deref(),
            )
        })
        .collect()
}

/// Each of `read`'s choices, with what it means.
fn choices(read: Option<&SettingRead>) -> Vec<(&str, &str)> {
    read.and_then(|read| read.choices.as_ref())
        .into_iter()
        .flatten()
        .map(|one| {
            (
                one.value.as_str(),
                one.description.as_deref().unwrap_or_default(),
            )
        })
        .collect()
}

/// Whether a command `machine` ran holds every one of `words`.
fn ran(machine: &Machine, words: &[&str]) -> bool {
    machine
        .runner
        .seen()
        .iter()
        .any(|argv| words.iter().all(|word| argv.iter().any(|one| one == word)))
}

#[tokio::test]
async fn it_is_listed_closed_saying_which_hosts_each_choice_lets_the_service_reach() {
    let machine = machine("listed", running(&[]), "");

    let shots = listed(&machine, SHOTS).await;
    let covers = listed(&machine, COVERS).await;

    assert_eq!(
        readers(shots.as_ref()),
        [("komga", "egress", Some("off"))],
        "named once however many features it opens"
    );
    assert_eq!(readers(covers.as_ref()), [("komga", "egress", Some("off"))]);
    assert_eq!(shots.as_ref().and_then(|one| one.value.clone()), None);
    assert_eq!(
        covers.as_ref().and_then(|one| one.description.as_deref()),
        Some(
            "Decides whether komga may reach covers.pixhost.to outside this machine, for \
             Cover lookup; and whether komga may reach art.pixhost.to and fonts.pixhost.to \
             outside this machine, for Cover artwork while comics:shots is on too."
        )
    );
    assert_eq!(
        choices(covers.as_ref()),
        [
            (
                "on",
                "Cover lookup is open: komga may reach covers.pixhost.to for it. Cover \
                 artwork is open while comics:shots is on too: komga may reach \
                 art.pixhost.to and fonts.pixhost.to for it."
            ),
            (
                "off",
                "Cover lookup is closed: komga may not reach covers.pixhost.to for it. Cover \
                 artwork is closed: komga may not reach art.pixhost.to and \
                 fonts.pixhost.to for it."
            ),
        ]
    );
}

#[tokio::test]
async fn switching_it_on_writes_the_egress_and_off_again_takes_it_away() {
    let machine = machine("switched", running(&["komga", ITS_EGRESS]), "");

    let opened = change(agreed(&machine.ctx, SHOTS, Some(OPEN)).await);

    assert_eq!(handed(&machine).as_deref(), Some("api.pixhost.to"));
    assert!(ran(&machine, &["up", "komga", ITS_EGRESS]));
    assert!(!ran(&machine, &["rm", "id-komga-egress"]));
    assert_eq!(opened.as_ref().map(|one| one.applied), Some(true));
    assert_eq!(
        opened
            .iter()
            .flat_map(|one| &one.settings)
            .map(|one| (one.default.clone(), one.consequence.as_deref()))
            .collect::<Vec<_>>(),
        [(
            SettingDefault::Declared {
                value: "off".to_owned()
            },
            Some(
                "Screenshot hosting is open: komga may reach api.pixhost.to for it. Cover \
                 artwork is open while comics:covers is on too: komga may reach \
                 art.pixhost.to and fonts.pixhost.to for it."
            )
        )]
    );

    let closed = change(agreed(&machine.ctx, SHOTS, Some("off")).await);

    assert_eq!(closed.map(|one| one.applied), Some(true));
    assert!(!entry(&machine, "komga").is_null());
    assert!(entry(&machine, ITS_EGRESS).is_null());
    assert!(ran(&machine, &["rm", "id-komga-egress"]));
}

#[tokio::test]
async fn a_feature_two_settings_open_is_handed_over_only_with_both_on() {
    let machine = machine("both", running(&[]), "");

    assert!(agreed(&machine.ctx, COVERS, Some(OPEN)).await.is_ok());
    assert_eq!(handed(&machine).as_deref(), Some("covers.pixhost.to"));

    assert!(agreed(&machine.ctx, SHOTS, Some(OPEN)).await.is_ok());
    assert_eq!(
        handed(&machine).as_deref(),
        Some("api.pixhost.to,art.pixhost.to,covers.pixhost.to,fonts.pixhost.to")
    );

    assert!(agreed(&machine.ctx, COVERS, None).await.is_ok());
    assert_eq!(handed(&machine).as_deref(), Some("api.pixhost.to"));
}

#[tokio::test]
async fn it_takes_every_spelling_of_on_and_off_and_nothing_else() {
    let machine = machine("spelled", running(&[]), "");

    for (value, carried) in [
        ("Yes", Some("api.pixhost.to")),
        ("no", None),
        ("true", Some("api.pixhost.to")),
        ("0", None),
    ] {
        assert!(agreed(&machine.ctx, SHOTS, Some(value)).await.is_ok());
        assert_eq!(recorded(&machine, SHOTS).as_deref(), Some(value));
        assert_eq!(handed(&machine).as_deref(), carried, "{value}");
    }

    let refused = asked(&machine.ctx, SHOTS, Some("sometimes"), None).await;

    assert!(
        refused.is_err_and(|problem| problem.code == UNWRITABLE_VALUE
            && problem.meaning
                == "comics:shots is on or off, and sometimes is neither. Nothing was changed.")
    );
    assert_eq!(recorded(&machine, SHOTS).as_deref(), Some("0"));
}

#[tokio::test]
async fn the_change_is_journalled_with_its_default_and_undone_with_its_egress() {
    let machine = machine("undone", running(&[]), "");
    assert!(agreed(&machine.ctx, SHOTS, Some(OPEN)).await.is_ok());
    let changes = journal(&machine.ctx);
    let made = changes
        .iter()
        .find(|one| matches!(one.kind, Kind::Setting { .. }));
    assert_eq!(
        made.map(|one| &one.kind),
        Some(&Kind::Setting {
            name: SHOTS.to_owned(),
            previous: None,
            current: Some(OPEN.to_owned()),
            filed: None,
            default: Some(SettingDefault::Declared {
                value: "off".to_owned()
            }),
        })
    );

    let undone = crate::app::dispatch(
        Command::Undo {
            run: made.map(|one| one.at),
            agreed: crate::app::putting_back::Agreed::Unasked,
        },
        &machine.ctx,
    )
    .await;

    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(recorded(&machine, SHOTS), None);
    assert!(entry(&machine, ITS_EGRESS).is_null());
}

#[tokio::test]
async fn a_variable_reading_it_too_keeps_its_own_words_and_a_default_that_is_off() {
    let machine = machine(
        "read-too",
        running(&[]),
        r#"KOMGA_SHOTS = { setting = "comics:shots", default = false, description = "Takes screenshots." }"#,
    );

    let shots = listed(&machine, SHOTS).await;

    assert_eq!(
        readers(shots.as_ref()),
        [("komga", "KOMGA_SHOTS", Some("false"))]
    );
    assert_eq!(
        shots.as_ref().and_then(|one| one.description.as_deref()),
        Some("Takes screenshots.")
    );
    assert_eq!(shots.and_then(|one| one.choices), None);
    assert!(agreed(&machine.ctx, SHOTS, Some("true")).await.is_ok());
    assert_eq!(handed(&machine).as_deref(), Some("api.pixhost.to"));
    assert!(agreed(&machine.ctx, SHOTS, Some("sometimes")).await.is_ok());
    assert_eq!(handed(&machine), None);
}

#[tokio::test]
async fn a_variable_on_by_default_is_listed_beside_the_egress_that_stays_closed() {
    let machine = machine(
        "on-by-default",
        running(&[]),
        r#"KOMGA_SHOTS = { setting = "comics:shots", default = "on", one_of = ["on", "off"] }"#,
    );

    let shots = listed(&machine, SHOTS).await;

    assert_eq!(
        readers(shots.as_ref()),
        [
            ("komga", "KOMGA_SHOTS", Some("on")),
            ("komga", "egress", Some("off")),
        ]
    );
    assert_eq!(choices(shots.as_ref()), [("on", ""), ("off", "")]);
    assert_eq!(handed(&machine), None);
}

#[test]
fn every_setting_the_stack_opens_a_host_by_is_read_and_says_so() {
    let manifest = crate::test_support::stack().manifest().ok();
    let read = manifest
        .as_ref()
        .map(|manifest| crate::settings::readers::readers(manifest, &[], &|_| None))
        .unwrap_or_default();
    let named: Vec<&String> = manifest
        .iter()
        .flat_map(|manifest| &manifest.services)
        .filter_map(|service| service.egress.as_ref())
        .flat_map(|egress| &egress.opens)
        .flat_map(|opens| &opens.settings)
        .collect();

    assert!(!named.is_empty());
    for setting in named {
        assert!(read.settings.contains_key(setting), "{setting}");
        assert!(read.descriptions.contains_key(setting), "{setting}");
        assert!(read.only_opens(setting), "{setting}");
    }
}

/// What the first of `settings` says switched on, where it opens the feature `name` with
/// every other of them.
fn said(name: &str, settings: &[&str]) -> String {
    let egress = Egress {
        hosts: Vec::new(),
        opens: vec![Opens {
            name: name.to_owned(),
            hosts: vec![Host {
                host: "api.pixhost.to".to_owned(),
                read_from: Vec::new(),
            }],
            settings: settings.iter().map(|one| (*one).to_owned()).collect(),
            plex_link: None,
        }],
        read_at: None,
    };
    let opened: Vec<Opening> = openings("komga", Some(&egress))
        .into_iter()
        .take(1)
        .map(|(_, opening)| opening)
        .collect();
    meaning(&opened, true)
}

#[test]
fn a_feature_is_named_without_the_characters_that_draw_nothing() {
    assert_eq!(
        said("Screen\u{200b}shot\n hosting", &[SHOTS]),
        "Screenshot hosting is open: komga may reach api.pixhost.to for it."
    );
}

#[test]
fn a_feature_names_every_other_setting_it_takes() {
    assert_eq!(
        said("Artwork", &[SHOTS, COVERS, "comics:art", "comics:fonts"]),
        "Artwork is open while comics:covers, comics:art and comics:fonts are on too: komga \
         may reach api.pixhost.to for it."
    );
}
