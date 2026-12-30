use std::collections::BTreeMap;

use lemonfiber_fixtures::support::Reporting;

use super::{Asked, GuardedCheck};
use crate::doctor::{Category, Check, Verdict};
use crate::error::codes::stack::{GUARD_ALONE, GUARD_AWAITED, GUARD_OVERHEARD};
use crate::fence::lasting::{Lifts, LIFTS_HELD};
use crate::ports::docker::{Health, Lifecycle};

/// A project with `client` inside the network of `guard`.
const SHARING: &str = "\
services:
  guard:
    image: guard:1
  client:
    image: client:1
    network_mode: service:guard
";

/// A project in which no service runs inside another's network.
const APART: &str = "services:\n  guard:\n    image: guard:1\n";

/// What `asked` finds over `engine` in `project`.
async fn found(name: &str, project: &str, engine: Reporting, asked: Asked) -> Option<Verdict> {
    let ctx = crate::test_support::egress::sheltering(&format!("guarded-{name}"), engine);
    let directory = crate::app::project::directory(&ctx)?;
    std::fs::create_dir_all(&directory).ok()?;
    std::fs::write(directory.join(crate::project::FILE), project).ok()?;
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let check = GuardedCheck::new(ctx, manifest, asked);
    assert_eq!(check.category(), Category::Services);
    let mut findings = check.run().await;
    assert_eq!(findings.len(), 1);
    let finding = findings.pop()?;
    assert_eq!(
        check.reports().map(|one| one.check),
        Some(finding.check.clone())
    );
    Some(finding.verdict)
}

/// The guard running, and the client as `lifecycle` says.
fn client(lifecycle: Lifecycle) -> Reporting {
    Reporting::holding(&["client"], lifecycle, Health::None).alongside(Reporting::holding(
        &["guard"],
        Lifecycle::Running,
        Health::Healthy,
    ))
}

#[tokio::test]
async fn one_that_waits_for_its_guard_is_named_and_not_as_one_that_keeps_restarting() {
    for (index, lifecycle) in [Lifecycle::Running, Lifecycle::Restarting]
        .into_iter()
        .enumerate()
    {
        let engine = client(lifecycle).saying("client", "fence: not started yet: /init waits");
        let verdict = found(&format!("waits-{index}"), SHARING, engine, Asked::Awaited).await;

        let Some(Verdict::Fail(problem)) = verdict else {
            unreachable!("one that waits is not up, but {verdict:?}");
        };
        assert_eq!(problem.code, GUARD_AWAITED);
        assert_eq!(problem.summary, "Not started yet: client in guard's");
    }
}

#[tokio::test]
async fn one_that_did_not_come_back_is_named_and_one_that_was_stopped_is_not() {
    for (name, engine, down) in [
        ("fell", client(Lifecycle::Exited).exiting(128), true),
        (
            "waited",
            client(Lifecycle::Exited)
                .exiting(128)
                .saying("client", "fence: not started yet: /init waits"),
            true,
        ),
        ("created", client(Lifecycle::Created), true),
        ("ended", client(Lifecycle::Exited).exiting(0), false),
        ("paused", client(Lifecycle::Paused), false),
        ("up", client(Lifecycle::Running), false),
    ] {
        match found(name, SHARING, engine, Asked::Awaited).await {
            Some(Verdict::Fail(problem)) if down => {
                assert_eq!(problem.summary, "Down: client in guard's", "{name}");
            }
            verdict => assert!(
                !down && matches!(verdict, Some(Verdict::Pass { .. })),
                "{name}: {verdict:?}"
            ),
        }
    }
}

#[tokio::test]
async fn an_engine_that_does_not_answer_is_unverified_and_no_such_service_skipped() {
    let absent = found("absent", SHARING, Reporting::absent(), Asked::Awaited).await;
    assert!(matches!(absent, Some(Verdict::Unverified { .. })));
    let apart = found("apart", APART, client(Lifecycle::Running), Asked::Awaited).await;
    assert!(matches!(apart, Some(Verdict::Skipped { .. })));
}

