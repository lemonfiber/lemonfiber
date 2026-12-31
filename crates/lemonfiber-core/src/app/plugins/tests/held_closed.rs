//! Every part of this build's bundle that belongs to whoever comes to it first, against every state
//! lemonfiber's record of it can be in.

use lemonfiber_contract::speaks;

use super::cut_short::written;
use super::embedding::unmoved;
use super::offline::watching;
use super::*;
use crate::model::Ownerless;
use crate::plugin::Installed;
use crate::ports::docker::{Health, Lifecycle};
use crate::seed::run::owning::{unowned_here, unsure, Asking, ELSEWHERE, FIELD, UNDER, UNKNOWN};
use crate::test_support::Reporting;

/// Each field a record holds of a part, with its value.
type Fields = &'static [(&'static str, &'static str)];

/// Each state of the record that does not say a part is open: a name for it, and what it holds of
/// the part; nothing where the file itself is the state.
const UNOPENED: [(&str, Fields); 6] = [
    ("lost", &[]),
    ("unreadable", &[]),
    ("restored", &[(UNKNOWN, "to-ask")]),
    ("nobodys", &[(FIELD, "not-ours")]),
    (
        "somebody-elses",
        &[(FIELD, "not-ours"), (ELSEWHERE, "somebody-else")],
    ),
    ("of-another-install", &[(FIELD, "ours"), (UNDER, "7")]),
];

/// Each part an adapter among `installed` claims, or fronts as a request service, by its id.
fn first_come(installed: &[Installed]) -> Vec<String> {
    let mut parts: Vec<String> = installed
        .iter()
        .flat_map(|one| &one.services)
        .filter(|one| {
            speaks(&one.speaks, "owner.claim", 1) || speaks(&one.speaks, "request.intake", 1)
        })
        .map(|one| one.fronts.clone().unwrap_or_else(|| one.service.clone()))
        .collect();
    parts.sort();
    parts.dedup();
    parts
}

/// Write the record at `ctx` as `fields` of each of `parts`.
fn record(ctx: &Ctx, parts: &[String], fields: Fields) {
    let mut baseline = crate::baseline::Baseline::new();
    for part in parts {
        for (field, value) in fields {
            baseline.record(part, field, value, ctx.stamp());
        }
    }
    crate::seed::run::save_baseline(ctx, &baseline);
}

/// Each port of `part` that the project at `ctx` with `installed` publishes beyond this machine,
/// itself or by another service in its place.
fn beyond(ctx: &Ctx, installed: &[Installed], part: &str) -> Vec<String> {
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the shipped stack is read");
    };
    let mut services = manifest.services.iter();
    let published = services
        .find(|service| service.id == part)
        .and_then(|service| service.port)
        .unwrap_or_default();
    let text = crate::app::project::current(ctx, &manifest, installed).text;
    let project: serde_norway::Value = serde_norway::from_str(&text).unwrap_or_default();
    let entries = project
        .get("services")
        .and_then(serde_norway::Value::as_mapping);
    entries
        .into_iter()
        .flat_map(serde_norway::Mapping::keys)
        .filter_map(serde_norway::Value::as_str)
        .flat_map(|service| written(&text, service).1)
        .filter(|one| one.contains(&format!(":{published}:")) && !one.starts_with("127.0.0.1:"))
        .collect()
}

/// **No part that belongs to whoever comes first is published to the household unless the record
/// says it is open**: neither as the stack's own nor as its plugin, whatever became of the record.
/// One recorded lemonfiber's with no install named is published at once.
#[tokio::test]
async fn nothing_that_belongs_to_whoever_comes_first_is_open_without_a_record_of_it() {
    let installed = crate::test_support::adapted::installed_parts();
    let parts = first_come(&installed);
    for named in [
        "audiobookshelf",
        "calibre-web-automated",
        "navidrome",
        "seerr",
    ] {
        assert!(parts.iter().any(|part| part == named), "{parts:?}");
    }
    let none: &[Installed] = &[];
    for (state, fields) in UNOPENED {
        let ctx = unmoved(&format!("held-closed-{state}"), &watching());
        record(&ctx, &parts, fields);
        let at = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE);
        let at = at.unwrap_or_default();
        match state {
            "lost" => assert!(std::fs::remove_file(&at).is_ok()),
            "unreadable" => assert!(std::fs::write(&at, "{").is_ok()),
            _ => {}
        }
        for (how, installed) in [("own", none), ("plugin", &installed)] {
            for part in &parts {
                let open = beyond(&ctx, installed, part);
                assert!(open.is_empty(), "{state} {how} {part}: {open:?}");
            }
        }
    }

    let ctx = unmoved("held-closed-open", &watching());
    record(&ctx, &parts, &[(FIELD, "ours")]);
    for installed in [none, &installed] {
        for part in ["audiobookshelf", "seerr"] {
            assert!(!beyond(&ctx, installed, part).is_empty(), "{part}");
        }
    }
}

/// **The stack's own service that nothing records the holder of is said to be closed**, with why,
/// that nothing of it is lost, and the way on; one that does not run is not named.
#[tokio::test]
async fn the_stacks_own_service_with_no_record_is_said_to_be_closed() {
    let mut ctx = unmoved("held-closed-said", &watching());
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["navidrome"],
        Lifecycle::Running,
        Health::Healthy,
    ));

    let said = unowned_here(&ctx, Asking::BesideTheClaimed).await;

    let [one] = said.as_slice() else {
        unreachable!("one of them runs: {said:?}")
    };
    let stands = (one.service.as_str(), one.standing);
    assert_eq!(stands, ("navidrome", Ownerless::Unrecorded));
    assert!(one.why.contains("are as they were"), "{one:?}");
    assert!(one.remedy.detail.is_some(), "{one:?}");
    let skipped = unsure(&ctx).await.into_iter().any(|one| {
        matches!(&one.state, crate::seed::State::Skipped { reason }
            if reason.contains("nothing here records who holds it"))
    });
    assert!(skipped);
}

/// One still published to the household, by itself or by the proxy in its place, is said to be
/// reachable until a start closes it.
#[tokio::test]
async fn the_stacks_own_service_that_still_runs_open_is_said_to_be_reachable() {
    for (part, publisher, port) in [("navidrome", "navidrome", 4533), ("seerr", "caddy", 5055)] {
        let mut ctx = unmoved(&format!("held-closed-open-{part}"), &watching());
        let running = Reporting::holding(
            &["navidrome", "seerr", "caddy"],
            Lifecycle::Running,
            Health::Healthy,
        );
        ctx.seams.engine = Arc::new(running.publishing(&[(publisher, "0.0.0.0", port)]));

        let said = unowned_here(&ctx, Asking::BesideTheClaimed).await;

        let standing = said.iter().find(|one| one.service == part);
        let standing = standing.map(|one| one.standing);
        assert_eq!(standing, Some(Ownerless::Reachable), "{said:?}");
    }
}
