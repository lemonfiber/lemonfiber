//! A setting that holds a service inside the stack: read with what the manifest says of it,
//! turned on only where the engine was shown to hold a fence's rules, and turned off
//! whatever the engine answers.

use std::sync::Arc;

use lemonfiber_fixtures::networked::Networked;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::Reporting;

use super::changing::{
    agreed, asked, asking, change, holding, journal, recorded, running, Machine,
};
use crate::app::project::{FENCE_ASKED, FENCE_PROBED};
use crate::error::codes::setting::OUTSIDE_ITS_CHOICES;
use crate::error::codes::stack::FENCE_UNHELD;
use crate::model::{SettingDefault, SettingRead, Wanted};
use crate::ports::program::Program;

/// The setting deciding it.
const STAY: &str = "comics:stay-inside";

/// The fence written beside the service while the setting is on.
const ITS_FENCE: &str = "komga-fence";

/// What the manifest says the service does with the setting on.
const HELD: &str = "Komga reaches only the stack.";

/// What it says the service does with the setting off.
const LET_GO: &str = "Komga may ask for covers.";

const PLUGIN: &str = r#"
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
reaches     = "covers.example.invalid"
asks_for    = "Covers"

[service.network.internal]
setting     = "comics:stay-inside"
description = "Whether Komga is kept inside the stack."
on          = "Komga reaches only the stack."
off         = "Komga may ask for covers."
"#;

/// An engine whose containers hold a fence's rules, answering its host's addresses.
fn fencing() -> Arc<Proving> {
    Proving::commanded(
        vec![(FENCE_PROBED, Proving::exited(0, crate::fence::HOLDS))],
        Proving::exited(0, "203.0.113.7\n"),
    )
}

