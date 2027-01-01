use lemonfiber_fixtures::support::Reporting;
use lemonfiber_manifest::container::Minted;
use lemonfiber_plugin::Manifest;

use super::changing::{Machine, code, holding, journal, machine, running, upped};
use crate::app::Entered;
use crate::error::Problem;
use crate::journal::Kind;
use crate::model::SettingsReport;
use crate::plugin::{Installed, Register};

const SECRET: &str = "tunnelled:private-key";

const VALUE: &str = "a-private-key-for-the-test";

const PLUGIN: &str = r#"
schema_version = 1

[plugin]
id          = "tunnelled"
name        = "Tunnelled"
version     = "1.0.0"
description = "Carries the downloads through a tunnel"
without_it  = "Downloads over the open line"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "tunnel"
name        = "Tunnel"
image       = "example.invalid/tunnel"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "important"
config_path = "/config"

[service.env]
DIAL         = { setting = "tunnelled:dial", default = "tunnel" }
PRIVATE_KEY  = { secret = "private-key" }
CONTROL_KEY  = { secret = "control-key" }
CAPTURED_KEY = { secret = "captured-key" }
SHARED_KEY   = { secret = "shared-key" }

[[service]]
id          = "console"
name        = "Console"
image       = "example.invalid/tunnel"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "important"
config_path = "/config"

[service.env]
DIAL        = { setting = "tunnelled:dial", default = "direct" }
PRIVATE_KEY = { secret = "private-key" }

[[secret]]
id            = "private-key"
of            = "tunnel"
why           = "Dials the tunnel"
recorded_with = "minted"
needs         = { "tunnelled:dial" = ["tunnel"] }

[[secret]]
id     = "control-key"
of     = "tunnel"
minted = true
why    = "Asks the tunnel how it stands"

[[secret]]
id  = "captured-key"
of  = "tunnel"
why = "Signs the tunnel's console in"

[[secret]]
id  = "shared-key"
of  = "tunnel"
why = "Dials a provider that shares a key beside the tunnel's own"
"#;

/// A machine with the tunnelled plugin installed and `engine` reporting its services, its
/// tunnel held back for its private key while its console, dialling direct, reads it
/// without waiting.
fn tunnelled_over(name: &str, engine: Reporting) -> Machine {
    holding(&format!("entering-{name}"), engine, PLUGIN)
}

/// [`tunnelled_over`] with only the tunnel running.
fn tunnelled(name: &str) -> Machine {
    tunnelled_over(name, running(&["tunnel"]))
}

/// What entering `value` as `secret` on `machine` answers.
async fn entered(
    machine: &Machine,
    secret: &str,
    value: &str,
) -> Result<SettingsReport, Box<Problem>> {
    super::super::entering::entered(&machine.ctx, secret, &Entered::new(value.to_owned())).await
}

/// What the secret store on `machine` holds as `secret`.
fn kept(machine: &Machine, secret: &str) -> Option<String> {
    crate::settings::Stores::of(&machine.ctx)
        .secrets
        .value(secret)
        .map(str::to_owned)
}

/// `installed` recorded as the one plugin on `machine`.
fn recording(machine: &Machine, installed: Installed) {
    let mut register = Register::empty();
    assert!(register.record(installed).is_ok());
    assert!(
        std::fs::write(
            machine.env.with_file_name(crate::config::paths::PLUGINS),
            serde_json::to_string(&register).unwrap_or_default()
        )
        .is_ok()
    );
}

#[tokio::test]
async fn a_secret_a_service_waits_for_is_kept_journalled_by_fingerprint_and_starts_it() {
    let machine = tunnelled("kept");
    let report = entered(&machine, SECRET, VALUE).await;
    let entering = report
        .as_ref()
        .ok()
        .and_then(|report| report.entered.clone());
    assert_eq!(
        entering.as_ref().map(|one| (
            one.secret.as_str(),
            one.held,
            one.starts.clone(),
            one.unrestarted.clone()
        )),
        Some((SECRET, true, vec!["tunnel".to_owned()], None))
    );
    assert_eq!(kept(&machine, SECRET).as_deref(), Some(VALUE));
    let journalled: Vec<(Option<String>, bool)> = journal(&machine.ctx)
        .into_iter()
        .filter_map(|change| match change.kind {
            Kind::Secret {
                name,
                previous,
                current,
                ..
            } if name == SECRET => Some((previous, current.is_some())),
            _ => None,
        })
        .collect();
    assert_eq!(journalled, vec![(None, true)]);
    let answered = serde_json::to_string(&report.ok()).unwrap_or_default();
    assert!(!answered.contains(VALUE));
    let journal_text = crate::app::targets::layout(&machine.ctx)
        .and_then(|paths| std::fs::read_to_string(paths.journal()).ok())
        .unwrap_or_default();
    assert!(!journal_text.is_empty());
    assert!(!journal_text.contains(VALUE));
}

