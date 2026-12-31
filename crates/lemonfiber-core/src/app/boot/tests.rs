use std::sync::Arc;
use std::time::Duration;

use super::{confirmed, on_battery_said, reported, waited, ALREADY_DONE, CHECK};
use crate::app::Ctx;
use crate::autostart::Returning;
use crate::condition::Fault;
use crate::config::{Protocols, Settings};
use crate::error::{Problem, Severity};
use crate::instant::Instant;
use crate::model::LifecycleReport;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::machine::{Power, Started, Supply};
use crate::ports::process::Output;
use crate::ports::Narrator;
use crate::test_support::Holds as _;
use crate::test_support::{a_context, nowhere, refused, spoke, Reporting, Scripted};
use lemonfiber_fixtures::heard::Heard;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::scratch::Scratch;

pub(super) use lemonfiber_fixtures::machine::Booted as Machine;
use lemonfiber_fixtures::stack::LIBRARY;

/// An engine that answers listings straight away and holds nothing.
pub(super) fn awake() -> Arc<Reporting> {
    Arc::new(Reporting::holding(&[], Lifecycle::Running, Health::Healthy))
}

/// One that is not there at all for its first few listings.
///
/// A desktop engine that has only just been asked to start itself, which is the
/// case the wait at a login exists for: neither reachable nor absent, but one and
/// then the other.
fn waking_after(refusals: usize) -> Arc<Reporting> {
    let engine = Reporting::holding(&[], Lifecycle::Running, Health::Healthy);
    Arc::new(engine.waking_after(refusals))
}

/// One that never turns up, however long it is waited for.
pub(super) fn never_there() -> Arc<Reporting> {
    Arc::new(Reporting::absent())
}

/// One holding the library form's services, every one of them healthy.
fn holding_the_library() -> Arc<Reporting> {
    Arc::new(Reporting::holding(
        &LIBRARY,
        Lifecycle::Running,
        Health::Healthy,
    ))
}

/// Where a test's scratch records live. Naming it does not touch it.
fn scratch(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    lemonfiber_fixtures::scratch::Scratch::named(name)
}

/// Settings keeping their records in an emptied scratch directory, and that directory.
pub(super) fn settings_at(name: &str) -> (Settings, Scratch) {
    let dir = scratch(name);
    let _ = std::fs::remove_dir_all(&dir);
    let settings = Settings {
        env_file: Some(dir.join(".env")),
        ..Settings::default()
    };
    (settings, dir)
}

/// A context with the machine, the engine and the Compose answer a test scripted.
///
/// Patience is nothing at all, so a start that is going to fail fails now rather
/// than after the minutes a real one is allowed. The transport answers nothing, so
/// the trust checks run after a start that came back resolve to unreachable rather
/// than reaching the real network from a test.
pub(super) fn ctx_answering(
    settings: Settings,
    machine: Machine,
    engine: Arc<Reporting>,
    compose: Output,
) -> Ctx {
    let machine = Arc::new(machine);
    a_context()
        .runner(Arc::new(Scripted(Ok(compose))))
        .engine(engine)
        .settings(settings)
        .build()
        .with_patience(Duration::ZERO)
        .with_http(Fake::silent())
        .with_program(crate::test_support::fencing::alone())
        .with_started(Arc::clone(&machine) as Arc<dyn Started>)
        .with_power(machine as Arc<dyn Supply>)
}

/// The same, over a Compose that refuses.
///
/// Every start built this way therefore fails, which is deliberate: what most of
/// these tests are about is the four questions in front of the start and what is
/// written down behind it, and a start that actually settled would need a stack of
/// containers to settle.
fn ctx_with(settings: Settings, machine: Machine, engine: Arc<Reporting>) -> Ctx {
    ctx_answering(settings, machine, engine, refused("the daemon said no"))
}

/// A context over an emptied scratch directory, with the machine a test scripted.
pub(super) fn ctx_at(name: &str, machine: Machine, engine: Arc<Reporting>) -> Ctx {
    let (settings, dir) = settings_at(name);
    ctx_with(settings, machine, engine).holding(dir)
}

