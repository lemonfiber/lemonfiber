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
use lemonfiber_fixtures::passwords::{a_password, another_password};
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

/// **A part that was held and is to be asked again runs closed and is asked**, every proof of it
/// having held: opened where it is lemonfiber's, left running where it is somebody else's,
/// stopped and waiting for its code from then on where it is nobody's, and stopped and asked
/// again by the next start where nothing answers.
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
        let (mut baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
        baseline.forget("komga", crate::seed::run::owning::FIELD);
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

/// Whether a proof, by its id, is owed still.
type Owed<'a> = &'a dyn Fn(&str) -> bool;

/// The proofs what is installed at `ctx` still owes, made those `kept` keeps.
fn owing_only(ctx: &crate::app::Ctx, kept: Owed<'_>) {
    let mut register = crate::plugin::Register::empty();
    for one in crate::app::plugins::read_or_empty(ctx).installed() {
        let mut one = one.clone();
        one.owed.retain(|proof| kept(proof));
        assert!(!one.owed.is_empty(), "a proof is owed still");
        assert!(register.record(one).is_ok());
    }
    assert!(crate::app::record::keep(Some(&super::record_of(ctx)), &register).is_ok());
}

/// **A part that owes a proof and turns out to be somebody else's is stopped again**: where that
/// proof holds without a key too, whichever of the part and its adapter the start names, and though
/// who holds it was to be asked again. It waits for its code from then on.
#[tokio::test(start_paused = true)]
async fn a_part_owing_a_proof_that_is_somebody_elses_is_stopped_though_that_proof_holds() {
    use crate::seed::run::owning::{ELSEWHERE, UNKNOWN};
    let speaking = |proof: &str| proof == "komga-adapter-speaks";
    let keyless = |proof: &str| !speaking(proof);
    let (speaking, keyless): (Owed<'_>, Owed<'_>) = (&speaking, &keyless);
    let both = ["komga", "komga-adapter"].as_slice();
    for (name, kept, named, again) in [
        ("claim-owing-speaks", speaking, both, false),
        ("claim-owing-again", speaking, both, true),
        ("claim-owing-keyless", keyless, both, false),
        ("claim-owing-alone", keyless, ["komga"].as_slice(), false),
        (
            "claim-owing-adapter",
            speaking,
            ["komga-adapter"].as_slice(),
            false,
        ),
    ] {
        let (ctx, runner) = running_uncoded(name, "theirs").await;
        owing_only(&ctx, kept);
        if again {
            let mut baseline = crate::baseline::Baseline::new();
            baseline.record("komga", UNKNOWN, "to-ask", ctx.stamp());
            crate::seed::run::save_baseline(&ctx, &baseline);
        }
        let named: Vec<String> = named.iter().map(|one| (*one).to_owned()).collect();

        let before = crate::app::engine::Containers::default();
        let first = crate::app::engine::first::started(&ctx, &before, &named).await;

        assert!(runner.ran("stop"), "{name}: {first:?}");
        assert!(
            first.stopped.contains(&"komga".to_owned()),
            "{name}: {first:?}"
        );
        let holds = |one: &crate::plugin::Proving| {
            matches!(one.came_to, Some(crate::plugin::Verdict::Passed))
        };
        assert_eq!(
            first.proved.iter().any(holds),
            name == "claim-owing-keyless" || name == "claim-owing-alone",
            "{name}: {first:?}"
        );
        let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
        assert!(baseline.expected("komga", ELSEWHERE).is_some(), "{name}");
        assert!(!crate::settings::run::uncoded(&ctx).is_empty(), "{name}");
    }
}

/// **A part that ran already is stopped with its adapter** where the start reached that adapter
/// alone and the part is somebody else's.
#[tokio::test(start_paused = true)]
async fn a_part_that_ran_already_is_stopped_with_the_adapter_that_says_it_is_somebody_elses() {
    let (ctx, runner) = running_uncoded("claim-owing-ran", "theirs").await;
    let mut baseline = crate::baseline::Baseline::new();
    let field = crate::seed::run::owning::ELSEWHERE;
    let open = crate::seed::run::owning::OPEN;
    baseline.record("komga", field, "somebody-else", ctx.stamp());
    baseline.record("komga", open, "to-the-household", ctx.stamp());
    crate::seed::run::save_baseline(&ctx, &baseline);

    let owing = crate::app::plugins::owing::asked(&ctx, &["komga-adapter".to_owned()]).await;

    assert!(runner.ran("stop"), "{owing:?}");
    let (kept, _) = crate::seed::run::load_baseline(&ctx).starting();
    assert_eq!(kept.expected("komga", open), None, "it starts closed again");
    assert_eq!(owing.stopped, ["komga-adapter", "komga"], "{owing:?}");
    assert!(!crate::settings::run::uncoded(&ctx).is_empty());
}

/// What entering a new code at `ctx` comes to, the adapter answering `owner` in turn to who holds
/// the part, and whether anything was stopped.
async fn entering(
    ctx: &mut crate::app::Ctx,
    owner: &[&str],
) -> (Option<crate::model::SecretEntered>, bool) {
    ctx.seams.http = keyed(&answering_claims(owner, "ours", 200)) as Arc<dyn Http>;
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();
    let entering = crate::app::Settling::Secret {
        secret: "komga:claim-code".to_owned(),
        value: crate::app::Entered::new(a_password()),
    };
    let entered = match crate::settings::run::settings(ctx, &entering).await {
        Ok(crate::app::Outcome::Settings(report)) => report.entered,
        _ => None,
    };
    (entered, runner.ran("stop"))
}

/// **A code gets the operator out of a part that was stopped for being somebody else's**: one
/// entered with nothing emptied stops it again, saying what to empty and what enters the next, and
/// is not kept; with its configuration emptied nobody holds the part, and the next code starts it,
/// claims it, and leaves it running with no proof owed and no mark.
#[tokio::test(start_paused = true)]
async fn a_new_code_claims_a_part_that_was_stopped_for_being_somebody_elses() {
    let before = crate::app::engine::Containers::default();
    let named = ["komga".to_owned(), "komga-adapter".to_owned()];
    let (mut ctx, _) = running_uncoded("claim-emptied", "theirs").await;
    let first = crate::app::engine::first::started(&ctx, &before, &named).await;
    assert!(!first.stopped.is_empty(), "{first:?}");

    let (entered, stopped) = entering(&mut ctx, &["theirs"]).await;

    assert!(stopped);
    let faults: Vec<&String> = entered
        .iter()
        .flat_map(|entered| &entered.proved)
        .filter_map(|one| match &one.came_to {
            Some(crate::plugin::Verdict::Failed { faults }) => Some(faults),
            _ => None,
        })
        .flatten()
        .collect();
    let emptied = crate::plugin::configuration(&super::stack_of(&ctx), "komga");
    assert!(faults.iter().any(
        |fault| fault.contains(&format!("empty {}", emptied.display()))
            && fault.contains("lemonfiber settings secret komga:claim-code")
    ),);
    assert!(!crate::settings::run::uncoded(&ctx).is_empty());

    let (entered, stopped) = entering(&mut ctx, &["open", "ours"]).await;

    assert!(entered.is_some() && !stopped);
    assert_eq!(recorded(&ctx).as_deref(), Some("ours"));
    let register = crate::app::plugins::read_or_empty(&ctx);
    assert!(
        register
            .installed()
            .iter()
            .all(|one| one.owed.is_empty() && one.marked.is_empty()),
        "{:?}",
        register.installed()
    );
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
/// then on, claimed by nothing; that code is asked for once, when the install is done.
#[tokio::test]
async fn an_install_that_finds_a_part_to_be_asked_again_open_leaves_it_waiting() {
    let (ctx, http) = to_be_asked("claim-asked-installed", &["", "open"]);
    let typing = Typing::answering("");
    let ctx = ctx.with_asking(typing.clone());

    let installed = installing(&ctx, &source("claim-asked-installed", &super::coded())).await;

    assert!(installed.is_ok(), "{installed:?}");
    assert_eq!(asked(&http, CLAIM), 0);
    let waits = crate::settings::run::uncoded(&ctx);
    assert!(waits.contains(&"komga".to_owned()), "{waits:?}");
    assert_eq!(typing.asked().len(), 1);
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

/// Every file beneath the settings and the stack of `ctx` that holds `text`.
fn holding(ctx: &crate::app::Ctx, text: &str) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let beside = baseline_of(ctx).parent().map(std::path::Path::to_path_buf);
    let mut owed = vec![beside.unwrap_or_default(), super::stack_of(ctx)];
    while let Some(at) = owed.pop() {
        for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                owed.push(path);
            } else if std::fs::read_to_string(&path).is_ok_and(|held| held.contains(text)) {
                found.push(path);
            }
        }
    }
    found
}

