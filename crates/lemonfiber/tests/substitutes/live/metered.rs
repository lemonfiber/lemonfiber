//! Every exporter the bundle's copies declare, scraped by the core's own scraper from the
//! stack it runs, each held to answering every series it declares.

use std::collections::BTreeSet;
use std::time::Duration;

use serde_json::Value;

use super::core::Core;
use super::{declared, step, waited};

/// How long every exporter may take to answer every series it declares.
const ANSWERED_WITHIN: Duration = Duration::from_secs(3 * 60);

/// The state a target that answered its last scrape is read back in.
const UP: &str = "up";

/// Install `plugin`, which the bundle offers, beside what `core` runs.
///
/// # Panics
///
/// Where it does not install, with what was said.
pub(super) fn beside(core: &Core, plugin: &str) {
    step(
        &core.approved_installs(&["plugin", "install", plugin]),
        plugin,
    );
}

/// Hold every service of `core` whose copy in the bundle declares an exporter to answering
/// every series it declares, `among` them, scraping them all until each does, and to
/// reading none of `replaced`, which another part stands in for, as one of its targets.
///
/// # Errors
///
/// Each that does not, as the core reads it, each of `among` that declares none, or each of
/// `replaced` that is a target still.
pub(super) fn held(core: &Core, among: &[&str], replaced: &[String]) -> Result<(), String> {
    let mut metered = metered(core);
    metered.retain(|service| !replaced.contains(service));
    let undeclared: Vec<&&str> = among
        .iter()
        .filter(|one| !metered.contains(**one))
        .collect();
    if !undeclared.is_empty() {
        return Err(format!(
            "{undeclared:?} run with no exporter among {metered:?}"
        ));
    }
    let shown = core.run(&["metrics", "show"], "");
    let targets: BTreeSet<String> = listed(&shown.said, "/data/targets")
        .filter_map(|one| one.get("service")?.as_str().map(str::to_owned))
        .collect();
    let measured: Vec<&String> = replaced
        .iter()
        .filter(|one| targets.contains(*one))
        .collect();
    if !measured.is_empty() {
        return Err(format!("{measured:?} run nowhere and are measured still"));
    }
    if metered.is_empty() {
        return Ok(());
    }
    let _scraping = core.kept_running(&["metrics", "scrape"])?;
    let mut read = String::new();
    let whole = waited(ANSWERED_WITHIN, || {
        let shown = core.run(&["metrics", "show"], "");
        let answered = answering(&shown.said);
        read = shown.printed;
        metered.is_subset(&answered)
    });
    if whole {
        println!("Every series {metered:?} declare is answered.");
        Ok(())
    } else {
        Err(format!(
            "not every series of {metered:?} is answered:\n{read}"
        ))
    }
}

/// Each service `core` runs from a plugin whose copy in the bundle declares an exporter.
fn metered(core: &Core) -> BTreeSet<String> {
    let read = core.run(&["plugin", "installed"], "");
    let named = |one: &Value, field: &str| one.get(field)?.as_str().map(str::to_owned);
    listed(&read.said, "/data/installed")
        .filter_map(|one| Some((named(one, "plugin")?, one.get("services")?.as_array()?)))
        .flat_map(|(plugin, services)| {
            services
                .iter()
                .filter_map(|placed| named(placed, "service"))
                .filter(|service| declared(&plugin, service, "metrics").is_some())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Each target `said` reads as having answered its last scrape with every series it declares.
fn answering(said: &Value) -> BTreeSet<String> {
    listed(said, "/data/targets")
        .filter(|one| one.get("state").and_then(Value::as_str) == Some(UP))
        .filter(|one| {
            one.get("missing")
                .and_then(Value::as_array)
                .is_none_or(Vec::is_empty)
        })
        .filter_map(|one| one.get("service")?.as_str().map(str::to_owned))
        .collect()
}

/// What `said` lists at `pointer`.
fn listed<'a>(said: &'a Value, pointer: &str) -> impl Iterator<Item = &'a Value> {
    said.pointer(pointer)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// Every service the bundle's copies declare an exporter for.
pub fn in_the_bundle() -> BTreeSet<String> {
    let copies = std::fs::read_dir(super::super::root().join(super::super::BUNDLED));
    copies
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|copy| super::services_in(&copy.path()))
        .filter(|service| service.get("metrics").is_some())
        .filter_map(|service| service.get("id")?.as_str().map(str::to_owned))
        .collect()
}