#[tokio::test]
async fn a_running_service_reading_the_secret_restarts_beside_the_one_it_releases() {
    let machine = tunnelled_over("restarted", running(&["tunnel", "console"]));
    let entering = entered(&machine, SECRET, VALUE)
        .await
        .ok()
        .and_then(|report| report.entered);
    assert_eq!(
        entering.map(|one| (one.restarts, one.starts, one.unrestarted)),
        Some((vec!["console".to_owned()], vec!["tunnel".to_owned()], None))
    );
    let argv = upped(&machine.runner).concat();
    assert!(argv.iter().any(|word| word == "console"), "{argv:?}");
    assert!(argv.iter().any(|word| word == "tunnel"), "{argv:?}");
}

#[tokio::test]
async fn a_rehearsal_says_what_entering_would_come_to_and_keeps_nothing() {
    let machine = tunnelled("rehearsed");
    let rehearsing = machine.ctx.clone().rehearsing();
    let report =
        super::super::entering::entered(&rehearsing, SECRET, &Entered::new(VALUE.to_owned())).await;
    let entering = report.ok().and_then(|report| report.entered);
    assert_eq!(
        entering.map(|one| (one.held, one.starts)),
        Some((false, vec!["tunnel".to_owned()]))
    );
    assert_eq!(kept(&machine, SECRET), None);
    assert!(journal(&machine.ctx).is_empty());
}

#[tokio::test]
async fn a_secret_entered_where_what_runs_cannot_be_read_names_each_reader() {
    let machine = tunnelled_over("unread", Reporting::absent());
    let rehearsing = machine.ctx.clone().rehearsing();
    let secret = Entered::new(VALUE.to_owned());
    let rehearsed = super::super::entering::entered(&rehearsing, SECRET, &secret).await;
    let made = entered(&machine, SECRET, VALUE).await;
    for (report, held) in [(rehearsed, false), (made, true)] {
        let entering = report.ok().and_then(|report| report.entered);
        assert_eq!(entering.as_ref().map(|one| one.held), Some(held));
        assert!(
            entering
                .as_ref()
                .and_then(|one| one.unrestarted.as_ref())
                .map(crate::error::Reason::why)
                .is_some_and(|said| said.contains("what runs could not be read")
                    && said.contains("lemonfiber up --service console")),
            "{entering:?}"
        );
    }
    assert_eq!(kept(&machine, SECRET).as_deref(), Some(VALUE));
}

#[tokio::test]
async fn a_name_no_installed_service_declares_is_refused() {
    let machine = tunnelled("undeclared");
    let report = entered(&machine, "tunnelled:nothing", VALUE).await;
    assert_eq!(code(&report), Some("SETTING-11"));
    assert_eq!(kept(&machine, "tunnelled:nothing"), None);
}

#[tokio::test]
async fn a_secret_lemonfiber_mints_is_refused() {
    let machine = tunnelled("minted");
    let report = entered(&machine, "tunnelled:control-key", VALUE).await;
    assert_eq!(code(&report), Some("SETTING-12"));
    assert!(report.is_err_and(|problem| problem.summary.contains("lemonfiber mints it")));
}

#[tokio::test]
async fn a_secret_a_recipe_keeps_is_refused() {
    let machine = tunnelled("captured");
    let mut installed: Vec<Installed> = Manifest::from_toml(PLUGIN)
        .iter()
        .map(Installed::of)
        .collect();
    for one in &mut installed {
        for secret in &mut one.declared.secrets {
            secret.captured = secret.id == "captured-key";
        }
    }
    if let Some(one) = installed.pop() {
        recording(&machine, one);
    }
    let report = entered(&machine, "tunnelled:captured-key", VALUE).await;
    assert_eq!(code(&report), Some("SETTING-12"));
    assert!(report.is_err_and(|problem| problem.summary.contains("a recipe")));
}