/// What entering `code` at `ctx` comes to.
async fn code(
    ctx: &crate::app::Ctx,
    code: String,
) -> Result<crate::app::Outcome, Box<crate::error::Problem>> {
    let entering = crate::app::Settling::Secret {
        secret: "komga:claim-code".to_owned(),
        value: crate::app::Entered::new(code),
    };
    crate::settings::run::settings(ctx, &entering).await
}

/// The clock `seconds` into the day the shipped stack is read on.
fn clock(seconds: u64) -> Arc<dyn crate::ports::time::Clock> {
    lemonfiber_fixtures::ports::Stopped::into_today(seconds)
}

/// A code no fixture mints anything like.
fn a_code() -> String {
    a_password().chars().rev().collect()
}

/// Another.
fn the_next_code() -> String {
    another_password().chars().rev().collect()
}

/// A part whose claim with [`a_code`] as its code was refused, so that it is held still.
async fn refused_claim(name: &str) -> crate::app::Ctx {
    let (mut ctx, _) = running_uncoded(name, "open").await;
    ctx.seams.clock = clock(60);
    let declining = super::declining_claims();
    ctx.seams.http = keyed(&declining) as Arc<dyn Http>;
    let _ = code(&ctx, a_code()).await;
    assert!(asked(&declining, CLAIM) > 0, "{name}: the claim was asked");
    assert!(
        !holding(&ctx, &a_code()).is_empty(),
        "{name}: it is held yet"
    );
    ctx
}

