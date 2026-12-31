use crate::app::Ctx;
use crate::config::{Protocols, Settings};
use crate::model::{BootOutcome, BootReport, BootTunnel, Down, Fell};
use crate::test_support::spoke;
use crate::test_support::Holds as _;

use super::super::tests::{
    asked, asked_for_the_library, awake, ctx_answering, ctx_at, ctx_coming_back, never_there,
    plugged_in, run, settings_at, Machine,
};
use super::super::{confirmed, kept_apart};
use super::{booted, verified};

/// What the read answers for `ctx`, or why it refused.
async fn read(ctx: &Ctx) -> Result<BootReport, String> {
    booted(ctx).await.map_err(|problem| problem.summary)
}

/// The same records, read on a machine that started at `at`, or will not say.
fn restarted(settings: Settings, at: Option<u64>) -> Ctx {
    let machine = Machine {
        at,
        power: plugged_in(0).power,
    };
    ctx_answering(settings, machine, awake(), spoke(""))
}

#[tokio::test]
async fn a_stack_that_came_back_is_read_as_passed_against_the_restart_it_followed() {
    let (settings, dir) = settings_at("kept-came-back");
    let ctx = ctx_coming_back(settings).holding(dir);
    asked_for_the_library(&ctx);
    let _ = run(&ctx).await;

    let report = read(&ctx).await.unwrap_or_default();

    assert_eq!(report.booted_at, Some(1_000));
    let verified = report.verified.clone();
    assert_eq!(
        verified
            .as_ref()
            .map(|one| (one.against, one.outcome, one.tunnel.clone())),
        Some((Some(1_000), BootOutcome::Passed, BootTunnel::NotChecked)),
        "{report:?}"
    );
    assert!(verified
        .as_ref()
        .is_some_and(|one| one.not_back.is_empty() && one.said.is_none()));
    assert_eq!(report.last_verified, verified);
    assert_eq!(
        (report.declined, report.failing_since, report.failed_boots),
        (None, None, None)
    );
}

#[tokio::test]
async fn a_stack_back_without_its_tunnel_is_read_as_failed_with_the_condition_counted() {
    let (settings, dir) = settings_at("kept-no-tunnel");
    let ctx = ctx_coming_back(Settings {
        protocols: Protocols::both(),
        ..settings
    })
    .holding(dir);
    asked_for_the_library(&ctx);
    let _ = run(&ctx).await;

    let report = read(&ctx).await.unwrap_or_default();

    let verified = report.verified.as_ref();
    assert_eq!(verified.map(|one| one.outcome), Some(BootOutcome::Failed));
    assert!(
        verified.is_some_and(|one| matches!(
            &one.tunnel,
            BootTunnel::NotEstablished { said } if said.contains("its tunnel did not")
        ) && one
            .said
            .as_deref()
            .is_some_and(|said| said.contains("its tunnel did not"))),
        "{report:?}"
    );
    assert_eq!(report.failed_boots, Some(0));
    assert!(report.failing_since.is_some(), "{report:?}");
}

#[tokio::test]
async fn a_start_compose_refused_is_read_as_failed_with_what_it_said() {
    let ctx = ctx_at("kept-refused", plugged_in(1_000), awake());
    asked(
        &ctx,
        &crate::autostart::Returning::default().answering(true),
    );
    let _ = run(&ctx).await;

    let report = read(&ctx).await.unwrap_or_default();

    let verified = report.verified.as_ref();
    assert_eq!(verified.map(|one| one.outcome), Some(BootOutcome::Failed));
    assert!(verified.is_some_and(|one| one.said.is_some()), "{report:?}");
    assert!(report.failing_since.is_some());
}

#[tokio::test]
async fn a_run_that_started_nothing_is_read_with_why_and_no_verification() {
    let declined = ctx_at("kept-not-asked", plugged_in(1_000), awake());
    let _ = run(&declined).await;
    let report = read(&declined).await.unwrap_or_default();
    assert!(report.verified.is_none() && report.last_verified.is_none());
    assert!(
        report
            .declined
            .is_some_and(|said| said.contains("not asked to start")),
        "a decline is kept against the restart it followed"
    );

    let absent = ctx_at("kept-no-engine", plugged_in(1_000), never_there());
    asked(
        &absent,
        &crate::autostart::Returning::default().answering(true),
    );
    let _ = run(&absent).await;
    assert_eq!(
        read(&absent).await.ok().and_then(|report| report.declined),
        Some(super::super::ENGINE_NEVER_CAME.to_owned())
    );
}

#[tokio::test]
async fn a_verification_after_an_earlier_restart_is_never_read_as_the_latest() {
    let (settings, dir) = settings_at("kept-earlier");
    let ctx = ctx_coming_back(settings.clone()).holding(dir);
    asked_for_the_library(&ctx);
    let _ = run(&ctx).await;

    for at in [Some(2_000), None] {
        let report = read(&restarted(settings.clone(), at))
            .await
            .unwrap_or_default();
        assert_eq!(report.booted_at, at);
        assert_eq!(report.verified, None, "{at:?}");
        assert_eq!(
            report.last_verified.map(|one| one.against),
            Some(Some(1_000)),
            "{at:?}"
        );
    }
}

