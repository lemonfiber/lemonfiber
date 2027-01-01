use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::Value;

use super::changing::{agreed, journal, machine, running};
use crate::app::Ctx;
use crate::config::paths::{SECRETS, SETTINGS};
use crate::config::store;
use crate::journal::Kind;
use crate::settings::legacy;

/// A time a schedule setting may name.
const A_TIME: &str = "30 4 * * 1-5";

/// A time where `name` is the setting a schedule of the stack reads, and otherwise the
/// first value the stack offers it as a choice, where it offers any.
fn chosen(ctx: &Ctx, name: &str) -> Option<String> {
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    if manifest
        .services
        .iter()
        .filter_map(|service| service.schedule.as_ref())
        .any(|schedule| schedule.setting == name)
    {
        return Some(A_TIME.to_owned());
    }
    let one_of = manifest
        .services
        .iter()
        .flat_map(|service| service.env.values())
        .find_map(|value| match value {
            Value::Setting(setting) if setting.setting == name => setting.one_of.clone(),
            _ => None,
        })?;
    crate::settings::readers::choosable(&one_of, &|_| None)
        .into_iter()
        .find(|choice| choice.open)
        .map(|choice| choice.value)
}

#[test]
fn each_legacy_setting_is_filed_for_a_setting_the_stack_reads() {
    let ctx = crate::test_support::a_context().build();
    let manifest = ctx.stack.checked_manifest(ctx.today());
    let read: BTreeSet<String> = manifest
        .iter()
        .flat_map(|manifest| crate::settings::readers::readers(manifest, &[], &|_| None).settings)
        .map(|(setting, _)| setting)
        .collect();
    for row in &legacy::TABLE {
        assert!(
            row.secret || read.contains(row.name) || super::super::own::is_core(row.name),
            "{} is read by no service and is not the core's",
            row.name
        );
    }
    let named: BTreeSet<&str> = legacy::TABLE.iter().map(|row| row.name).collect();
    let keyed: BTreeSet<&str> = legacy::TABLE.iter().map(|row| row.key).collect();
    assert_eq!(named.len(), legacy::TABLE.len());
    assert_eq!(keyed.len(), legacy::TABLE.len());
}

#[tokio::test]
async fn every_legacy_setting_is_recorded_in_the_store_and_never_in_the_environment_file() {
    let machine = machine("legacy", running(&[]));
    for row in legacy::TABLE.iter().filter(|row| !row.secret) {
        let value = chosen(&machine.ctx, row.name)
            .unwrap_or_else(|| format!("value-of-{}", row.key.to_lowercase()));

        let made = agreed(&machine.ctx, row.name, Some(&value)).await;

        assert_eq!(
            setting(&machine.env, row.name).as_deref(),
            Some(value.as_str())
        );
        assert_eq!(line(&machine.env, row.key), None, "{}", row.name);
        let read = made
            .ok()
            .and_then(|report| report.settings.into_iter().find(|one| one.name == row.name));
        assert!(
            read.as_ref()
                .is_some_and(|one| one.value.as_deref() == Some(value.as_str())
                    && (!one.readers.is_empty() || super::super::own::is_core(row.name))),
            "{read:?}"
        );
        assert!(
            journal(&machine.ctx)
                .iter()
                .rev()
                .find(|change| matches!(change.kind, Kind::Setting { .. }))
                .is_some_and(|last| matches!(
                    &last.kind,
                    Kind::Setting {
                        name,
                        previous: None,
                        current: Some(current),
                        filed: None,
                        default: Some(_),
                    } if name == row.name && *current == value
                ))
        );

        let cleared = agreed(&machine.ctx, row.name, None).await;

        assert_eq!(setting(&machine.env, row.name), None);
        assert_eq!(line(&machine.env, row.key), None, "{}", row.name);
        assert!(cleared.is_ok_and(|report| {
            report
                .settings
                .iter()
                .any(|one| one.name == row.name && one.value.is_none())
        }));
    }
}