/// A context whose Compose works and whose engine holds the library form, healthy.
///
/// The other side of every context above, and the one arrangement in which a boot
/// start actually brings a stack back — which is what the two questions behind the
/// start are asked about. The settings are the caller's, because the protocols in
/// them are what decide whether there is a tunnel to ask after at all.
pub(super) fn ctx_coming_back(settings: Settings) -> Ctx {
    ctx_answering(
        settings,
        plugged_in(1_000),
        holding_the_library(),
        spoke(""),
    )
}

/// Whether this run got as far as trying to start something.
///
/// A start here is scripted to fail, and a run that tried and failed writes the
/// condition the next interaction reads while one that declined writes nothing at
/// all — which is the difference worth asserting, and a stronger claim than the
/// absence of a reason.
fn tried_it(ctx: &Ctx) -> bool {
    crate::app::conditions::load(ctx).get(CHECK).is_some()
}

/// A machine plugged in, that started at a fixed moment.
pub(super) const fn plugged_in(at: u64) -> Machine {
    Machine {
        at: Some(at),
        power: Some(Power::Mains),
    }
}

/// The run, driven with no waiting at all.
pub(super) async fn run(ctx: &Ctx) -> Result<LifecycleReport, Box<Problem>> {
    waited(ctx, 2, Duration::ZERO, 2, Duration::ZERO).await
}

/// Why a run started nothing, where it started nothing.
fn held(outcome: &Result<LifecycleReport, Box<Problem>>) -> Option<String> {
    outcome.as_ref().ok().and_then(|report| report.held.clone())
}

/// Record what the operator asked for about starting on boot.
pub(super) fn asked(ctx: &Ctx, returning: &Returning) {
    crate::autostart::run::save(ctx, returning);
}

/// A machine asked to bring the library form back after a restart.
///
/// Named rather than left to the empty list, which means every form: bringing back
/// nineteen services would need nineteen of them reported healthy to settle, and
/// what these tests are about is not how many.
pub(super) fn asked_for_the_library(ctx: &Ctx) {
    let mut returning = Returning::default().answering(true);
    returning.started(&["library".to_owned()]);
    asked(ctx, &returning);
}

/// What the next thing the operator types would be told about the last boot.
///
/// Read out of the condition store rather than off the report, because the store
/// is where it actually has to be: a boot happens at four in the morning with
/// nobody there, so a reason that only ever existed in the run's own answer has
/// reached nobody.
fn standing(ctx: &Ctx) -> Option<String> {
    crate::app::conditions::load(ctx)
        .get(CHECK)
        .filter(|condition| condition.is_raised())
        .map(|condition| condition.summary.clone())
}

/// The same context, with somewhere for its words to go.
fn listening(ctx: Ctx) -> (Ctx, Arc<Heard>) {
    let heard = Arc::new(Heard::default());
    let ctx = ctx.with_narrator(Arc::clone(&heard) as Arc<dyn Narrator>);
    (ctx, heard)
}

#[tokio::test]
async fn a_machine_nobody_asked_to_start_on_boot_starts_nothing_and_says_so() {
    let ctx = ctx_at("not-asked", plugged_in(1_000), awake());

    let said = held(&run(&ctx).await);

    assert!(
        said.is_some_and(|said| said.contains("not asked to start")),
        "declining is an answer rather than a failure, and it says which"
    );
    assert!(
        !tried_it(&ctx),
        "and it is not a fault, so there is nothing for the next run to report"
    );
}

#[tokio::test]
async fn a_stack_stopped_on_purpose_is_left_where_the_operator_left_it() {
    // The edge case the requirement is written about, reached through the whole
    // run rather than through the record alone.
    let ctx = ctx_at("on-purpose", plugged_in(1_000), awake());
    let mut returning = Returning::default().answering(true);
    returning.started(&["tv".to_owned()]);
    returning.stopped();
    asked(&ctx, &returning);

    let said = held(&run(&ctx).await);

    assert!(
        said.as_deref()
            .is_some_and(|said| said.contains("on purpose")),
        "{said:?}"
    );
}

