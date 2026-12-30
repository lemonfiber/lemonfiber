//! What an install's claim leaves in the baseline: that lemonfiber holds the part, under
//! that install, kept only while the install stands and carried across an update.

use std::sync::Arc;

use super::super::{installing, removing, source, updating};
use super::{answering_claims, asked, baseline_of, claimed_over, claiming, keyed, CLAIM};
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::http::Http;
use lemonfiber_fixtures::support::{Recording, Reporting};

/// A recipe run before the install is recorded, whose one call nothing answers.
const PREPARING: &str = r#"
[[recipe]]
id    = "prepare"
title = "Prepare the library"
why   = "To have it ready"

[[recipe.step]]
id     = "prepare"
call   = { method = "POST", to = "komga", path = "/api/prepare" }
expect = { status = 200 }

[requires]
capabilities = ["recipe.run"]
"#;

/// What the baseline at `ctx` records of who holds the part.
fn recorded(ctx: &crate::app::Ctx) -> Option<String> {
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    baseline
        .expected("komga", crate::seed::run::owning::FIELD)
        .map(str::to_owned)
}

#[tokio::test]
async fn an_install_put_back_after_its_claim_leaves_no_record_that_lemonfiber_holds_the_part() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let ctx = claimed_over("claim-recorded-put-back", &http);

    let failed = installing(
        &ctx,
        &source("claim-put-back", &format!("{}{PREPARING}", claiming())),
    )
    .await
    .err();

    assert!(
        failed
            .as_ref()
            .is_some_and(|one| one.meaning.starts_with("The install was put back")),
        "{failed:?}"
    );
    assert_eq!(asked(&http, CLAIM), 1, "the part was claimed first");
    assert!(baseline_of(&ctx).exists(), "the claim was recorded");
    assert_eq!(recorded(&ctx), None);
}

#[tokio::test]
async fn a_plugin_removed_leaves_no_record_that_lemonfiber_holds_its_part() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let ctx = claimed_over("claim-recorded-removed", &http);
    let installed = installing(&ctx, &source("claim-removed", &claiming())).await;
    assert!(installed.is_ok(), "{installed:?}");
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));

    let removed = removing(&ctx, "komga").await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(recorded(&ctx), None);
}

/// The record goes before the part is touched, so a removal cut off in between leaves no record
/// that speaks for a part whose data it took.
#[tokio::test]
async fn a_plugins_record_is_forgotten_before_its_part_is_touched() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-before", &http);
    let installed = installing(&ctx, &source("claim-before", &claiming())).await;
    assert!(installed.is_ok(), "{installed:?}");
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (noting, at) = (Arc::clone(&seen), baseline_of(&ctx));
    let note = move || {
        let kept = std::fs::read_to_string(&at).unwrap_or_default();
        if let Ok(mut seen) = noting.lock() {
            seen.push(kept.contains("\"ours\""));
        }
    };
    let also = note.clone();
    let answering = lemonfiber_fixtures::support::spoke("");
    ctx.seams.runner = Arc::new(
        lemonfiber_fixtures::support::Recording::answering(Ok(answering))
            .on("rm", note)
            .on("stop", also),
    );

    let removed = removing(&ctx, "komga").await;

    assert!(removed.is_ok(), "{removed:?}");
    let recorded = seen.lock().map(|seen| seen.clone()).unwrap_or_default();
    assert!(
        !recorded.is_empty() && !recorded.contains(&true),
        "{recorded:?}"
    );
}

/// What a start of the part at `ctx`, whose adapter answers 500 to who holds it, asked.
async fn silently_started(ctx: &mut crate::app::Ctx) -> Vec<crate::seed::run::owning::Asked> {
    ctx.seams.http = answering_claims(&["500"], "ours", 200) as Arc<dyn Http>;
    let started = ["komga".to_owned()];
    let Ok(asked) = crate::seed::run::owning::claimed_at_start(ctx, &started, (None, &[])).await
    else {
        unreachable!("what is installed could not be read")
    };
    asked
}