#[tokio::test]
async fn a_credential_granted_from_another_service_is_refused() {
    let machine = machine("entering-granted", running(&["reader"]));
    recording(&machine, crate::test_support::a_crossing_reader());
    let report = entered(&machine, "reader:sonarr-key", VALUE).await;
    assert_eq!(code(&report), Some("SETTING-12"));
    assert!(report.is_err_and(|problem| problem.summary.contains("another service's")));
}

#[tokio::test]
async fn a_secret_already_holding_a_value_is_refused_and_keeps_it() {
    let machine = tunnelled("held");
    assert!(entered(&machine, SECRET, VALUE).await.is_ok());
    let report = entered(&machine, SECRET, "another-key").await;
    assert_eq!(code(&report), Some("SETTING-13"));
    assert_eq!(kept(&machine, SECRET).as_deref(), Some(VALUE));
}

#[tokio::test]
async fn a_secret_no_service_waits_for_is_refused() {
    let machine = tunnelled("unwaited");
    let report = entered(&machine, "tunnelled:shared-key", VALUE).await;
    assert_eq!(code(&report), Some("SETTING-14"));
    assert_eq!(kept(&machine, "tunnelled:shared-key"), None);
}

#[tokio::test]
async fn an_empty_value_or_one_spanning_lines_is_refused_without_saying_it() {
    let machine = tunnelled("unwritable");
    for value in ["", "first-line\nsecond-line"] {
        let report = entered(&machine, SECRET, value).await;
        assert_eq!(code(&report), Some("SETTING-15"), "{value:?}");
        let said = format!("{:?}", report.err());
        assert!(value.is_empty() || !said.contains("first-line"));
    }
    assert_eq!(kept(&machine, SECRET), None);
}

/// The tunnelled plugin with an adapter handed the shared key nothing waits for, which it
/// runs without, under the setting the tunnel is dialled by.
fn handing() -> String {
    PLUGIN.replace(
        "[[secret]]\nid  = \"shared-key\"\n",
        "[[service]]\nid          = \"tunnel-adapter\"\nname        = \"Tunnel adapter\"\n\
         image       = \"example.invalid/tunnel-adapter\"\n\
         digest      = \"sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945\"\n\
         tag         = \"1.0.0\"\ncriticality = \"important\"\nconfig_path = \"/config\"\n\
         fronts      = \"tunnel\"\nspeaks      = [\"network.egress-guard@1\"]\n\
         upstream    = { shared_key = { secret = \"shared-key\" }, control = { secret = \"control-key\" } }\n\n\
         [service.env]\nDIAL = { setting = \"tunnelled:dial\", default = \"tunnel\" }\n\n\
         [[secret]]\nneeds = { \"tunnelled:dial\" = [\"tunnel\"] }\nid  = \"shared-key\"\n",
    )
}

/// `secret` kept on `machine` as lemonfiber mints one.
fn minted(machine: &Machine, secret: &str) {
    let store = crate::settings::secrets_at(&machine.ctx).unwrap_or_default();
    let keeping = [crate::settings::Keeping {
        name: secret,
        value: "minted",
        from: crate::settings::Source::Minted,
        at: 1,
    }];
    assert!(
        crate::settings::kept(
            &store,
            &keeping,
            &lemonfiber_fixtures::ports::Chance::cycling(),
            &|_| Ok(())
        )
        .is_ok()
    );
}

/// The adapter's `upstream.json` on `machine`.
fn handed(machine: &Machine) -> String {
    let stack = crate::app::project::directory(&machine.ctx).unwrap_or_default();
    std::fs::read_to_string(
        crate::plugin::configuration(&stack, "tunnel-adapter")
            .join(lemonfiber_contract::adapter::UPSTREAM_FILE),
    )
    .unwrap_or_default()
}

const OFFERED: &str = "tunnelled:shared-key";