fn stacked(name: &str, lines: &[(&str, &str)]) -> (Ctx, PathBuf) {
    let machine = machine(&format!("stacked-{name}"), running(&[]));
    for (key, value) in lines {
        assert!(store::set(&machine.env, key, value).is_ok());
    }
    (machine.ctx, machine.env)
}

fn setting(env: &Path, name: &str) -> Option<String> {
    crate::settings::Settings::at(&env.with_file_name(SETTINGS))
        .ok()
        .and_then(|settings| settings.value(name).map(str::to_owned))
}

fn line(env: &Path, key: &str) -> Option<String> {
    store::read(env)
        .ok()
        .and_then(|file| file.get(key).map(str::to_owned))
}

#[test]
fn the_stack_is_filed_once_into_the_stores_and_journalled_by_fingerprint() {
    let (ctx, env) = stacked(
        "once",
        &[
            ("VPN_COUNTRIES", "Belgium"),
            ("DOMAIN", "home.example"),
            ("UMASK", ""),
            ("HOMEPAGE_VAR_LAN_HOST", "10.0.0.2"),
            (crate::credential::VPN_PRIVATE_KEY, "wg-private-key"),
        ],
    );
    assert!(
        crate::settings::store::recorded(
            &env.with_file_name(SETTINGS),
            &[("lan-host", Some("kept"))].into()
        )
        .is_ok()
    );

    assert!(crate::filed_stack(&ctx).is_ok());

    assert_eq!(
        setting(&env, "gluetun:countries").as_deref(),
        Some("Belgium")
    );
    assert_eq!(setting(&env, "domain").as_deref(), Some("home.example"));
    assert_eq!(setting(&env, "lan-host").as_deref(), Some("kept"));
    assert_eq!(setting(&env, "unpackerr:umask"), None);
    assert_eq!(
        crate::settings::Secrets::at(&env.with_file_name(SECRETS))
            .ok()
            .and_then(|kept| kept.value("gluetun:wireguard-key").map(str::to_owned))
            .as_deref(),
        Some("wg-private-key")
    );
    for key in [
        "VPN_COUNTRIES",
        "DOMAIN",
        "HOMEPAGE_VAR_LAN_HOST",
        crate::credential::VPN_PRIVATE_KEY,
    ] {
        assert_eq!(line(&env, key), None, "{key}");
    }
    assert_eq!(line(&env, "UMASK").as_deref(), Some(""));
    assert!(
        crate::settings::Settings::at(&env.with_file_name(SETTINGS))
            .is_ok_and(|settings| settings.is_stack_filed())
    );
    let changes = journal(&ctx);
    let kinds: Vec<&Kind> = changes.iter().map(|one| &one.kind).collect();
    assert_eq!(kinds.len(), 3, "{kinds:?}");
    assert!(kinds.contains(&&Kind::Setting {
        name: "gluetun:countries".to_owned(),
        previous: None,
        current: Some("Belgium".to_owned()),
        filed: Some("VPN_COUNTRIES".to_owned()),
        default: None,
    }));
    assert!(
        kinds.contains(&&Kind::Secret {
            name: "gluetun:wireguard-key".to_owned(),
            from: "operator".to_owned(),
            previous: None,
            current: crate::settings::Secrets::at(&env.with_file_name(SECRETS))
                .unwrap_or_default()
                .keyed("wg-private-key"),
            filed: Some(crate::credential::VPN_PRIVATE_KEY.to_owned()),
        })
    );
    let raw = std::fs::read_to_string(env.with_file_name(crate::config::paths::JOURNAL))
        .unwrap_or_default();
    assert!(!raw.contains("wg-private-key"), "{raw}");

    assert!(crate::filed_stack(&ctx).is_ok());
    assert_eq!(journal(&ctx).len(), 3, "a second run files nothing");
}