/// **A code whose claim was refused never stands in the way of the next one**: the one entered
/// next replaces it, while it still holds and once its seconds have passed, and claims the part;
/// no file holds either then.
#[tokio::test(start_paused = true)]
async fn a_code_entered_after_a_refused_one_replaces_it_and_claims_the_part() {
    for (name, later) in [("claim-refused-within", 90), ("claim-refused-after", 600)] {
        let mut ctx = refused_claim(name).await;
        ctx.seams.clock = clock(later);
        ctx.seams.http = keyed(&answering_claims(&["open", "ours"], "ours", 200)) as Arc<dyn Http>;

        let entered = code(&ctx, the_next_code()).await;

        assert!(entered.is_ok(), "{name}");
        assert_eq!(recorded(&ctx).as_deref(), Some("ours"), "{name}");
        for gone in [a_code(), the_next_code()] {
            assert!(holding(&ctx, &gone).is_empty(), "{name}");
        }
    }
}

/// **A code whose seconds have passed is dropped by the next seed and by the next start**, from
/// every file, though its part waits and neither asks it anything; one that still holds is kept.
#[tokio::test(start_paused = true)]
async fn a_lapsed_code_is_dropped_by_every_seed_and_every_start() {
    use crate::stack::compose::Action;
    for (name, later, kept) in [
        ("claim-lapsed-seed", 600, false),
        ("claim-lapsed-start", 600, false),
        ("claim-lapsing", 90, true),
    ] {
        let mut ctx = refused_claim(name).await;
        ctx.seams.clock = clock(later);

        match name {
            "claim-lapsed-seed" => {
                let _ = crate::seed::run::seed(&ctx, false).await;
            }
            "claim-lapsed-start" => {
                let _ = crate::app::engine::lifecycle(&ctx, &[], &Action::Up).await;
            }
            _ => assert!(crate::app::plugins::beginning::begun(&ctx).await.is_ok()),
        }

        assert_eq!(!holding(&ctx, &a_code()).is_empty(), kept, "{name}");
    }
}

/// A lapsed code that cannot be dropped is said, and a rehearsal drops none.
#[tokio::test(start_paused = true)]
async fn a_lapsed_code_that_cannot_be_dropped_is_said() {
    let mut ctx = refused_claim("claim-lapsed-kept").await;
    ctx.seams.clock = clock(600);
    let rehearsing = ctx.clone().rehearsing();
    assert!(crate::seed::run::owning::lapsed(&rehearsing).is_empty());
    assert!(!holding(&ctx, &a_code()).is_empty());
    let upstream = crate::plugin::configuration(&super::stack_of(&ctx), "komga-adapter")
        .join(lemonfiber_contract::adapter::UPSTREAM_FILE);
    let _ = std::fs::remove_file(&upstream);
    assert!(std::fs::create_dir_all(upstream.join("in-its-place")).is_ok());

    let said = crate::seed::run::owning::lapsed(&ctx);

    assert!(
        matches!(said.as_slice(), [one] if matches!(one.state, State::Failed { .. })
            && one.connection.ends_with("code dropped once it lapsed")),
        "{said:?}"
    );
}