/// Whether a start of the part at `ctx`, whose adapter answers 500 to who holds it, leaves
/// it running on lemonfiber's record rather than stopping it.
async fn left_on_its_record(ctx: &mut crate::app::Ctx) -> bool {
    let asked = silently_started(ctx).await;
    asked.len() == 1
        && asked
            .iter()
            .all(|one| one.part == "komga" && one.unchecked().is_some() && one.unheld().is_none())
}

/// Whether a start of the part at `ctx`, whose adapter answers 500 to who holds it, stops
/// it as held by nobody lemonfiber trusts.
async fn stopped_unheld(ctx: &mut crate::app::Ctx) -> bool {
    let asked = silently_started(ctx).await;
    asked.len() == 1
        && asked
            .iter()
            .all(|one| one.part == "komga" && one.unheld().is_some())
}

/// The claiming plugin's manifest at the next version.
fn next(manifest: &str) -> String {
    manifest.replace(r#"version     = "1.2.0""#, r#"version     = "1.3.0""#)
}

#[tokio::test(start_paused = true)]
async fn a_part_claimed_and_then_updated_is_left_running_on_its_record_by_a_start_that_cannot_ask()
{
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-updated", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-updated", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    ctx.seams.http = answering_claims(&["ours", "", "ours"], "ours", 200) as Arc<dyn Http>;

    let updated = updating(
        &ctx,
        &source("claim-recorded-updated-next", &next(&manifest)),
    )
    .await;

    assert!(updated.is_ok(), "{updated:?}");
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert!(left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_update_was_put_back_is_left_running_on_its_record_by_a_start_that_cannot_ask()
{
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-unwound", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-unwound", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let again = answering_claims(&["ours", "", "ours"], "ours", 200);
    ctx.seams.http = Arc::clone(&again) as Arc<dyn Http>;
    let failing = format!("{}{PREPARING}", next(&manifest));

    let updated = updating(&ctx, &source("claim-recorded-unwound-next", &failing)).await;

    assert!(updated.is_err(), "{updated:?}");
    assert!(
        asked(&again, "/api/prepare") > 0,
        "the new version got as far as its recipe"
    );
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert!(left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_part_first_claimed_by_an_update_that_was_put_back_is_left_with_no_record() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-unclaimed", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-unclaimed", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    let Ok(register) = crate::app::plugins::read(&ctx) else {
        unreachable!("what is installed could not be read")
    };
    for one in register.installed() {
        assert!(crate::seed::run::owning::forgotten(&ctx, one).is_ok());
    }
    assert_eq!(
        recorded(&ctx),
        None,
        "the version it replaces never claimed it"
    );
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let again = answering_claims(&["ours", "", "ours"], "ours", 200);
    ctx.seams.http = Arc::clone(&again) as Arc<dyn Http>;
    let failing = format!("{}{PREPARING}", next(&manifest));

    let updated = updating(&ctx, &source("claim-recorded-unclaimed-next", &failing)).await;

    assert!(updated.is_err(), "{updated:?}");
    assert_eq!(asked(&again, CLAIM), 1, "the new version claimed it");
    assert_eq!(recorded(&ctx), None);
    assert!(!left_on_its_record(&mut ctx).await);
}

/// The claiming plugin's manifest at the next version, its adapter held back until a
/// setting nobody gave is given, so the update asks no claim, and `changing` made of it.
fn held_back(manifest: &str, changing: impl Fn(String) -> String) -> String {
    changing(next(manifest)).replacen(
        "[[proof]]",
        "[service.env]\nKOMGA_TOKEN = { setting = \"komga:token\", default = \"\", recorded_with = \
         \"0000\" }\n\n[[proof]]",
        1,
    )
}

/// The context `name` the claiming plugin was installed and claimed into, its record then
/// written under no install where `unstamped`, then updated to `next` with no claim asked.
async fn updated_unasked(
    name: &str,
    unstamped: bool,
    next: impl Fn(&str) -> String,
) -> (crate::app::Ctx, Option<String>) {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over(name, &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source(name, &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    let under = under(&ctx);
    assert!(under.is_some(), "the install's claim is recorded under it");
    if unstamped {
        let (mut baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
        baseline.forget("komga", crate::seed::run::owning::UNDER);
        crate::seed::run::save_baseline(&ctx, &baseline);
    }
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let again = answering_claims(&["ours", "", "ours"], "ours", 200);
    ctx.seams.http = Arc::clone(&again) as Arc<dyn Http>;

    let updated = updating(&ctx, &source(&format!("{name}-next"), &next(&manifest))).await;

    assert!(updated.is_ok(), "{updated:?}");
    assert_eq!(asked(&again, CLAIM), 0, "the update asked no claim");
    (ctx, under)
}

/// The install the baseline at `ctx` records lemonfiber's claim of the part under.
fn under(ctx: &crate::app::Ctx) -> Option<String> {
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    baseline
        .expected("komga", crate::seed::run::owning::UNDER)
        .map(str::to_owned)
}

#[tokio::test(start_paused = true)]
async fn a_part_an_update_held_back_keeping_its_data_and_adapter_is_carried_on_its_record() {
    let (mut ctx, was) = updated_unasked("claim-recorded-held", false, |manifest| {
        held_back(manifest, |kept| kept)
    })
    .await;

    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert_ne!(under(&ctx), was, "the record is under the new install");
    assert!(under_the_install(&ctx), "the record names the new install");
    assert!(left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_part_an_update_held_back_mounting_more_is_not_carried_and_is_stopped() {
    let (mut ctx, was) = updated_unasked("claim-recorded-mounted", false, mounting_more).await;

    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert_eq!(
        under(&ctx),
        was,
        "the record stays under the install it was made under"
    );
    assert!(stopped_unheld(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_part_an_update_leaves_no_claiming_adapter_is_not_carried() {
    let (ctx, was) = updated_unasked("claim-recorded-unadapted", false, |manifest| {
        held_back(manifest, |kept| {
            kept.replace(
                r#"speaks      = ["media.serve@1", "owner.claim@1"]"#,
                r#"speaks      = ["media.serve@1"]"#,
            )
        })
    })
    .await;

    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert_eq!(
        under(&ctx),
        was,
        "the record stays under the install it was made under"
    );
    assert!(
        !under_the_install(&ctx),
        "the record is not under the new install"
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_an_update_gives_another_claiming_adapter_is_not_carried() {
    let (ctx, was) = updated_unasked("claim-recorded-readapted", false, |manifest| {
        held_back(manifest, |kept| {
            kept.replace(
                r#"id          = "komga-adapter""#,
                r#"id          = "komga-claimer""#,
            )
        })
    })
    .await;

    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    assert_eq!(
        under(&ctx),
        was,
        "the record stays under the install it was made under"
    );
    assert!(
        !under_the_install(&ctx),
        "the record is not under the new install"
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_an_update_found_open_after_its_claim_was_refused_loses_its_record_when_put_back() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-refused", &http);
    let manifest = claiming();
    let installed = installing(&ctx, &source("claim-recorded-refused", &manifest)).await;
    assert!(installed.is_ok(), "{installed:?}");
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let again = answering_claims(&["ours", "", "open"], "refused", 200);
    ctx.seams.http = Arc::clone(&again) as Arc<dyn Http>;

    let updated = updating(
        &ctx,
        &source("claim-recorded-refused-next", &next(&manifest)),
    )
    .await;

    let recorded_back = updated
        .as_ref()
        .ok()
        .and_then(|one| one.update.as_ref())
        .map(|one| one.install.recorded);
    assert_eq!(recorded_back, Some(false), "{updated:?}");
    assert_eq!(asked(&again, CLAIM), 1, "the new version asked its claim");
    assert_eq!(recorded(&ctx).as_deref(), Some("not-ours"));
    assert!(!left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_fresh_install_forgets_a_record_naming_no_install_that_its_part_was_lemonfibers() {
    let http = answering_claims(&["", "ours"], "ours", 200);
    let mut ctx = claimed_over("claim-recorded-unvouched", &http);
    let (mut baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
    baseline.record(
        "komga",
        crate::seed::run::owning::FIELD,
        "ours",
        ctx.stamp(),
    );
    crate::seed::run::save_baseline(&ctx, &baseline);
    let unasked = held_back(&claiming(), |kept| kept);

    let installed = installing(&ctx, &source("claim-recorded-unvouched", &unasked)).await;

    assert!(installed.is_ok(), "{installed:?}");
    assert_eq!(asked(&http, CLAIM), 0, "the install asked no claim");
    assert_eq!(recorded(&ctx), None);
    assert!(stopped_unheld(&mut ctx).await);
}

/// The claiming plugin's manifest at the next version, held back, its part mounting more.
fn mounting_more(manifest: &str) -> String {
    held_back(manifest, |kept| {
        kept.replacen(
            "config_path = \"/app/data\"\n",
            "config_path = \"/app/data\"\nmount       = [{ from = \"cache\", to = \"/cache\" }]\n",
            1,
        )
    })
}

/// Whether the baseline at `ctx` records the part lemonfiber's under the one install of
/// the claiming plugin, by name.
fn under_the_install(ctx: &crate::app::Ctx) -> bool {
    let Ok(register) = crate::app::plugins::read(ctx) else {
        unreachable!("what is installed could not be read")
    };
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    let installs: Vec<Option<crate::instant::Instant>> = register
        .installed()
        .iter()
        .filter(|one| one.services.iter().any(|placed| placed.service == "komga"))
        .map(|one| one.installed_at)
        .collect();
    let named = baseline
        .expected("komga", crate::seed::run::owning::UNDER)
        .is_some();
    named
        && installs.len() == 1
        && installs
            .iter()
            .all(|at| crate::seed::run::owning::ours(&baseline, "komga", *at))
}

#[tokio::test(start_paused = true)]
async fn a_record_naming_no_install_an_update_keeping_the_part_is_written_under_the_new_one() {
    let (mut ctx, _) = updated_unasked("claim-recorded-legacy-kept", true, |manifest| {
        held_back(manifest, |kept| kept)
    })
    .await;

    assert!(under_the_install(&ctx));
    assert!(left_on_its_record(&mut ctx).await);
}

#[tokio::test(start_paused = true)]
async fn a_record_naming_no_install_an_update_mounting_more_is_forgotten_and_its_part_stopped() {
    let (mut ctx, _) = updated_unasked("claim-recorded-legacy-mounted", true, mounting_more).await;

    assert_eq!(recorded(&ctx), None);
    assert!(stopped_unheld(&mut ctx).await);
}

#[cfg(unix)]
mod unwritable {
    use super::super::super::{installing, source};
    use super::super::{answering_claims, claimed_over, claiming};
    use super::{held_back, recorded};
    use crate::error::codes::config::CONFIG_NOT_WRITTEN;
    use crate::test_support::Unwritable;

    #[tokio::test(start_paused = true)]
    async fn a_fresh_install_that_cannot_forget_a_record_naming_no_install_is_refused() {
        let http = answering_claims(&["", "ours"], "ours", 200);
        let ctx = claimed_over("claim-recorded-unforgotten", &http);
        let mut baseline = crate::baseline::Baseline::new();
        baseline.record(
            "komga",
            crate::seed::run::owning::FIELD,
            "ours",
            ctx.stamp(),
        );
        crate::seed::run::save_baseline(&ctx, &baseline);
        let unasked = held_back(&claiming(), |kept| kept);
        let unwritable = Unwritable::beside(&ctx);

        let installed = installing(&ctx, &source("claim-recorded-unforgotten", &unasked)).await;

        drop(unwritable);
        let Err(refusal) = installed else {
            unreachable!("an install that cannot forget the record is refused")
        };
        assert_eq!(refusal.code, CONFIG_NOT_WRITTEN);
        assert!(refusal.summary.contains(crate::config::paths::BASELINE));
        assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
        let register = crate::app::plugins::read(&ctx);
        assert!(register.is_ok_and(|held| held.installed().is_empty()));
    }
}

/// The claiming plugin whose claim takes a code, installed at `name` with no code given, and its
/// part running all the same behind an adapter answering `owner`.
async fn running_uncoded(name: &str, owner: &str) -> (crate::app::Ctx, Arc<Recording>) {
    let http = answering_claims(&["", owner], "ours", 200);
    let mut ctx = claimed_over(name, &http);
    let installed = installing(&ctx, &source(name, &super::coded())).await;
    assert!(installed.is_ok(), "{installed:?}");
    assert_eq!(asked(&http, CLAIM), 0, "nothing ran to be claimed");
    ctx.seams.http = keyed(&answering_claims(&[owner], "ours", 200)) as Arc<dyn Http>;
    ctx.seams.engine = Arc::new(
        Reporting::holding(
            &["komga", "komga-adapter"],
            Lifecycle::Running,
            Health::Healthy,
        )
        .publishing(&[("komga-adapter", "127.0.0.1", 8080)]),
    );
    let runner = Arc::new(Recording::answering(Ok(
        lemonfiber_fixtures::support::spoke(""),
    )));
    ctx.seams.runner = runner.clone();
    (ctx, runner)
}

/// **A part that waits for its code and runs all the same is judged by the next start and the
/// next seed**, though neither addresses it: stopped where nobody holds it, and recorded and left
/// running where lemonfiber does.
#[tokio::test(start_paused = true)]
async fn a_part_that_waits_for_its_code_and_runs_is_stopped_unless_it_is_held() {
    use crate::app::engine::first::{started, uncoded_judged};
    for (name, owner, stops) in [
        ("claim-uncoded-open", "open", true),
        ("claim-uncoded-ours", "ours", false),
    ] {
        let (ctx, runner) = running_uncoded(name, owner).await;
        let said = uncoded_judged(&ctx).await;
        assert_eq!(runner.ran("stop"), stops, "{name}: {said:?}");
        assert_eq!(
            said.iter()
                .any(|one| matches!(one.state, crate::seed::State::Failed { .. })),
            stops,
            "{name}: {said:?}"
        );
        assert_eq!(recorded(&ctx).as_deref() == Some("ours"), !stops, "{name}");

        let (ctx, runner) = running_uncoded(&format!("{name}-start"), owner).await;
        let before = crate::app::engine::Containers::read(&ctx).await;
        let first = started(&ctx, &before, &[]).await;
        assert_eq!(runner.ran("stop"), stops, "{name}: {first:?}");
        assert_eq!(!first.unclaimed.is_empty(), stops, "{name}: {first:?}");
        let (uncoded, register) = (
            crate::settings::run::uncoded(&ctx),
            crate::app::plugins::read_or_empty(&ctx),
        );
        assert_eq!(register.installed().len(), 1, "{name}");
        assert_eq!(!uncoded.is_empty(), stops, "{name}: {uncoded:?}");
    }
}

/// A part a claim still read open for want of its code is stopped, and said with where the code
/// is shown and what enters it.
#[tokio::test]
async fn a_part_an_install_read_open_for_want_of_its_code_is_stopped_and_said() {
    let (ctx, runner) = running_uncoded("claim-uncoded-read", "open").await;
    let register = crate::app::plugins::read_or_empty(&ctx);
    let Some(would) = register.installed().first() else {
        unreachable!("it was installed");
    };
    let open = crate::plugin::Proving {
        proof: "komga-adapter.speaks".to_owned(),
        of: Some("komga-adapter".to_owned()),
        came_to: Some(crate::plugin::Verdict::Open {
            why: "nobody holds it".to_owned(),
        }),
        establishes: String::new(),
        asks: String::new(),
        why: String::new(),
    };

    let said = crate::app::plugins::uncoded::stopped(&ctx, would, &[open]).await;

    assert!(runner.ran("stop"));
    let [one] = said.as_slice() else {
        unreachable!("one part is said: {said:?}");
    };
    assert!(
        one.step.contains("stopped until its code is entered"),
        "{one:?}"
    );
    assert!(
        one.remedy.action.contains("The code the account shows"),
        "{one:?}"
    );
    assert_eq!(
        one.remedy.detail.as_deref(),
        Some("lemonfiber settings secret komga:claim-code")
    );
}

/// **Where the record of who holds what cannot be read, a coded part nobody owns is never
/// opened**: nothing waits then, so a start may run it, but it is closed as every part nothing is
/// recorded of, and that start stops it, whether its adapter says that nobody owns it or says
/// nothing.
#[tokio::test(start_paused = true)]
async fn a_part_that_runs_on_a_record_nobody_can_read_stays_closed_and_is_stopped() {
    for (name, owner) in [
        ("claim-unread-open", "open"),
        ("claim-unread-silent", "500"),
    ] {
        let (ctx, runner) = running_uncoded(name, owner).await;
        assert!(std::fs::write(baseline_of(&ctx), "{").is_ok());
        assert!(crate::settings::run::uncoded(&ctx).is_empty(), "{name}");
        let register = crate::app::plugins::read_or_empty(&ctx);
        let kept_off = |ctx: &crate::app::Ctx| {
            let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
            crate::seed::run::owning::kept_off(
                &crate::test_support::egress::fillers(ctx, register.installed()),
                register.installed(),
                &baseline,
            )
        };
        assert!(kept_off(&ctx).contains("komga"), "{name}");

        let before = crate::app::engine::Containers::default();
        let first = crate::app::engine::first::started(&ctx, &before, &["komga".to_owned()]).await;

        assert!(runner.ran("stop"), "{name}: {first:?}");
        let record = baseline_of(&ctx).display().to_string();
        assert!(
            first.unclaimed.first().is_some_and(
                |one| one.why.contains(&record) && one.why.contains("could not be read")
            ),
            "{name}: {first:?}"
        );
        assert!(
            first
                .opened
                .iter()
                .all(|one| !one.connection.ends_with("open to the household")),
            "{name}: {first:?}"
        );
        assert!(kept_off(&ctx).contains("komga"), "{name}");
    }
}

/// **A part that was held and is to be asked again runs closed and is asked**: opened where it is
/// lemonfiber's, left as it is where it is somebody else's, stopped and waiting for its code from
/// then on where it is nobody's, and stopped and asked again by the next start where nothing
/// answers.
#[tokio::test(start_paused = true)]
async fn a_part_to_be_asked_again_is_judged_by_the_start_that_runs_it() {
    use crate::seed::run::owning::{to_ask, ELSEWHERE, UNKNOWN};
    for (name, owner, stops, waits, again) in [
        ("claim-asked-ours", "ours", false, false, false),
        ("claim-asked-theirs", "theirs", false, false, false),
        ("claim-asked-open", "open", true, true, false),
        ("claim-asked-silent", "500", true, false, true),
    ] {
        let (ctx, runner) = running_uncoded(name, owner).await;
        let mut baseline = crate::baseline::Baseline::new();
        baseline.record("komga", UNKNOWN, "to-ask", ctx.stamp());
        crate::seed::run::save_baseline(&ctx, &baseline);
        assert!(crate::settings::run::uncoded(&ctx).is_empty(), "{name}");

        let before = crate::app::engine::Containers::default();
        let named = ["komga".to_owned(), "komga-adapter".to_owned()];
        let first = crate::app::engine::first::started(&ctx, &before, &named).await;

        assert_eq!(runner.ran("stop"), stops, "{name}: {first:?}");
        assert_eq!(
            !crate::settings::run::uncoded(&ctx).is_empty(),
            waits,
            "{name}"
        );
        assert_eq!(to_ask(&ctx, "komga"), again, "{name}");
        assert_eq!(recorded(&ctx).as_deref() == Some("ours"), owner == "ours");
        let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
        assert_eq!(
            baseline.expected("komga", ELSEWHERE).is_some(),
            owner == "theirs",
            "{name}"
        );
    }
}