#[tokio::test]
async fn a_laptop_on_its_battery_is_left_alone_unless_it_was_opted_in() {
    // A media stack started on a battery empties one in an afternoon, so the
    // default is to decline and say what it takes to change that.
    let ctx = ctx_at(
        "battery",
        Machine {
            at: Some(1_000),
            power: Some(Power::Battery),
        },
        awake(),
    );
    asked(&ctx, &Returning::default().answering(true));

    assert_eq!(held(&run(&ctx).await), Some(on_battery_said()));
}

#[tokio::test]
async fn a_laptop_whose_operator_opted_in_is_started_on_its_battery() {
    // The other half of the requirement, and the reason the default is not a
    // rule: an operator who wants it has a reason for it.
    let (settings, dir) = settings_at("opted-in");
    let ctx = ctx_with(
        Settings {
            autostart_on_battery: true,
            ..settings
        },
        Machine {
            at: Some(1_000),
            power: Some(Power::Battery),
        },
        awake(),
    )
    .holding(dir);
    asked(&ctx, &Returning::default().answering(true));

    assert_eq!(held(&run(&ctx).await), None);
    assert!(
        tried_it(&ctx),
        "it got past the battery and on to the start"
    );
}

#[tokio::test]
async fn a_machine_that_will_not_say_where_its_power_comes_from_is_not_on_battery() {
    // A desktop has no power report and no mains adapter to read. Holding a media
    // server's stack back on every restart because a file was missing would be the
    // expensive way round of the two.
    let ctx = ctx_at(
        "desktop",
        Machine {
            at: Some(1_000),
            power: None,
        },
        awake(),
    );
    asked(&ctx, &Returning::default().answering(true));

    assert_eq!(held(&run(&ctx).await), None);
    assert!(tried_it(&ctx), "it got as far as trying to start");
}

#[tokio::test]
async fn the_same_restart_is_not_acted_on_twice() {
    // A login that fires twice, a service manager that restarts its agent, and an
    // operator running the command by hand must not each re-verify and re-report
    // the same boot.
    let ctx = ctx_at("twice", plugged_in(1_000), awake());
    asked(&ctx, &Returning::default().answering(true));

    let first = run(&ctx).await;
    let second = run(&ctx).await;

    assert_eq!(held(&first), None, "the first run tried to start");
    assert!(tried_it(&ctx));
    assert_eq!(held(&second).as_deref(), Some(ALREADY_DONE));
}

#[tokio::test]
async fn a_restart_since_the_last_one_is_acted_on_again() {
    let ctx = ctx_at("again", plugged_in(1_000), awake());
    asked(&ctx, &Returning::default().answering(true));
    let _ = run(&ctx).await;

    let later = ctx.with_started(Arc::new(plugged_in(2_000)));

    assert_eq!(held(&run(&later).await), None);
    assert!(
        tried_it(&later),
        "a different moment is a different restart"
    );
}

#[tokio::test]
async fn an_engine_that_never_answers_is_waited_for_and_then_reported() {
    // Docker Desktop takes the better part of a minute after a login, so a run
    // that asked once would report every Mac in the world as having failed.
    let ctx = ctx_at("no-engine", plugged_in(1_000), never_there());
    asked(&ctx, &Returning::default().answering(true));

    let said = held(&run(&ctx).await);

    assert!(
        said.is_some_and(|said| said.contains("never answered")),
        "the wait ran out and the reason was written down"
    );
    assert!(
        crate::app::conditions::load(&ctx)
            .get(CHECK)
            .is_some_and(crate::condition::Condition::is_raised),
        "and the next interaction has something to tell them"
    );
}

#[tokio::test]
async fn an_engine_that_arrives_late_is_waited_for_rather_than_given_up_on() {
    // The whole of the retry budget's first half: a wired host can be ready to run
    // things before the engine behind them is.
    let ctx = ctx_at("late-engine", plugged_in(1_000), waking_after(1));
    asked(&ctx, &Returning::default().answering(true));

    assert_eq!(held(&run(&ctx).await), None);
    assert!(tried_it(&ctx), "it got past the engine and on to the start");
}

