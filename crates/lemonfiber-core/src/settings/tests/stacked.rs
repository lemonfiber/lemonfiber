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
fn each_setting_of_the_table_is_one_the_stack_or_the_core_reads() {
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
        assert!(journal(&machine.ctx)
            .iter()
            .rev()
            .find(|change| matches!(change.kind, Kind::Setting { .. }))
            .is_some_and(|last| matches!(
                &last.kind,
                Kind::Setting {
                    name,
                    previous: None,
                    current: Some(current),
                    default: Some(_),
                } if name == row.name && *current == value
            )));

        let cleared = agreed(&machine.ctx, row.name, None).await;

        assert_eq!(setting(&machine.env, row.name), None);
        assert_eq!(line(&machine.env, row.key), None, "{}", row.name);
        assert!(cleared.ok().is_some_and(|report| report
            .settings
            .iter()
            .any(|one| one.name == row.name && one.value.is_none())));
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
fn stores_that_cannot_be_read_answer_nothing_and_the_file_is_never_read_in_their_place() {
    let (_ctx, env) = stacked("unread-stores", &[("VPN_COUNTRIES", "Sweden")]);
    assert!(std::fs::write(env.with_file_name(SETTINGS), "not a store").is_ok());
    assert!(std::fs::write(env.with_file_name(SECRETS), "not a store").is_ok());
    let file = store::read(&env).unwrap_or_default();

    let overlaid = legacy::answered(&crate::settings::Stores::beside(&env), file);

    assert_eq!(overlaid.get("VPN_COUNTRIES"), None);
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

/// A rehearsal files nothing, so it reads each credential as filing would keep it. A setting is
/// read from the settings store alone, by a rehearsal too.
#[tokio::test]
async fn a_rehearsal_reads_a_credential_as_filing_would_keep_it_and_writes_nothing() {
    let (ctx, env) = stacked(
        "rehearsed-reads",
        &[
            ("VPN_COUNTRIES", "Belgium"),
            ("INDEXER_APIKEY", "indexer-key"),
            ("LIBRARY_CURATE_TV_API_KEY", "series-key"),
        ],
    );
    let rehearsal = ctx.clone().rehearsing();
    let before = beside(&env);

    crate::filed(&rehearsal).await;

    for (key, held) in [
        ("INDEXER_APIKEY", "indexer-key"),
        ("LIBRARY_CURATE_TV_API_KEY", "series-key"),
    ] {
        assert_eq!(
            crate::app::targets::recorded_secret(&rehearsal, key).as_deref(),
            Some(held),
            "{key}"
        );
        assert_eq!(
            crate::app::targets::recorded_secret(&ctx, key),
            None,
            "a run that files reads nothing before it has"
        );
    }
    assert_eq!(
        super::super::recorded::Recorded::of(&rehearsal).value("gluetun:countries"),
        None
    );
    assert_eq!(beside(&env), before, "a rehearsal writes nothing");
}

/// A setting a service of the stack or the core reads is held in the settings store. Written
/// into the environment file by hand it is neither read nor moved, whether or not the store holds
/// one.
#[tokio::test]
async fn a_setting_written_into_the_environment_file_by_hand_is_never_read_nor_moved() {
    for (tag, held) in [("held", Some("Belgium")), ("unheld", None)] {
        let (ctx, env) = stacked(
            &format!("hand-edited-{tag}"),
            &[("VPN_COUNTRIES", "Elsewhere")],
        );
        assert!(crate::settings::store::recorded(
            &env.with_file_name(SETTINGS),
            &[("gluetun:countries", held)].into()
        )
        .is_ok());

        crate::filed(&ctx).await;

        for run in [ctx.clone(), ctx.clone().rehearsing()] {
            let shown = legacy::overlaid(&run, store::read(&env).unwrap_or_default());
            assert_eq!(
                super::super::recorded::Recorded::of(&run).value("gluetun:countries"),
                held,
                "{tag}"
            );
            assert_eq!(shown.get("VPN_COUNTRIES"), held, "{tag}");
        }
        assert_eq!(setting(&env, "gluetun:countries").as_deref(), held, "{tag}");
        assert_eq!(line(&env, "VPN_COUNTRIES").as_deref(), Some("Elsewhere"));
    }
}

#[test]
fn a_rehearsal_takes_nothing_in_where_there_is_no_environment_file_or_it_cannot_be_read() {
    let nowhere = crate::test_support::a_context().build().rehearsing();
    assert!(super::super::filing::waiting(&nowhere).is_empty());
    assert!(super::super::Stores::read(&nowhere)
        .is_ok_and(|stores| stores.settings.value("gluetun:countries").is_none()));

    let (ctx, env) = stacked("unreadable-env", &[("INDEXER_APIKEY", "indexer-key")]);
    assert!(std::fs::remove_file(&env).is_ok());
    assert!(std::fs::create_dir_all(&env).is_ok());
    assert!(super::super::filing::waiting(&ctx.rehearsing()).is_empty());
}

/// Every command files first, one that only reads and one after an uninstall among them, so
/// filing on a machine that keeps nothing leaves it keeping nothing.
#[tokio::test]
async fn a_machine_that_keeps_no_settings_is_left_without_any() {
    let (ctx, env) = stacked("kept-nothing", &[]);
    let _ = std::fs::remove_file(&env);
    assert!(!env.exists());

    crate::filed(&ctx).await;

    assert!(!env.exists());
    assert!(!env.with_file_name(SETTINGS).exists());
    assert!(!env.with_file_name(SECRETS).exists());
}
