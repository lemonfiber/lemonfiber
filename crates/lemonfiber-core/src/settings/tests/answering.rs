//! A setting naming more addresses its service answers at: the household's own are filled in
//! beside them, an entry that is none is refused, and what an operator's `*` opens is said.

use lemonfiber_fixtures::ports::Renamed;

use super::changing::{Machine, agreed, asked, change, code, holding, recorded, running};
use crate::app::{Command, Outcome, Settling};
use crate::config::paths::SETTINGS;
use crate::model::SettingRead;
use crate::platform::Environment;

/// The setting naming more addresses.
const HOSTS: &str = "comics:hosts";

/// A plugin whose service is told the addresses it answers at.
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

[service.env]
HOSTS = { setting = "comics:hosts", default = "", reached_at = true }
"#;

/// A machine with [`PLUGIN`] installed.
#[track_caller]
fn machine(name: &str) -> Machine {
    holding(&format!("answering-{name}"), running(&["komga"]), PLUGIN)
}

/// The addresses `machine`'s project tells the service it answers at.
fn told(machine: &Machine) -> Option<String> {
    let text = std::fs::read_to_string(&machine.document).unwrap_or_default();
    serde_norway::from_str::<serde_json::Value>(&text)
        .ok()?
        .pointer("/services/komga/environment/HOSTS")?
        .as_str()
        .map(str::to_owned)
}

/// The setting named `name` as `lemonfiber settings` lists it.
async fn listed(machine: &Machine, name: &str) -> Option<SettingRead> {
    match crate::app::dispatch(Command::Settings(Settling::Read), &machine.ctx).await {
        Ok(Outcome::Settings(report)) => report.settings.into_iter().find(|one| one.name == name),
        _ => None,
    }
}

#[tokio::test]
async fn it_is_told_this_machine_with_nothing_set() {
    assert_eq!(told(&machine("unset")).as_deref(), Some("localhost:25600"));
}

#[tokio::test]
async fn it_is_told_again_where_the_households_address_or_domain_changes() {
    let machine = machine("moved");

    let moved = change(agreed(&machine.ctx, "lan-host", Some("192.0.2.7")).await);

    assert_eq!(
        moved.map(|change| change.regenerates.contains(&"komga".to_owned())),
        Some(true)
    );
    assert_eq!(
        told(&machine).as_deref(),
        Some("localhost:25600,192.0.2.7:25600")
    );

    assert!(
        agreed(&machine.ctx, "domain", Some("home.arpa"))
            .await
            .is_ok()
    );

    assert_eq!(
        told(&machine).as_deref(),
        Some("localhost:25600,192.0.2.7:25600,komga.home.arpa")
    );
}

#[tokio::test]
async fn what_the_operator_names_stands_beside_what_the_household_is_handed() {
    let mut machine = machine("named");
    machine.ctx.environment = Environment::MacOs;
    machine.ctx = machine
        .ctx
        .clone()
        .with_site(Renamed::called(Some("My-Mac.fritz.box")));
    let installed = crate::app::plugins::read(&machine.ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let guarded = crate::project::Guarded::default();
    let _ = crate::app::project::host_asked(&machine.ctx, &[], &installed, &guarded).await;

    assert!(
        agreed(&machine.ctx, HOSTS, Some("home.example.org"))
            .await
            .is_ok()
    );

    assert_eq!(
        told(&machine).as_deref(),
        Some("localhost:25600,my-mac.local:25600,home.example.org")
    );
}

#[tokio::test]
async fn an_entry_that_is_no_address_is_refused_and_changes_nothing() {
    let machine = machine("refused");

    let refused = asked(&machine.ctx, HOSTS, Some("home,http://b"), None).await;

    assert_eq!(code(&refused), Some("SETTING-4"));
    assert!(
        refused
            .err()
            .is_some_and(|problem| problem.meaning.contains("http://b is not a host name"))
    );
    assert_eq!(recorded(&machine, HOSTS), None);
}

#[tokio::test]
async fn any_address_is_the_operators_to_choose_and_what_it_opens_is_said() {
    let machine = machine("anywhere");

    let moved = change(agreed(&machine.ctx, HOSTS, Some("*")).await);

    let said = moved
        .and_then(|change| change.settings.into_iter().next())
        .and_then(|one| one.consequence);
    assert!(
        said.as_deref()
            .is_some_and(|said| said.contains("answers at any address"))
    );
    assert_eq!(told(&machine).as_deref(), Some("*"));
    assert_eq!(listed(&machine, HOSTS).await.and_then(|one| one.note), said);
}

#[tokio::test]
async fn an_entry_recorded_before_that_is_no_address_is_left_out_and_named() {
    let machine = machine("before");
    let store = machine.env.with_file_name(SETTINGS);
    let changing = std::collections::BTreeMap::from([(HOSTS, Some("home,http://b"))]);
    assert!(crate::settings::store::recorded(&store, &changing).is_ok());

    assert!(
        agreed(&machine.ctx, "lan-host", Some("192.0.2.7"))
            .await
            .is_ok()
    );

    assert_eq!(
        told(&machine).as_deref(),
        Some("localhost:25600,192.0.2.7:25600,home")
    );
    assert!(
        listed(&machine, HOSTS)
            .await
            .and_then(|one| one.note)
            .is_some_and(|note| note.starts_with("The service is not told http://b,"))
    );
    let manifest = machine.ctx.stack.checked_manifest(machine.ctx.today());
    let installed = crate::app::plugins::read(&machine.ctx)
        .map(|register| register.installed().to_vec())
        .unwrap_or_default();
    let unread = manifest
        .ok()
        .map(|manifest| crate::settings::answering::unread(&machine.ctx, &manifest, &installed));
    assert_eq!(
        unread,
        Some(vec![(HOSTS.to_owned(), vec!["http://b".to_owned()])])
    );
}

#[tokio::test]
async fn it_is_listed_among_what_reads_the_households_address_and_domain() {
    let machine = machine("listed");

    for name in ["lan-host", "domain"] {
        let read = listed(&machine, name).await;
        assert!(
            read.is_some_and(|read| read
                .readers
                .iter()
                .any(|one| one.service == "komga" && one.variable == "HOSTS")),
            "{name}"
        );
    }
    assert_eq!(listed(&machine, HOSTS).await.and_then(|one| one.note), None);
}

#[tokio::test]
async fn a_service_reached_by_its_name_alone_is_told_that_name_and_this_machine() {
    let proxied = PLUGIN.replace(r#"= "lan""#, r#"= "proxied""#);
    let machine = holding("answering-proxied", running(&["komga"]), &proxied);

    assert!(
        agreed(&machine.ctx, "lan-host", Some("192.0.2.7"))
            .await
            .is_ok()
    );
    assert!(
        agreed(&machine.ctx, "domain", Some("home.arpa"))
            .await
            .is_ok()
    );

    assert_eq!(
        told(&machine).as_deref(),
        Some("localhost:25600,komga.home.arpa")
    );
}

#[tokio::test]
async fn a_service_the_proxy_publishes_is_told_the_port_it_publishes_for_it() {
    let carried = format!(
        "{PLUGIN}\n[service.egress]\nread_at = \"1.11.0\"\nhosts = [{{ host = \"api.pixhost.to\", \
         read_from = [\"src/shots.ts:8\"] }}]\n"
    );
    let machine = holding("answering-carried", running(&["komga"]), &carried);

    assert!(
        agreed(&machine.ctx, "lan-host", Some("192.0.2.7"))
            .await
            .is_ok()
    );

    assert_eq!(
        told(&machine).as_deref(),
        Some("localhost:25600,192.0.2.7:25600")
    );
}