/// At a keyboard the install asks for the code once the image is here, and a part whose code was
/// given waits no longer.
#[tokio::test]
async fn an_install_of_a_part_claimed_with_a_code_asks_for_it_at_a_keyboard() {
    for (name, typed, waits) in [
        ("coded-given", a_password(), false),
        ("coded-blank", String::new(), true),
    ] {
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let typing = Typing::answering_each(vec![typed]);
        let ctx = super::super::proving(
            name,
            runner.clone(),
            lemonfiber_fixtures::http::Fake::silent(),
        )
        .with_asking(typing.clone());

        let installed = installing(&ctx, &source(name, &super::coded())).await;

        let install = report(installed).and_then(|installs| installs.install);
        assert_eq!(install.as_ref().map(|one| one.recorded), Some(true));
        assert_eq!(
            install.map(|one| one.waiting.iter().any(|one| one.service == "komga")),
            Some(waits),
            "{name}"
        );
        assert!(runner.ran("pull"), "{name}: {:?}", runner.seen());
        let asked = typing.asked();
        assert!(
            matches!(asked.as_slice(), [(question, true)]
                if question.contains("The code the account shows (komga:claim-code)")),
            "{name}: {asked:?}"
        );
    }
}

/// **No act holds the stack while it asks for a code**: a start of the part that waits for it, a
/// start or a restart of everything, a switch, a seed and an update of its plugin each ask before
/// they hold it or after, and what is started while it is held asks nothing.
#[tokio::test(start_paused = true)]
async fn no_act_holds_the_stack_while_it_asks_for_a_code() {
    use crate::app::engine::{lifecycle, released, switch, Containers};
    use crate::stack::compose::Action;
    for (act, asks) in [
        ("a-start", true),
        ("an-up", true),
        ("a-restart", false),
        ("a-switch", true),
        ("a-seed", true),
        ("an-update", true),
        ("held", false),
    ] {
        let (mut ctx, _) = running_uncoded(&format!("claim-uncoded-asked-{act}"), "open").await;
        ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
        crate::test_support::every_part_has_run(&ctx);
        let beside = ctx.settings.env_file.clone().unwrap_or_default();
        let lock = beside.with_file_name(crate::app::engine::LOCKFILE);
        let typing = Typing::looking_for(&lock, "");
        let ctx = ctx.with_asking(typing.clone());

        match act {
            "a-start" => {
                let named = Action::Start(vec!["komga".to_owned()]);
                let _ = lifecycle(&ctx, &[], &named).await;
            }
            "an-up" => {
                let _ = lifecycle(&ctx, &[], &Action::Up).await;
            }
            "a-restart" => {
                let _ = lifecycle(&ctx, &[], &Action::Restart(Vec::new())).await;
            }
            "a-switch" => {
                let _ = switch(&ctx, &["library".to_owned()], None).await;
            }
            "a-seed" => {
                let _ = crate::seed::run::seed(&ctx, false).await;
            }
            "an-update" => {
                let next = held_back(&super::coded(), |kept| kept);
                let _ = updating(&ctx, &source("claim-uncoded-asked-next", &next)).await;
            }
            _ => {
                let claim = crate::app::engine::claimed(&ctx, "update").await;
                assert!(lock.exists(), "{act}");
                let before = Containers::read(&ctx).await;
                let _ = crate::app::engine::first::started(&ctx, &before, &[]).await;
                assert!(typing.asked().is_empty(), "{act}: {:?}", typing.asked());
                if let Ok(claim) = claim {
                    released(claim).await;
                }
            }
        }

        let seen = typing.seen();
        assert!(!seen.contains(&true), "{act}: {:?}", typing.asked());
        assert!(!asks || !seen.is_empty(), "{act}");
        assert!(!lock.exists(), "{act}");
    }
}