#[test]
fn a_run_stopped_before_the_marker_is_finished_by_the_next_with_nothing_filed_twice() {
    let (ctx, env) = stacked("stopped", &[("VPN_COUNTRIES", "Belgium")]);
    assert!(crate::filed_stack(&ctx).is_ok());
    let text = std::fs::read_to_string(env.with_file_name(SETTINGS)).unwrap_or_default();
    assert!(
        std::fs::write(
            env.with_file_name(SETTINGS),
            text.replace("\"stack_filed\": true", "\"stack_filed\": false")
        )
        .is_ok()
    );
    assert!(
        crate::settings::Settings::at(&env.with_file_name(SETTINGS))
            .is_ok_and(|settings| !settings.is_stack_filed())
    );

    assert!(crate::filed_stack(&ctx).is_ok());

    assert_eq!(journal(&ctx).len(), 1);
    assert_eq!(
        setting(&env, "gluetun:countries").as_deref(),
        Some("Belgium")
    );
}

#[test]
fn a_rehearsal_files_nothing_of_the_stack() {
    let (ctx, env) = stacked("rehearsed", &[("VPN_COUNTRIES", "Belgium")]);
    assert!(crate::filed_stack(&ctx.clone().rehearsing()).is_ok());
    assert_eq!(line(&env, "VPN_COUNTRIES").as_deref(), Some("Belgium"));
    assert_eq!(setting(&env, "gluetun:countries"), None);
}

#[test]
fn undoing_a_filed_setting_puts_its_line_back() {
    let (ctx, env) = stacked("undone", &[("VPN_COUNTRIES", "Belgium")]);
    assert!(crate::filed_stack(&ctx).is_ok());

    let undone = super::super::undoing::resettled(
        &env,
        "gluetun:countries",
        None,
        Some("Belgium"),
        Some("VPN_COUNTRIES"),
    );

    assert!(matches!(undone, Ok(super::super::undoing::Undone::Done)));
    assert_eq!(setting(&env, "gluetun:countries"), None);
    assert_eq!(line(&env, "VPN_COUNTRIES").as_deref(), Some("Belgium"));
}

#[test]
fn a_stack_value_the_journal_will_not_take_is_not_filed() {
    for (name, key, value) in [
        (
            "secret",
            crate::credential::VPN_PRIVATE_KEY,
            "wg-private-key",
        ),
        ("setting", "VPN_COUNTRIES", "Belgium"),
    ] {
        let (ctx, env) = stacked(&format!("unjournalled-{name}"), &[(key, value)]);
        let blocked = crate::test_support::blocking_the_journal(&ctx);

        let filed = crate::filed_stack(&ctx);

        let _ = std::fs::remove_dir_all(&blocked);
        assert!(filed.is_err(), "{name}");
        assert_eq!(line(&env, key).as_deref(), Some(value), "{name}");
        assert_eq!(setting(&env, "gluetun:countries"), None, "{name}");
    }
}

#[test]
fn the_nas_overlays_server_and_export_are_folded_into_the_data_root_once() {
    let (ctx, env) = stacked(
        "nas",
        &[
            ("DATA_ROOT", "/mnt/nas"),
            ("NAS_HOST", "nas.local"),
            ("NAS_EXPORT", "/volume1/media"),
        ],
    );
    assert!(crate::filed_stack(&ctx).is_ok());

    assert_eq!(
        line(&env, "DATA_ROOT").as_deref(),
        Some("nfs://nas.local/volume1/media")
    );
    assert_eq!(line(&env, "NAS_HOST").as_deref(), Some(""));
    assert_eq!(line(&env, "NAS_EXPORT").as_deref(), Some(""));
    let set: Vec<(String, Option<String>, String)> = journal(&ctx)
        .into_iter()
        .filter_map(|change| match change.kind {
            Kind::Set {
                key,
                previous,
                current,
            } => Some((key, previous, current)),
            _ => None,
        })
        .collect();
    let owned = |key: &str, previous: &str, current: &str| {
        (
            key.to_owned(),
            Some(previous.to_owned()),
            current.to_owned(),
        )
    };
    assert_eq!(
        set,
        [
            owned("DATA_ROOT", "/mnt/nas", "nfs://nas.local/volume1/media"),
            owned("NAS_HOST", "nas.local", ""),
            owned("NAS_EXPORT", "/volume1/media", ""),
        ]
    );

    assert!(store::set(&env, "NAS_HOST", "other").is_ok());
    assert!(store::set(&env, "NAS_EXPORT", "/other").is_ok());
    assert!(crate::filed_stack(&ctx).is_ok());
    assert_eq!(
        line(&env, "DATA_ROOT").as_deref(),
        Some("nfs://nas.local/volume1/media"),
        "a second run folds nothing"
    );
}