#[tokio::test]
async fn a_rehearsed_boot_keeps_nothing_to_read() {
    let (settings, dir) = settings_at("kept-rehearsed");
    let ctx = ctx_coming_back(settings).holding(dir).rehearsing();
    asked_for_the_library(&ctx);
    let _ = run(&ctx).await;

    let report = read(&ctx).await.unwrap_or_default();

    assert_eq!(
        (report.verified, report.last_verified, report.declined),
        (None, None, None)
    );
}

#[tokio::test]
async fn a_record_that_cannot_be_read_is_refused_naming_it_rather_than_read_as_none() {
    for (name, record) in [
        ("kept-damaged", crate::config::paths::BOOT),
        ("kept-damaged-conditions", crate::config::paths::CONDITIONS),
    ] {
        let ctx = ctx_at(name, plugged_in(1_000), awake());
        let path = crate::app::targets::beside_env(&ctx, record);
        if let Some(path) = &path {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, "{ not json");
        }

        let refused = read(&ctx).await.err();

        let named = path.map(|path| path.display().to_string());
        assert!(
            refused.is_some_and(|said| named.is_some_and(|named| said.contains(&named))),
            "{name}"
        );
    }
}

/// A tunnel finding of `verdict`.
fn finding(verdict: crate::doctor::Verdict) -> crate::doctor::Finding {
    crate::doctor::Finding {
        check: "vpn.tunnel".to_owned(),
        category: crate::doctor::Category::Vpn,
        title: "The tunnel is up".to_owned(),
        service: None,
        service_name: None,
        caused_by: None,
        said: None,
        onset: None,
        verdict,
        origin: crate::origin::Origin::Bundled,
        disruptive: None,
    }
}

#[test]
fn a_tunnel_is_held_where_a_check_of_it_passed_and_not_checked_where_none_did() {
    use crate::doctor::Verdict;
    let passed = finding(Verdict::Pass { note: None });
    let skipped = finding(Verdict::Skipped {
        reason: "no tunnel".to_owned(),
    });
    assert_eq!(
        super::super::found(&[passed, skipped.clone()]),
        BootTunnel::Held
    );
    assert_eq!(super::super::found(&[skipped]), BootTunnel::NotChecked);
    assert_eq!(super::super::found(&[]), BootTunnel::NotChecked);
}

/// What did not follow a start nobody asked for is kept with what the start came to, and the
/// run's own answer, which the service manager reads as the job's, no longer holds it.
#[tokio::test]
async fn what_did_not_follow_a_start_at_boot_is_kept_and_not_answered() {
    let (settings, dir) = settings_at("kept-unsettled");
    let ctx = ctx_coming_back(settings).holding(dir);
    asked_for_the_library(&ctx);
    let mut report = run(&ctx)
        .await
        .unwrap_or_else(|why| unreachable!("the stack came back: {why:?}"));
    let failed = crate::model::Unsettled {
        step: "The proxy's routes".to_owned(),
        why: crate::error::Reason::quoting("it did not answer", vec!["a line it wrote".to_owned()]),
        remedy: crate::error::Remedy::new("Try it again").with_detail("lemonfiber seed"),
        kept: false,
    };
    let left_alone = crate::model::Unsettled {
        kept: true,
        ..failed.clone()
    };
    report.unsettled = vec![failed, left_alone];

    let tunnel = BootTunnel::NotChecked;
    verified(&ctx, BootOutcome::Passed, Some(&report), tunnel, None).await;

    let kept = read(&ctx).await.unwrap_or_default();
    assert_eq!(
        kept.verified.clone().map(|one| one.unsettled).as_ref(),
        Some(&report.unsettled)
    );
    let keys = crate::app::outcome::unquoted::boot(kept).verified;
    assert_eq!(
        keys.map(|one| {
            one.unsettled
                .iter()
                .map(|left| left.why.to_the_operator())
                .collect::<Vec<_>>()
        }),
        Some(vec!["it did not answer".to_owned(); 2])
    );
    assert!(kept_apart(report).unsettled.is_empty());
}

/// **A boot after which a service did not stay up did not come back**, and names it.
#[tokio::test]
async fn a_boot_after_which_a_service_did_not_stay_up_is_read_as_failed_naming_it() {
    let (settings, dir) = settings_at("kept-down");
    let ctx = ctx_coming_back(settings).holding(dir);
    asked_for_the_library(&ctx);
    let mut report = run(&ctx)
        .await
        .unwrap_or_else(|why| unreachable!("the stack came back: {why:?}"));
    report.down = vec![Down {
        service: "server".to_owned(),
        name: "The server".to_owned(),
        how: Fell::KeepsRestarting,
        said: Vec::new(),
        because: None,
    }];

    confirmed(&ctx, &report).await;

    let kept = read(&ctx).await.unwrap_or_default();
    assert_eq!(
        kept.verified.map(|one| (one.outcome, one.said)),
        Some((
            BootOutcome::Failed,
            Some("The server did not stay up".to_owned())
        ))
    );
    assert_eq!(kept.failed_boots, Some(0));
}
