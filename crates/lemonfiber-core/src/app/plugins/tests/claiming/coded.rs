//! A part claimed with a code: it waits until the code is entered, and one that runs all the same
//! is asked who holds it and stopped where nobody does.

use std::sync::Arc;

use super::super::{installing, report, source, updating};
use super::recorded::{held_back, recorded};
use super::{answering_claims, asked, baseline_of, claimed_over, keyed, CLAIM};
use crate::app::plugins::uncoded;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::http::Http;
use crate::seed::State;
use crate::test_support::Typing;
use lemonfiber_fixtures::support::{refused, spoke, Keyed, Recording, Reporting};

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

/// The proof of the adapter that read its part open for want of its code.
fn read_open() -> crate::plugin::Proving {
    crate::plugin::Proving {
        proof: "komga-adapter.speaks".to_owned(),
        of: Some("komga-adapter".to_owned()),
        came_to: Some(crate::plugin::Verdict::Open {
            why: "nobody holds it".to_owned(),
        }),
        establishes: String::new(),
        asks: String::new(),
        why: String::new(),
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
    let said = crate::app::plugins::uncoded::stopped(&ctx, would, &[read_open()]).await;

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
        super::first_started(&ctx);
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

/// A context an install of the part goes into, its record saying that it is to be asked again.
fn to_be_asked(
    name: &str,
    owner: &[&str],
) -> (crate::app::Ctx, Arc<lemonfiber_fixtures::http::Fake>) {
    let http = answering_claims(owner, "ours", 200);
    let ctx = claimed_over(name, &http);
    let mut baseline = crate::baseline::Baseline::new();
    let field = crate::seed::run::owning::UNKNOWN;
    baseline.record("komga", field, "to-ask", ctx.stamp());
    crate::seed::run::save_baseline(&ctx, &baseline);
    (ctx, http)
}

/// An install runs a part that is to be asked again, and one nobody holds waits for its code from
/// then on, claimed by nothing.
#[tokio::test]
async fn an_install_that_finds_a_part_to_be_asked_again_open_leaves_it_waiting() {
    let (ctx, http) = to_be_asked("claim-asked-installed", &["", "open"]);

    let installed = installing(&ctx, &source("claim-asked-installed", &super::coded())).await;

    assert!(installed.is_ok(), "{installed:?}");
    assert_eq!(asked(&http, CLAIM), 0);
    let waits = crate::settings::run::uncoded(&ctx);
    assert!(waits.contains(&"komga".to_owned()), "{waits:?}");
}

/// A part that would not stop is said to be running still, by a seed and by an install alike, and
/// one that is to be asked again says so.
#[tokio::test(start_paused = true)]
async fn a_part_that_will_not_stop_is_said_to_run_still() {
    use crate::app::engine::first::{stopped_open, uncoded_judged};
    let (mut ctx, _) = running_uncoded("claim-uncoded-unstopped", "open").await;
    ctx.seams.runner = Keyed::answering(vec![("stop", Ok(refused("no")))], Ok(spoke("")));

    let said = uncoded_judged(&ctx).await;

    assert!(
        said.iter()
            .any(|one| matches!(&one.state, State::Failed { detail }
            if detail.contains("stopping it again failed"))),
        "{said:?}"
    );
    let register = crate::app::plugins::read_or_empty(&ctx);
    let Some(would) = register.installed().first() else {
        unreachable!("it was installed");
    };
    let left = uncoded::stopped(&ctx, would, &[read_open()]).await;
    assert!(
        left.iter().any(|one| one.step.contains("still running")),
        "{left:?}"
    );

    let mut baseline = crate::baseline::Baseline::new();
    let field = crate::seed::run::owning::UNKNOWN;
    baseline.record("komga", field, "to-ask", ctx.stamp());
    crate::seed::run::save_baseline(&ctx, &baseline);
    let (why, _) = stopped_open(&ctx, "komga", "it does not answer").await;
    assert!(
        why.contains("the next start of a form that holds it asks again"),
        "{why}"
    );

    assert!(std::fs::write(baseline_of(&ctx), "{").is_ok());
    let (why, _) = stopped_open(&ctx, "komga", "it does not answer").await;
    assert!(
        why.contains(&baseline_of(&ctx).display().to_string()) && why.contains("could not be read"),
        "{why}"
    );
}

/// A code that cannot be entered at the keyboard fails the seed that asked for it.
#[tokio::test(start_paused = true)]
async fn a_seed_says_a_code_that_could_not_be_entered() {
    let (ctx, _) = running_uncoded("claim-uncoded-spanning", "open").await;
    let ctx = ctx.with_asking(Typing::answering("43\n21"));

    let seeded = crate::seed::run::seed(&ctx, false).await;

    let said = seeded.map(|report| report.wirings).unwrap_or_default();
    assert!(
        said.iter()
            .any(|one| one.connection == "komga:claim-code entered"
                && matches!(one.state, State::Failed { .. })),
        "{said:?}"
    );
}

/// An update asks at a keyboard for the code its part waits for.
#[tokio::test(start_paused = true)]
async fn an_update_asks_for_the_code_its_part_waits_for() {
    let (mut ctx, _) = running_uncoded("claim-uncoded-updated", "open").await;
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let typing = Typing::answering("");
    let ctx = ctx.with_asking(typing.clone());
    let next = held_back(&super::coded(), |kept| kept);

    let updated = updating(&ctx, &source("claim-uncoded-updated-next", &next)).await;

    assert!(updated.is_ok(), "{updated:?}");
    assert!(
        typing
            .asked()
            .iter()
            .any(|(question, _)| question.contains("komga:claim-code")),
        "{:?}",
        typing.asked()
    );
}

/// The image of a waiting part is fetched by no install where the operator refuses fetching.
#[tokio::test]
async fn an_install_fetches_no_image_where_the_operator_refuses_it() {
    let http = answering_claims(&["open"], "ours", 200);
    let mut ctx = claimed_over("claim-uncoded-unfetched", &http);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();
    ctx.settings.reaching = crate::config::Reaching::without(crate::config::REACH_REGISTRY_KEY);

    let installed = installing(&ctx, &source("claim-uncoded-unfetched", &super::coded())).await;

    let recorded = report(installed).and_then(|installs| installs.install);
    assert_eq!(recorded.map(|one| one.recorded), Some(true));
    assert!(!runner.ran("pull"), "{:?}", runner.seen());
}