#[test]
fn nothing_is_folded_where_the_nas_keys_are_partial_refused_or_already_folded() {
    for (name, lines) in [
        ("partial", vec![("NAS_HOST", "nas.local")]),
        (
            "refused",
            vec![("NAS_HOST", "nas,soft"), ("NAS_EXPORT", "/volume1")],
        ),
        (
            "folded",
            vec![
                ("DATA_ROOT", "nfs://other/export"),
                ("NAS_HOST", "nas.local"),
                ("NAS_EXPORT", "/volume1"),
            ],
        ),
    ] {
        let (ctx, env) = stacked(&format!("unfolded-{name}"), &lines);
        let before = line(&env, "DATA_ROOT");
        assert!(crate::filed_stack(&ctx).is_ok(), "{name}");
        assert_eq!(line(&env, "DATA_ROOT"), before, "{name}");
        assert!(journal(&ctx).is_empty(), "{name}");
    }
}

#[test]
fn a_fold_the_journal_will_not_take_is_not_made() {
    let (ctx, env) = stacked(
        "nas-unjournalled",
        &[("NAS_HOST", "nas.local"), ("NAS_EXPORT", "/volume1")],
    );
    let blocked = crate::test_support::blocking_the_journal(&ctx);

    let filed = crate::filed_stack(&ctx);

    let _ = std::fs::remove_dir_all(&blocked);
    assert!(filed.is_err());
    assert_eq!(line(&env, "DATA_ROOT"), None);
    assert_eq!(line(&env, "NAS_HOST").as_deref(), Some("nas.local"));
}

#[test]
fn stores_that_cannot_be_read_answer_nothing_and_the_file_is_never_read_in_their_place() {
    let (_ctx, env) = stacked("unread-stores", &[("VPN_COUNTRIES", "Sweden")]);
    assert!(std::fs::write(env.with_file_name(SETTINGS), "not a store").is_ok());
    assert!(std::fs::write(env.with_file_name(SECRETS), "not a store").is_ok());
    let file = store::read(&env).unwrap_or_default();

    let overlaid = legacy::answered(&crate::settings::Stores::beside(&env), file);

    assert_eq!(overlaid.get("VPN_COUNTRIES"), None);
}

fn keeping(plugin: &str, was: &str) -> crate::plugin::Installed {
    let mut placed = crate::test_support::a_placed(plugin, &[], None);
    placed.fields.env.insert(
        "LEVEL".to_owned(),
        Value::Setting(lemonfiber_manifest::container::Setting {
            setting: format!("{plugin}:level"),
            default: lemonfiber_manifest::container::Constant::Text(String::new()),
            recorded_with: None,
            was: Some(format!("{was}_LEVEL")),
            needs: lemonfiber_manifest::container::choices::Needs::new(),
            one_of: None,
            description: None,
            reached_at: false,
        }),
    );
    let mut installed = crate::test_support::an_installed(plugin, vec![placed]);
    installed.declared.secrets = vec![crate::plugin::Secret {
        id: "key".to_owned(),
        of: plugin.to_owned(),
        why: "Signs in".to_owned(),
        minted: false,
        serves: None,
        was: Some(format!("{was}_KEY")),
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        needed_to_start: false,
        lapses_s: None,
        captured: false,
    }];
    installed
}