/// A stack that came back is started once and leaves the operator nothing to read.
///
/// The plain case a login is supposed to end in, and the one nothing here could
/// assert until a start could actually succeed: the stack settles, the checks
/// behind it find nothing wrong, and the next thing the operator types says
/// nothing at all. That last part is the claim worth making — a boot that reported
/// itself on every subsequent command would train them to stop reading the
/// sentences that matter, and the whole point of filing this under a condition is
/// that there is nothing to file when it worked.
///
/// Nothing on this machine is configured to torrent, so there is no tunnel for the
/// trust checks to ask after and they say so rather than failing — which leaves the
/// start itself as the only thing under test here.
#[tokio::test]
async fn a_stack_that_came_back_is_not_started_twice_and_leaves_nothing_to_report() {
    let (settings, dir) = settings_at("came-back");
    let ctx = ctx_coming_back(settings).holding(dir);
    asked_for_the_library(&ctx);
    let (ctx, heard) = listening(ctx);

    let outcome = run(&ctx).await;

    assert!(outcome.is_ok(), "the start was carried out: {outcome:?}");
    assert_eq!(held(&outcome), None, "and nothing in front of it declined");
    assert_eq!(
        standing(&ctx),
        None,
        "a stack that came back whole has nothing to file against it"
    );
    let said = heard.said().join("\n");
    assert!(
        !said.contains("trying again"),
        "and a start that worked is not tried a second time: {said}"
    );
}

/// A stack that cannot be read leaves the question unanswered rather than answered.
///
/// The confirmation behind a boot start asks the trust checks what is wrong with
/// the tunnel, and those need the stack read before any of them can run. Where it
/// cannot be, the honest answer is that nothing was established — so nothing is
/// filed. Filing it as a failed boot would be the comfortable falsehood: the
/// operator would be told at their next interaction that the stack did not come
/// back, on the strength of a check that never ran, and the thing actually wrong
/// with their machine is that lemonfiber cannot find the stack at all.
#[tokio::test]
async fn a_confirmation_that_could_not_run_files_nothing_against_the_boot() {
    let ctx = a_context().over(nowhere()).build();

    confirmed(&ctx, &super::nothing_started("")).await;

    assert_eq!(
        standing(&ctx),
        None,
        "a check that could not run has established nothing to report"
    );
}

/// Settings as [`settings_at`] gives them, with a stack directory beside the records, so
/// lemonfiber keeps files of its own here and a start can offer to install a part this
/// machine has never run.
fn settings_with_a_stack(name: &str) -> (Settings, Scratch) {
    let (settings, dir) = settings_at(name);
    let settings = Settings {
        stack_dir: Some(dir.join("stack")),
        ..settings
    };
    (settings, dir)
}

/// What a boot's report says waits for its install.
fn waiting(outcome: &Result<LifecycleReport, Box<Problem>>) -> Vec<String> {
    outcome
        .iter()
        .flat_map(|report| report.installing.iter().map(|one| one.plugin.clone()))
        .collect()
}

/// A boot with a part waiting for its install, on an engine whose host's addresses are not
/// known, leaves out the service declaring egress that no egress can be written for, says
/// why, and starts the rest.
#[tokio::test]
async fn a_boot_with_a_part_waiting_leaves_out_a_service_held_back_and_starts_the_rest() {
    let ran: Vec<&str> = LIBRARY
        .into_iter()
        .filter(|service| *service != "jellyfin")
        .collect();
    let (settings, dir) = settings_with_a_stack("held-back-waiting");
    let ctx = ctx_answering(
        settings,
        plugged_in(1_000),
        Arc::new(Reporting::holding(
            &ran,
            Lifecycle::Running,
            Health::Healthy,
        )),
        spoke(""),
    )
    .with_program(lemonfiber_fixtures::proving::Proving::commanded(
        vec![(
            crate::app::project::FENCE_PROBED,
            lemonfiber_fixtures::proving::Proving::exited(0, crate::fence::HOLDS),
        )],
        Err(crate::ports::program::Unran::Unreachable {
            reason: "no engine in a test".to_owned(),
        }),
    ))
    .holding(dir);
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    let report = outcome.as_ref().ok();
    assert!(
        report.is_some_and(|one| one.unegressed.iter().any(|why| why.starts_with("seerr "))),
        "{outcome:?}"
    );
    assert!(
        report.is_some_and(|one| !one.command.iter().any(|word| word == "seerr")
            && one.command.iter().any(|word| word == "navidrome")),
        "{outcome:?}"
    );
}