/// A machine with [`PLUGIN`] installed, its engine running `engine` and answering the fence
/// image as `program` does.
#[track_caller]
fn machine(name: &str, engine: Reporting, program: &Arc<Proving>) -> Machine {
    let mut machine = holding(&format!("inside-{name}"), engine, PLUGIN);
    machine.ctx = machine
        .ctx
        .with_program(Arc::clone(program) as Arc<dyn Program>);
    machine.ctx.seams.networks = Networked::none();
    machine.ctx.seams.images =
        Pulled::identifying(&[("ghcr.io/lemonfiber/fence:now", "image-komga-fence")]);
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

/// The setting as `lemonfiber settings` lists it.
fn listed(machine: &Machine) -> Option<SettingRead> {
    crate::settings::run::listing(&machine.ctx)
        .ok()
        .and_then(|report| report.settings.into_iter().find(|one| one.name == STAY))
}

/// What the account of what leaves this machine says of the service, as where it goes and
/// why.
fn leaving(machine: &Machine) -> Option<(String, String)> {
    let register = crate::app::plugins::read(&machine.ctx).ok()?;
    crate::outbound::leaving(
        &machine.ctx.settings,
        &[],
        register.installed(),
        &crate::outbound::Noted::default(),
        &|name| crate::settings::recorded_value(&machine.ctx, name),
    )
    .theirs
    .into_iter()
    .find(|one| one.service == "komga")
    .map(|one| (one.destination, one.purpose))
}

/// What turning the setting to `value` says it does.
async fn consequence(machine: &Machine, value: &str) -> Option<String> {
    change(asked(&machine.ctx, STAY, Some(value), None).await)?
        .settings
        .into_iter()
        .find_map(|one| one.consequence)
}

#[test]
fn it_is_listed_off_with_what_the_manifest_says_of_it_and_of_each_value() {
    let machine = machine("listed", running(&[]), &fencing());

    let read = listed(&machine);

    let readers: Vec<(&str, &str, Option<&str>)> = read
        .iter()
        .flat_map(|read| &read.readers)
        .map(|one| {
            (
                one.service.as_str(),
                one.variable.as_str(),
                one.default.as_deref(),
            )
        })
        .collect();
    assert_eq!(readers, [("komga", "network.internal", Some("off"))]);
    assert_eq!(
        read.as_ref().and_then(|read| read.description.as_deref()),
        Some("Whether Komga is kept inside the stack.")
    );
    let choices: Vec<(&str, Option<&str>)> = read
        .iter()
        .flat_map(|read| read.choices.iter().flatten())
        .map(|one| (one.value.as_str(), one.description.as_deref()))
        .collect();
    assert_eq!(choices, [("on", Some(HELD)), ("off", Some(LET_GO))]);
    assert!(entry(&machine, ITS_FENCE).is_null());
    assert_eq!(
        leaving(&machine),
        Some(("covers.example.invalid".to_owned(), "Covers".to_owned()))
    );
}

#[tokio::test]
async fn reading_the_change_asks_nothing_of_the_engine_and_says_that_making_it_does() {
    let program = fencing();
    let machine = machine("read", running(&["komga"]), &program);

    let on = consequence(&machine, "on").await;
    let offer = change(asked(&machine.ctx, STAY, Some("on"), None).await)
        .map(|change| change.agreement)
        .unwrap_or_default();
    let mut rehearsing = machine.ctx.clone();
    rehearsing.dry_run = true;
    let rehearsed = asked(&rehearsing, STAY, Some("on"), Some(&offer)).await;

    assert!(
        on.as_deref()
            .is_some_and(|said| said.starts_with(HELD) && said.contains("asks the engine first")),
        "{on:?}"
    );
    assert!(rehearsed.is_ok_and(|report| report.rehearsed));
    assert!(program.asked().is_empty());
    assert_eq!(recorded(&machine, STAY), None);
}

#[tokio::test]
async fn on_it_runs_behind_a_fence_and_off_it_runs_as_one_declaring_no_network() {
    let program = fencing();
    let mut machine = machine("moved", running(&["komga", ITS_FENCE]), &program);

    let turned_on = change(agreed(&machine.ctx, STAY, Some("on")).await);

    assert_eq!(turned_on.as_ref().map(|one| one.applied), Some(true));
    assert_eq!(turned_on.and_then(|one| one.unrestarted), None);
    assert!(program
        .asked()
        .first()
        .is_some_and(|run| run.args == [FENCE_PROBED]));
    assert!(program.asked().iter().any(|run| run.args == [FENCE_ASKED]));
    assert_eq!(recorded(&machine, STAY).as_deref(), Some("on"));
    assert!(!entry(&machine, ITS_FENCE).is_null());
    assert_eq!(
        entry(&machine, "komga").pointer("/network_mode"),
        Some(&serde_json::json!("service:komga-fence"))
    );
    assert_eq!(
        leaving(&machine),
        Some((
            String::new(),
            "Nothing outside the stack, while comics:stay-inside is on.".to_owned()
        ))
    );

    machine.ctx = machine.ctx.with_program(Proving::unreachable());
    assert_eq!(consequence(&machine, "off").await.as_deref(), Some(LET_GO));
    let turned_off = change(agreed(&machine.ctx, STAY, None).await);

    assert_eq!(
        turned_off
            .iter()
            .flat_map(|one| &one.settings)
            .map(|one| one.default.clone())
            .collect::<Vec<_>>(),
        [SettingDefault::Declared {
            value: "off".to_owned()
        }]
    );
    assert_eq!(turned_off.map(|one| one.applied), Some(true));
    assert!(entry(&machine, ITS_FENCE).is_null());
    assert!(entry(&machine, "komga").pointer("/network_mode").is_none());
    assert!(machine
        .runner
        .seen()
        .iter()
        .any(|argv| argv.iter().any(|word| word == "rm")
            && argv.iter().any(|word| word == "id-komga-fence")));
}

#[tokio::test]
async fn an_engine_not_shown_to_hold_a_fence_refuses_it_with_nothing_changed() {
    for (name, program, why) in [
        (
            "unheld",
            Proving::exiting(1, "no nftables here"),
            "cannot hold the nftables rules a fence installs: no nftables here",
        ),
        ("unasked", Proving::unreachable(), ""),
    ] {
        let machine = machine(name, running(&["komga"]), &program);
        let before = std::fs::read_to_string(&machine.document).ok();
        let networks = machine.ctx.seams.networks.networks("lemonfiber").await;

        let refused = agreed(&machine.ctx, STAY, Some("on")).await;

        let refused = refused.err();
        assert!(
            refused
                .as_ref()
                .is_some_and(|problem| problem.code == FENCE_UNHELD
                    && problem.summary.contains("komga")
                    && problem.meaning.starts_with("Nothing was changed")
                    && problem
                        .detail
                        .as_deref()
                        .is_some_and(|detail| !detail.is_empty() && detail.contains(why))),
            "{name}: {refused:?}"
        );
        assert_eq!(recorded(&machine, STAY), None, "{name}");
        assert_eq!(std::fs::read_to_string(&machine.document).ok(), before);
        assert_eq!(
            machine
                .ctx
                .seams
                .networks
                .networks("lemonfiber")
                .await
                .map(|held| held.len())
                .ok(),
            networks.map(|held| held.len()).ok()
        );
        assert!(journal(&machine.ctx).is_empty(), "{name}");
        assert!(machine.runner.seen().is_empty(), "{name}");
    }
}

#[tokio::test]
async fn it_takes_its_two_values_and_no_other() {
    let program = fencing();
    let machine = machine("other", running(&[]), &program);

    let refused = asking(&machine.ctx, &[(STAY, Some("yes"))], None).await;

    assert!(
        refused.is_err_and(|problem| problem.code == OUTSIDE_ITS_CHOICES
            && problem.meaning.contains("its choices are on, off"))
    );
    assert!(program.asked().is_empty());
}

#[test]
fn a_value_written_by_hand_that_is_neither_holds_its_service_back() {
    let machine = machine("by-hand", running(&[]), &fencing());
    assert!(crate::settings::store::recorded(
        &machine.env.with_file_name(crate::config::paths::SETTINGS),
        &[(STAY, Some("sometimes"))].into()
    )
    .is_ok());

    let waiting = crate::settings::run::listing(&machine.ctx)
        .map(|report| report.waiting)
        .unwrap_or_default();

    assert!(
        waiting.iter().any(|one| one.service == "komga"
            && one.wants
                == [Wanted::Setting {
                    setting: STAY.to_owned(),
                    choices: Some(vec!["on".to_owned(), "off".to_owned()]),
                    description: Some("Whether Komga is kept inside the stack.".to_owned()),
                }]),
        "{waiting:?}"
    );
}