#[test]
fn a_first_party_plugins_values_are_filed_from_where_its_was_says_and_no_one_elses() {
    let (ctx, env) = stacked(
        "was",
        &[
            ("OLD_LEVEL", "debug"),
            ("OLD_KEY", "old-secret"),
            ("STRANGER_LEVEL", "trace"),
            ("STRANGER_KEY", "stranger-secret"),
        ],
    );
    let mut register = crate::plugin::Register::empty();
    assert!(
        register
            .record(crate::test_support::pinned_as(keeping("gluetun", "OLD")))
            .is_ok()
    );
    assert!(register.record(keeping("stranger", "STRANGER")).is_ok());
    assert!(
        std::fs::write(
            env.with_file_name(crate::config::paths::PLUGINS),
            register.to_json().unwrap_or_default()
        )
        .is_ok()
    );

    assert!(crate::filed_stack(&ctx).is_ok());

    assert_eq!(setting(&env, "gluetun:level").as_deref(), Some("debug"));
    let secrets = crate::settings::Secrets::at(&env.with_file_name(SECRETS)).ok();
    assert_eq!(
        secrets
            .as_ref()
            .and_then(|kept| kept.value("gluetun:key"))
            .map(str::to_owned)
            .as_deref(),
        Some("old-secret")
    );
    assert_eq!(line(&env, "OLD_LEVEL"), None);
    assert_eq!(line(&env, "OLD_KEY"), None);
    assert!(journal(&ctx).iter().any(|change| change.kind
        == Kind::Setting {
            name: "gluetun:level".to_owned(),
            previous: None,
            current: Some("debug".to_owned()),
            filed: Some("OLD_LEVEL".to_owned()),
            default: None,
        }));
    assert_eq!(setting(&env, "stranger:level"), None);
    assert!(secrets.is_some_and(|kept| kept.value("stranger:key").is_none()));
    assert_eq!(line(&env, "STRANGER_LEVEL").as_deref(), Some("trace"));
    assert_eq!(
        line(&env, "STRANGER_KEY").as_deref(),
        Some("stranger-secret")
    );
}

/// Every file beside the environment file at `env`, with what it holds.
fn beside(env: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut held: Vec<(PathBuf, Vec<u8>)> = env
        .parent()
        .and_then(|dir| std::fs::read_dir(dir).ok())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .map(|path| {
            let bytes = std::fs::read(&path).unwrap_or_default();
            (path, bytes)
        })
        .collect();
    held.sort();
    held
}

#[tokio::test]
async fn a_rehearsal_on_a_machine_never_filed_reads_what_filing_would_keep_and_writes_nothing() {
    let (ctx, env) = stacked(
        "rehearsed-reads",
        &[
            ("VPN_COUNTRIES", "Belgium"),
            ("HOMEPAGE_VAR_LAN_HOST", "10.0.0.2"),
            ("INDEXER_APIKEY", "indexer-key"),
            ("SONARR_API_KEY", "series-key"),
        ],
    );
    let rehearsal = ctx.clone().rehearsing();
    let before = beside(&env);

    crate::filed(&rehearsal).await;
    let recorded = super::super::recorded::Recorded::of(&rehearsal);
    let shown = legacy::overlaid(&rehearsal, store::read(&env).unwrap_or_default());

    assert_eq!(recorded.value("gluetun:countries"), Some("Belgium"));
    assert_eq!(shown.get("HOMEPAGE_VAR_LAN_HOST"), Some("10.0.0.2"));
    assert_eq!(
        crate::app::targets::recorded_secret(&rehearsal, "INDEXER_APIKEY").as_deref(),
        Some("indexer-key")
    );
    assert_eq!(
        crate::app::targets::recorded_secret(&rehearsal, "LIBRARY_CURATE_TV_API_KEY").as_deref(),
        Some("series-key")
    );
    assert_eq!(beside(&env), before, "a rehearsal writes nothing");

    assert_eq!(
        super::super::recorded::Recorded::of(&ctx).value("gluetun:countries"),
        None,
        "a run that files reads nothing before it has"
    );
}