/// A boot where every service the forms hold waits for its install starts nothing, and
/// says for the next interaction which parts wait and that `up` offers them.
#[tokio::test]
async fn a_boot_whose_every_service_waits_for_its_install_starts_nothing() {
    let (settings, dir) = settings_with_a_stack("all-waiting");
    let ctx = ctx_answering(settings, plugged_in(1_000), awake(), spoke("")).holding(dir);
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    assert!(
        outcome
            .as_ref()
            .is_ok_and(|report| report.command.is_empty() && report.offer.is_some()),
        "{outcome:?}"
    );
    let waits = waiting(&outcome);
    assert!(
        LIBRARY
            .iter()
            .all(|service| waits.iter().any(|one| one == service)),
        "{waits:?}"
    );
    let said = held(&outcome);
    assert!(
        said.as_deref()
            .is_some_and(|said| said.ends_with("waits for its install from this build")),
        "{said:?}"
    );
    let filed = standing(&ctx);
    assert!(
        filed
            .as_deref()
            .is_some_and(|said| said.contains("jellyfin")
                && said.ends_with("lemonfiber up offers the install")),
        "{filed:?}"
    );
}

/// A boot where one part waits for its install starts everything else, leaves that part
/// out of the start, and says for the next interaction that it waits and how to answer it.
#[tokio::test]
async fn a_boot_starts_the_rest_and_says_which_part_waits_for_its_install() {
    let ran: Vec<&str> = LIBRARY
        .into_iter()
        .filter(|service| *service != "jellyfin")
        .collect();
    let (settings, dir) = settings_with_a_stack("one-waiting");
    let ctx = ctx_answering(
        settings,
        plugged_in(1_000),
        Arc::new(Reporting::holding(
            &ran,
            Lifecycle::Running,
            Health::Healthy,
        )),
        spoke(""),
    )
    .holding(dir);
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    assert_eq!(waiting(&outcome), ["jellyfin"], "{outcome:?}");
    let command = outcome
        .as_ref()
        .map(|report| report.command.clone())
        .unwrap_or_default();
    assert!(
        command.iter().any(|word| word == "navidrome")
            && !command.iter().any(|word| word == "jellyfin"),
        "{command:?}"
    );
    assert!(outcome.as_ref().is_ok_and(|report| report.offer.is_some()));
    let filed = standing(&ctx);
    assert!(
        filed
            .as_deref()
            .is_some_and(|said| said.starts_with("jellyfin waits for its install")),
        "{filed:?}"
    );
}

/// What a boot says waits names the offer `lemonfiber up` gives, and where no offer
/// stands, that it says why instead.
#[test]
fn what_waits_says_what_an_up_will_answer() {
    let mut report = super::nothing_started("it waits");
    report.installing = vec![crate::app::InstallOffered {
        plugin: "jellyfin".to_owned(),
        offer: None,
        why: Some("its tree could not be written".to_owned()),
        taking: Vec::new(),
        approvals: Vec::new(),
    }];
    assert!(super::waits(&report).ends_with("lemonfiber up says why it could not be read"));
    report.offer = Some("the-offer".to_owned());
    assert!(super::waits(&report).ends_with("lemonfiber up offers the install"));
}

/// A stack that came back without its tunnel is a failed boot, not a successful one.
///
/// The half of a restart that does not look after itself. Containers come back
/// under their own restart policies; a tunnel comes back on a new address and,
/// commonly, a different forwarded port — so a machine can restart into a stack
/// that is entirely up and torrenting in the open. That is worse than one that
/// never came back at all, because nothing about it looks wrong from the outside
/// and nobody goes looking.
///
/// Filed under the same one check as every other way this can fail, which is what
/// keeps a fortnight of failed restarts one thing to tell the operator about rather
/// than fourteen.
#[tokio::test]
async fn a_stack_that_came_back_without_its_tunnel_is_filed_as_a_failed_boot() {
    let (settings, dir) = settings_at("no-tunnel");
    let ctx = ctx_coming_back(Settings {
        protocols: Protocols::both(),
        ..settings
    })
    .holding(dir);
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    assert_eq!(held(&outcome), None, "the stack itself came back");
    let filed = standing(&ctx);
    assert!(
        filed
            .as_deref()
            .is_some_and(|said| said.contains("its tunnel did not")),
        "{filed:?}"
    );
}