#[tokio::test]
async fn a_secret_an_adapter_runs_without_is_listed_given_handed_and_taken_back() {
    let machine = holding(
        "entering-offered",
        running(&["tunnel", "tunnel-adapter"]),
        &handing(),
    );
    minted(&machine, "tunnelled:control-key");

    let report = entered(&machine, OFFERED, VALUE).await;
    let listed = report.as_ref().ok().and_then(|report| {
        report
            .secrets
            .iter()
            .find(|one| one.name == OFFERED)
            .cloned()
    });
    assert_eq!(
        listed.map(|one| (
            one.held,
            one.readers
                .into_iter()
                .map(|reader| (reader.service, reader.variable, reader.met))
                .collect::<Vec<_>>()
        )),
        Some((
            true,
            vec![
                ("tunnel".to_owned(), "SHARED_KEY".to_owned(), true),
                (
                    "tunnel-adapter".to_owned(),
                    "shared_key in upstream.json".to_owned(),
                    true
                ),
            ]
        ))
    );
    let entering = report.ok().and_then(|report| report.entered);
    assert_eq!(
        entering.map(|one| (one.held, one.restarts, one.starts)),
        Some((
            true,
            vec!["tunnel".to_owned(), "tunnel-adapter".to_owned()],
            Vec::new()
        ))
    );
    assert_eq!(
        handed(&machine),
        format!(r#"{{"control":"minted","shared_key":"{VALUE}"}}"#)
    );

    let last = journal(&machine.ctx).last().map(|change| change.at);
    let undone = crate::app::putting_back::undo(
        &machine.ctx,
        last,
        &crate::app::putting_back::Agreed::Unasked,
    )
    .await;
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(kept(&machine, OFFERED), None);
    assert_eq!(handed(&machine), r#"{"control":"minted"}"#);
}

#[tokio::test]
async fn a_secret_an_adapter_runs_without_is_refused_while_a_minted_one_beside_it_is_missing() {
    let machine = holding("entering-unminted", running(&["tunnel"]), &handing());
    let report = entered(&machine, OFFERED, VALUE).await;
    assert!(report.is_err());
    assert_eq!(handed(&machine), "");
}

#[test]
fn a_value_entered_is_never_in_what_is_debugged() {
    let asked = crate::app::Settling::Secret {
        secret: SECRET.to_owned(),
        value: Entered::new(VALUE.to_owned()),
    };
    let debugged = format!("{asked:?}");
    assert!(debugged.contains(SECRET));
    assert!(!debugged.contains(VALUE));
}

#[tokio::test]
async fn a_project_edited_since_it_was_written_is_refused_and_nothing_is_kept() {
    let machine = tunnelled("edited");
    assert!(std::fs::write(&machine.document, "edited by hand\n").is_ok());
    let report = entered(&machine, SECRET, VALUE).await;
    assert_eq!(code(&report), Some("STACK-11"));
    assert_eq!(kept(&machine, SECRET), None);
    assert_eq!(
        std::fs::read_to_string(&machine.document).ok().as_deref(),
        Some("edited by hand\n")
    );
}

#[tokio::test]
async fn a_secret_with_nowhere_to_keep_it_is_refused() {
    let mut machine = tunnelled("nowhere");
    machine.ctx.settings.stack_dir = None;
    let report = entered(&machine, SECRET, VALUE).await;
    assert_eq!(code(&report), Some("CONFIG-3"));
    assert_eq!(kept(&machine, SECRET), None);
}

#[test]
fn a_secret_of_the_stacks_own_is_held_by_lemonfiber_only_where_it_mints_it() {
    let minting = |minted: Minted| {
        lemonfiber_manifest::Manifest::from_toml(lemonfiber_bundled::STACK)
            .ok()
            .map(|mut manifest| {
                for service in &mut manifest.services {
                    for secret in &mut service.secret {
                        secret.minted = minted;
                    }
                }
                manifest
            })
    };
    let named = minting(Minted::Not).and_then(|manifest| {
        manifest.services.iter().find_map(|service| {
            service
                .secret
                .first()
                .map(|secret| format!("{}:{}", service.id, secret.id))
        })
    });
    assert!(named.is_some());
    let held = |minted: Minted| {
        minting(minted)
            .zip(named.as_deref())
            .and_then(|(manifest, secret)| super::super::entering::holder(secret, &manifest, &[]))
    };
    assert_eq!(
        held(Minted::Key),
        Some(super::super::entering::Holder::Minted)
    );
    assert_eq!(held(Minted::Not), None);
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_refuses_the_entry() {
    let mut machine = tunnelled("unread-stack");
    machine.ctx.stack = crate::test_support::nowhere();
    assert!(entered(&machine, SECRET, VALUE).await.is_err());
    assert_eq!(kept(&machine, SECRET), None);
}

#[tokio::test]
async fn a_store_that_cannot_take_the_value_refuses_it_and_leaves_the_project() {
    let machine = tunnelled("unstored");
    let before = std::fs::read_to_string(&machine.document).ok();
    assert!(
        std::fs::create_dir_all(machine.env.with_file_name(crate::config::paths::SECRETS)).is_ok()
    );
    assert!(entered(&machine, SECRET, VALUE).await.is_err());
    assert_eq!(std::fs::read_to_string(&machine.document).ok(), before);
}