#[test]
fn a_filed_setting_written_into_the_environment_file_by_hand_is_never_read() {
    let (ctx, env) = stacked("hand-edited", &[("VPN_COUNTRIES", "Belgium")]);
    assert!(crate::filed_stack(&ctx).is_ok());
    assert!(store::set(&env, "VPN_COUNTRIES", "Elsewhere").is_ok());
    assert!(crate::filed_stack(&ctx).is_ok());

    for run in [ctx.clone(), ctx.clone().rehearsing()] {
        let shown = legacy::overlaid(&run, store::read(&env).unwrap_or_default());
        assert_eq!(
            super::super::recorded::Recorded::of(&run).value("gluetun:countries"),
            Some("Belgium")
        );
        assert_eq!(shown.get("VPN_COUNTRIES"), Some("Belgium"));
    }
    assert_eq!(
        setting(&env, "gluetun:countries").as_deref(),
        Some("Belgium")
    );

    assert!(std::fs::remove_file(env.with_file_name(SETTINGS)).is_ok());
    assert!(crate::settings::store::marked_stack_filed(&env.with_file_name(SETTINGS)).is_ok());
    let shown = legacy::overlaid(&ctx, store::read(&env).unwrap_or_default());
    assert_eq!(
        super::super::recorded::Recorded::of(&ctx).value("gluetun:countries"),
        None
    );
    assert_eq!(shown.get("VPN_COUNTRIES"), None);
}

#[test]
fn a_rehearsal_plans_nothing_where_there_is_no_environment_file_or_it_cannot_be_read() {
    let nowhere = crate::test_support::a_context().build().rehearsing();
    let planned = super::super::filing::plan(&nowhere);
    assert!(planned.settings.is_empty() && planned.secrets.is_empty());
    assert!(
        super::super::Stores::read(&nowhere)
            .is_ok_and(|stores| stores.settings.value("gluetun:countries").is_none())
    );

    let (ctx, env) = stacked("unreadable-env", &[("VPN_COUNTRIES", "Belgium")]);
    assert!(std::fs::remove_file(&env).is_ok());
    assert!(std::fs::create_dir_all(&env).is_ok());
    let planned = super::super::filing::plan(&ctx.rehearsing());
    assert!(planned.settings.is_empty() && planned.secrets.is_empty());
}

#[test]
fn a_rehearsal_after_a_plugins_secrets_were_filed_plans_only_the_stack_and_its_credentials() {
    let (ctx, env) = stacked(
        "plugins-filed",
        &[
            ("VPN_COUNTRIES", "Belgium"),
            ("INDEXER_APIKEY", "indexer-key"),
        ],
    );
    assert!(crate::settings::store::marked_filed(&env.with_file_name(SETTINGS)).is_ok());
    let planned = super::super::filing::plan(&ctx.rehearsing());
    assert_eq!(
        planned.settings,
        [("gluetun:countries".to_owned(), "Belgium".to_owned())]
    );
    assert!(
        planned
            .secrets
            .iter()
            .all(|(_, _, from)| *from != crate::settings::Source::Recipe)
    );
    assert!(
        planned
            .secrets
            .iter()
            .any(|(name, value, _)| name == "INDEXER_APIKEY" && value == "indexer-key")
    );
}

/// Every command files first, one that only reads and one after an uninstall among them, so
/// filing on a machine that keeps nothing leaves it keeping nothing.
#[test]
fn a_machine_that_keeps_no_settings_is_left_without_any() {
    let (ctx, env) = stacked("kept-nothing", &[]);
    let _ = std::fs::remove_file(&env);
    assert!(!env.exists());

    assert!(crate::filed_stack(&ctx).is_ok());

    assert!(!env.exists());
    assert!(!env.with_file_name(SETTINGS).exists());
}