/// A start that could not be carried out reaches the surface as the refusal it is,
/// and is filed as well.
///
/// Compose ran, said it was done, and the services never turned up. That is the one
/// shape of failure with no report to hand back — there is nothing to say about a
/// start except why it could not be made — and it is therefore the one shape where
/// the reason could most easily be lost between the run and the operator.
///
/// Both halves have to hold at once, and they are different halves. The refusal is
/// for whoever is standing there; the condition is for whoever was asleep at four
/// in the morning, which at a login is everybody. A run that returned the problem
/// and filed nothing would be a failure nobody ever hears about.
#[tokio::test]
async fn a_start_that_could_not_be_carried_out_is_a_refusal_rather_than_a_report() {
    let (settings, dir) = settings_at("never-settled");
    let ctx = ctx_answering(settings, plugged_in(1_000), awake(), spoke("")).holding(dir);
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    assert_eq!(
        outcome.as_ref().err().map(|problem| problem.code),
        Some(crate::app::NEVER_SETTLED),
        "the services never settled, and that is what the operator is told"
    );
    assert_eq!(
        held(&outcome),
        None,
        "a refusal carries no report, so there is no reason in one to read"
    );
    let filed = standing(&ctx);
    assert!(
        filed
            .as_deref()
            .is_some_and(|said| said.contains("the engine holds no container for it")),
        "{filed:?}"
    );
}

/// A rehearsal writes down neither the restart it acted on nor what it came to.
///
/// The one way a rehearsal of this could change the thing it was rehearsing. A run
/// that recorded the restart as dealt with would make the real start behind it
/// decline, leaving a machine that comes back only on the logins nobody rehearsed —
/// which is the exact failure this whole run exists to remove, introduced by the
/// command that promised to touch nothing.
///
/// And a rehearsal that filed a condition would have the operator told, at their
/// next command, about a boot failure that never happened. Both are asserted here
/// because they are written by two different steps, and either one alone would
/// leave the other unread.
#[tokio::test]
async fn a_rehearsed_boot_records_neither_the_restart_nor_what_it_came_to() {
    let ctx = ctx_at("rehearsed-boot", plugged_in(1_000), awake()).rehearsing();
    asked(&ctx, &Returning::default().answering(true));

    let first = run(&ctx).await;
    let second = run(&ctx).await;

    assert_eq!(held(&first), None, "it got past the four questions");
    assert_eq!(
        standing(&ctx),
        None,
        "and filed nothing, because being told is itself a change"
    );
    assert_eq!(
        held(&second),
        None,
        "nor wrote the restart down, so the run that follows still acts on it"
    );
}

/// A context carrying one standing boot failure, raised at a fixed moment.
fn failing(name: &str) -> Ctx {
    let ctx = ctx_at(name, plugged_in(1_000), awake());
    let mut conditions = crate::app::conditions::load(&ctx);
    conditions.observe(
        CHECK,
        Some(&Fault::new(
            "boot.failed",
            Severity::Warning,
            "the stack would not start",
            "nothing has been running since",
            "Run lemonfiber up",
        )),
        Instant::from_seconds(1000),
    );
    crate::app::conditions::save(&ctx, &conditions);
    ctx
}

#[tokio::test]
async fn what_the_last_restart_left_is_said_once_and_not_again() {
    // The whole of the requirement's second half: a boot that failed at four in
    // the morning has nobody to tell, and an operator told about it at every
    // command for a fortnight stops reading anything this product says.
    let (ctx, heard) = listening(failing("owed"));

    reported(&ctx).await;
    reported(&ctx).await;

    let said = heard.said();
    assert_eq!(said.len(), 1, "told once: {said:?}");
    assert!(
        said.first()
            .is_some_and(|line| line.contains("would not start")),
        "with the reason: {said:?}"
    );
}