#[tokio::test]
async fn a_guard_that_is_not_closed_from_its_first_moment_is_a_warning() {
    let engine = client(Lifecycle::Running);
    let verdict = found("alone", SHARING, engine, Asked::Closed).await;

    let Some(Verdict::Warn(problem)) = verdict else {
        unreachable!("nothing showed the engine takes it, and yet {verdict:?}");
    };
    assert_eq!(problem.code, GUARD_ALONE);
    assert!(problem.summary.contains("gluetun"), "{problem:?}");
}

/// What the check of the guards finds on a machine whose guard reads its last rules from a
/// file and is closed over both families, with what runs inside it where `sheltered` and nothing
/// otherwise.
async fn closed(name: &str, sheltered: bool, asked: Asked) -> Option<Verdict> {
    let ctx = crate::test_support::egress::sheltering(name, client(Lifecycle::Running));
    let mut manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    if !sheltered {
        let kept = crate::app::plugins::kept_at(&ctx);
        crate::app::record::keep(kept.as_deref(), &crate::plugin::Register::empty()).ok()?;
        for service in &mut manifest.services {
            service.network = None;
        }
    }
    let rules = Some("/iptables/post-rules.txt");
    let manifest = crate::test_support::egress::lasting(manifest, rules);
    let lifts = Lifts {
        four: true,
        six: true,
    };
    let shown: BTreeMap<String, Lifts> = manifest
        .services
        .iter()
        .filter(|service| service.guards_egress())
        .map(|service| (service.reference(), lifts))
        .collect();
    let directory = crate::app::project::directory(&ctx)?;
    std::fs::create_dir_all(&directory).ok()?;
    std::fs::write(
        directory.join(LIFTS_HELD),
        serde_json::to_string(&shown).ok()?,
    )
    .ok()?;
    let check = GuardedCheck::new(ctx, manifest, asked);
    Some(check.run().await.pop()?.verdict)
}

#[tokio::test]
async fn a_guard_closed_from_its_first_moment_passes_and_one_with_nothing_inside_is_skipped() {
    let passed = closed("guarded-closed", true, Asked::Closed).await;
    assert!(matches!(passed, Some(Verdict::Pass { .. })), "{passed:?}");
    for asked in [Asked::Closed, Asked::Names] {
        let empty = closed(&format!("guarded-empty-{asked:?}"), false, asked).await;
        assert!(matches!(empty, Some(Verdict::Skipped { .. })), "{empty:?}");
    }
}

/// What the check of the resolvers on this machine finds, where the fence image exits with
/// `exit` having written `said`.
async fn overheard(name: &str, exit: i64, said: &str) -> Option<Verdict> {
    let program = lemonfiber_fixtures::proving::Proving::exiting(exit, said);
    let ctx = crate::test_support::egress::sheltering(name, client(Lifecycle::Running))
        .with_program(program);
    let directory = crate::app::project::directory(&ctx)?;
    std::fs::create_dir_all(&directory).ok()?;
    let here = crate::fence::addresses(&["192.168.1.5".parse().ok()?]);
    std::fs::write(directory.join(crate::fence::HELD), here).ok()?;
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok()?;
    let check = GuardedCheck::new(ctx, manifest, Asked::Names);
    Some(check.run().await.pop()?.verdict)
}

#[tokio::test]
async fn a_resolver_on_this_machine_is_said_with_where_it_answers_and_whose_network_it_is() {
    let verdict = overheard("overheard-warned", 0, "192.168.1.5\n").await;
    let Some(Verdict::Warn(problem)) = verdict else {
        unreachable!("a resolver answers here, and yet {verdict:?}");
    };
    assert_eq!(problem.code, GUARD_OVERHEARD);
    for word in ["192.168.1.5", "gluetun", "outside the VPN"] {
        assert!(problem.summary.contains(word), "{problem:?}");
    }

    let none = overheard("overheard-none", 0, "").await;
    assert!(matches!(none, Some(Verdict::Pass { .. })), "{none:?}");
    let unknown = overheard("overheard-unknown", 1, "").await;
    assert!(
        matches!(unknown, Some(Verdict::Unverified { .. })),
        "{unknown:?}"
    );
}