#[tokio::test]
async fn a_machine_that_came_back_has_nothing_to_report() {
    let (ctx, heard) = listening(ctx_at("quiet", plugged_in(1_000), awake()));

    reported(&ctx).await;

    assert!(heard.said().is_empty());
}

#[tokio::test]
async fn a_rehearsal_is_told_nothing_because_being_told_is_a_change() {
    let (ctx, heard) = listening(failing("rehearsed").rehearsing());

    reported(&ctx).await;

    assert!(heard.said().is_empty(), "marking one delivered is a write");
}

/// A machine switched from one form to another comes back in the one it was switched to.
#[tokio::test]
async fn the_forms_a_switch_named_are_the_ones_a_restart_brings_back() {
    let (settings, dir) = settings_at("switched");
    let settings = Settings {
        protocols: Protocols::both(),
        stack_dir: Some(dir.join("stack")),
        ..settings
    };
    let named = |form: &str| vec![form.to_owned()];
    let probing = ctx_coming_back(settings.clone());
    let planned: std::collections::BTreeSet<String> = ["library", "auto"]
        .into_iter()
        .filter_map(|form| crate::app::engine::resolved(&probing, &named(form)).ok())
        .flat_map(|(_, plan)| plan.services)
        .collect();
    let services: Vec<&str> = planned.iter().map(String::as_str).collect();
    let engine = Reporting::holding(&services, Lifecycle::Running, Health::Healthy);
    let ctx = ctx_answering(settings, plugged_in(1_000), Arc::new(engine), spoke("")).holding(dir);
    crate::test_support::every_part_has_run(&ctx);
    asked(&ctx, &Returning::default().answering(true));

    let started = |command: crate::app::Command, form: &'static str| {
        let ctx = &ctx;
        async move {
            let came = Box::pin(crate::app::dispatch(command, ctx)).await;
            assert!(came.is_ok(), "{came:?}");
            assert_eq!(
                crate::autostart::run::load(ctx).last_started(),
                Some([form.to_owned()].as_slice())
            );
        }
    };
    let up = crate::app::Command::Up {
        forms: named("library"),
        offer: None,
    };
    started(up, "library").await;
    let switch = crate::app::Command::Switch {
        forms: named("auto"),
        offer: None,
    };
    started(switch, "auto").await;

    let outcome = run(&ctx).await;
    assert_eq!(
        outcome.as_ref().ok().map(|report| &report.plan.forms),
        Some(&named("auto")),
        "{outcome:?}"
    );
}

/// Nobody reads the answer of a start at boot, so status and the doctor name what it refused
/// afterwards, though the service runs.
#[tokio::test]
async fn what_a_boot_leaves_as_it_was_is_named_afterwards() {
    let (settings, dir) = settings_with_a_stack("boot-refused");
    let mut ctx = ctx_answering(
        settings,
        plugged_in(1_000),
        holding_the_library(),
        spoke(""),
    )
    .holding(dir);
    ctx.seams.engine_volumes = lemonfiber_fixtures::volumed::Volumed::silent();
    asked_for_the_library(&ctx);

    let outcome = run(&ctx).await;

    let refused = |left: &[crate::model::LeftOut]| {
        left.iter()
            .any(|one| one.service == "navidrome" && one.runs_on)
    };
    assert!(
        outcome
            .as_ref()
            .is_ok_and(|report| refused(&report.carried_over.left_out)),
        "{outcome:?}"
    );
    let status = crate::app::engine::status(&ctx, &[]).await;
    assert!(
        status
            .as_ref()
            .is_ok_and(|report| refused(&report.left_out)),
        "{status:?}"
    );
    let manifest = ctx.stack.checked_manifest(ctx.today());
    assert!(manifest.is_ok(), "the stack is read");
    for manifest in manifest {
        let holding = Arc::new(crate::settings::run::HeldBack::of(&ctx, &manifest));
        let check = crate::doctor::left_out::LeftOutCheck::new(ctx.clone(), holding);
        let found = format!("{:?}", crate::doctor::Check::run(&check).await);
        assert!(
            found.contains("navidrome stays as it was, and what changed for it is not in"),
            "{found}"
        );
    }
}
