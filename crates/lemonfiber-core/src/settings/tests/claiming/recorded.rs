//! A part a start judges by who holds it: one lemonfiber's record says it holds is stopped
//! only where its adapter says for certain that anybody may take it, and left running,
//! said unchecked, where who holds it cannot be checked; one with no such record is stopped
//! where its adapter does not say lemonfiber or somebody else holds it.

use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};

use super::{asked_at, claiming, stopped_the_part, Machine, CLAIM, OWNER, READY};
use crate::app::engine::first::started;
use crate::app::engine::Containers;
use crate::seed::run::owning::FIELD;

/// The adapter saying its upstream answers, and answering `claim`, and then `owner`, with
/// each answer in turn.
fn said(claimed: Vec<Answer>, owner: Vec<Answer>) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        (READY, vec![Answer::reply(200, "true")]),
        (CLAIM, claimed),
        (OWNER, owner),
    ])
}

/// Who holds the part, as the adapter says it.
fn holding(one: &str) -> Answer {
    Answer::reply(200, format!("\"{one}\""))
}

/// The machine over `http`, lemonfiber's record saying it holds the part where `recorded`.
fn machine(name: &str, http: Arc<Fake>, recorded: bool) -> Machine {
    let machine = claiming(name, http);
    if recorded {
        let mut baseline = crate::baseline::Baseline::new();
        baseline.record("answering", FIELD, "ours", machine.ctx.stamp());
        crate::seed::run::save_baseline(&machine.ctx, &baseline);
    }
    machine
}

/// What lemonfiber's record says of who holds the part.
fn recorded_as(machine: &Machine) -> Option<String> {
    let (baseline, _) = crate::seed::run::load_baseline(&machine.ctx).starting();
    baseline.expected("answering", FIELD).map(str::to_owned)
}

/// What a start that brought the part up, nothing having run before it, came to.
async fn brought_up(machine: &Machine) -> crate::model::FirstStart {
    started(
        &machine.ctx,
        &Containers::default(),
        &["answering".to_owned()],
    )
    .await
}

#[tokio::test(start_paused = true)]
async fn a_part_lemonfiber_holds_by_its_record_whose_adapter_errs_throughout_is_left_running() {
    for (name, answer) in [
        ("recorded-silent", Answer::Silent),
        ("recorded-erring", Answer::reply(500, "")),
    ] {
        let http = said(vec![holding("ours")], vec![answer]);
        let machine = machine(name, http.clone(), true);

        let first = brought_up(&machine).await;

        assert!(first.unclaimed.is_empty(), "{name}: {first:?}");
        assert!(
            first
                .unchecked
                .iter()
                .map(|one| (one.service.as_str(), one.adapter.as_str()))
                .eq([("answering", "answering-adapter")]),
            "{name}: {first:?}"
        );
        assert!(crate::app::engine::first::refused(&first).is_ok(), "{name}");
        assert_eq!(asked_at(&http, CLAIM), 0, "{name}");
        let seen = machine.runner.seen();
        assert!(!stopped_the_part(&seen), "{name}: {seen:?}");
        assert_eq!(recorded_as(&machine).as_deref(), Some("ours"), "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_part_lemonfiber_holds_by_its_record_found_open_is_claimed_or_stopped() {
    for (name, claimed, stops) in [
        ("recorded-reclaimed", "ours", false),
        ("recorded-open", "open", true),
    ] {
        let http = said(
            vec![holding(claimed)],
            vec![holding("open"), holding(claimed)],
        );
        let machine = machine(name, http.clone(), true);

        let first = brought_up(&machine).await;

        assert_eq!(asked_at(&http, CLAIM), 1, "{name}");
        assert_eq!(!first.unclaimed.is_empty(), stops, "{name}: {first:?}");
        assert!(first.unchecked.is_empty(), "{name}: {first:?}");
        let seen = machine.runner.seen();
        assert_eq!(stopped_the_part(&seen), stops, "{name}: {seen:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_part_with_no_record_whose_adapter_errs_is_stopped_again_unclaimed() {
    let http = said(vec![holding("ours")], vec![Answer::Silent]);
    let machine = machine("unrecorded-silent", http.clone(), false);

    let first = brought_up(&machine).await;

    assert!(
        first.unclaimed.iter().any(|one| one.service == "answering"),
        "{first:?}"
    );
    assert!(first.unchecked.is_empty(), "{first:?}");
    assert_eq!(asked_at(&http, CLAIM), 0);
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_adapter_first_does_not_answer_and_then_says_lemonfibers_is_left_as_it_is() {
    let http = said(vec![holding("ours")], vec![Answer::Silent, holding("ours")]);
    let machine = machine("recorded-late", http.clone(), true);

    let first = brought_up(&machine).await;

    assert_eq!(first, crate::model::FirstStart::default());
    assert_eq!(asked_at(&http, CLAIM), 0);
    let seen = machine.runner.seen();
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_running_part_lemonfiber_holds_that_a_start_addresses_is_asked_once_and_left() {
    let http = said(vec![holding("ours")], vec![holding("ours")]);
    let machine = machine("recorded-running", http.clone(), true);
    let before = Containers::read(&machine.ctx).await;
    assert!(before.ran("answering"));

    let first = started(&machine.ctx, &before, &["answering".to_owned()]).await;

    assert_eq!(first, crate::model::FirstStart::default());
    assert_eq!(asked_at(&http, OWNER), 1);
    assert_eq!(asked_at(&http, CLAIM), 0);
    let seen = machine.runner.seen();
    assert!(!stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_the_command_running_the_start_installed_is_not_judged_by_it_and_is_by_the_next() {
    let http = said(vec![holding("open")], vec![holding("open")]);
    let machine = machine("installed-by-the-start", http.clone(), false);
    let before = Containers::read(&machine.ctx).await;
    let installed = before
        .clone()
        .installing(&["answering".to_owned(), "answering-adapter".to_owned()]);

    let first = started(&machine.ctx, &installed, &["answering".to_owned()]).await;

    assert_eq!(first, crate::model::FirstStart::default());
    assert_eq!(asked_at(&http, OWNER), 0);
    assert!(!stopped_the_part(&machine.runner.seen()));

    let next = started(&machine.ctx, &before, &["answering".to_owned()]).await;

    assert!(
        next.unclaimed.iter().any(|one| one.service == "answering"),
        "{next:?}"
    );
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_stop_fails_is_named_still_running_with_what_started_with_it() {
    let http = said(vec![holding("ours")], vec![Answer::Silent]);
    let mut machine = machine("unrecorded-unstoppable", http, false);
    let failing = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
        lemonfiber_ports::process::Output {
            status: Some(1),
            stdout: String::new(),
            stderr: "it would not".to_owned(),
        },
    )));
    machine.ctx.seams.runner = failing.clone();

    let first = brought_up(&machine).await;

    let mut left: Vec<&str> = first
        .unstopped
        .iter()
        .map(|one| one.service.as_str())
        .collect();
    left.sort_unstable();
    assert_eq!(left, ["answering", "answering-adapter"], "{first:?}");
    assert!(failing.ran("stop"), "{:?}", failing.seen());
    assert_eq!(
        crate::app::engine::first::refused(&first)
            .err()
            .map(|problem| problem.code),
        Some(crate::error::codes::life::UNCLAIMED_RUNNING)
    );
}

#[tokio::test(start_paused = true)]
async fn a_part_found_not_lemonfibers_loses_its_record_and_is_then_stopped_when_unanswered() {
    let http = said(vec![holding("open")], vec![holding("open"), Answer::Silent]);
    let machine = machine("revoked", http.clone(), true);

    let first = brought_up(&machine).await;

    assert!(
        first.unclaimed.iter().any(|one| one.service == "answering"),
        "{first:?}"
    );
    assert_ne!(recorded_as(&machine).as_deref(), Some("ours"));
    let stops = |seen: &[Vec<String>]| {
        seen.iter()
            .filter(|argv| argv.iter().any(|word| word == "stop"))
            .count()
    };
    let stopped_first = stops(&machine.runner.seen());
    assert!(stopped_first >= 1);

    let next = brought_up(&machine).await;

    assert!(
        next.unclaimed.iter().any(|one| one.service == "answering"),
        "{next:?}"
    );
    assert!(next.unchecked.is_empty(), "{next:?}");
    assert!(stops(&machine.runner.seen()) > stopped_first);
}

#[tokio::test(start_paused = true)]
async fn a_part_lemonfiber_holds_by_its_record_whose_wait_runs_out_is_asked_who_holds_it() {
    for (name, owner, (stops, claims)) in [
        ("unready-open", vec![holding("open")], (true, 1)),
        ("unready-silent", vec![Answer::Silent], (false, 0)),
        (
            "unready-open-then-silent",
            vec![holding("open"), Answer::Silent],
            (true, 0),
        ),
    ] {
        let http = said(vec![holding("open")], owner);
        let engine = lemonfiber_fixtures::support::Reporting::holding(
            &["answering"],
            lemonfiber_ports::docker::Lifecycle::Running,
            lemonfiber_ports::docker::Health::Starting,
        )
        .alongside(crate::test_support::contracted_engine(&[super::ADAPTER]));
        let machine = super::claiming_over(name, http.clone(), super::PLUGIN, engine);
        let mut baseline = crate::baseline::Baseline::new();
        baseline.record("answering", FIELD, "ours", machine.ctx.stamp());
        crate::seed::run::save_baseline(&machine.ctx, &baseline);

        let first = brought_up(&machine).await;

        assert_eq!(
            first.unclaimed.iter().any(|one| one.service == "answering"),
            stops,
            "{name}: {first:?}"
        );
        assert_eq!(first.unchecked.is_empty(), stops, "{name}: {first:?}");
        assert_eq!(asked_at(&http, CLAIM), claims, "{name}");
        let seen = machine.runner.seen();
        assert_eq!(stopped_the_part(&seen), stops, "{name}: {seen:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_part_seen_open_before_the_wait_is_never_left_running_on_its_record() {
    let http = said(vec![holding("open")], vec![holding("open"), Answer::Silent]);
    let machine = machine("seen-open", http.clone(), true);
    let mut unlisted = machine.ctx.clone();
    unlisted.seams.engine = Arc::new(
        lemonfiber_fixtures::support::Reporting::absent()
            .refusing(&[lemonfiber_fixtures::support::Question::List]),
    );
    let before = Containers::read(&unlisted).await;
    assert!(before.unread());

    let first = started(&machine.ctx, &before, &[]).await;

    assert!(
        first.unclaimed.iter().any(|one| one.service == "answering"),
        "{first:?}"
    );
    assert!(first.unchecked.is_empty(), "{first:?}");
    assert_ne!(recorded_as(&machine).as_deref(), Some("ours"));
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

/// The directory the baseline of a machine is kept in, made unwritable while this is held
/// and writable again when it is dropped, whichever way the test ends.
#[cfg(unix)]
struct Unwritable(Option<std::path::PathBuf>);

#[cfg(unix)]
impl Unwritable {
    /// The directory the baseline of `machine` is kept in, made unwritable.
    fn made(machine: &Machine) -> Self {
        let kept = crate::app::targets::beside_env(&machine.ctx, crate::config::paths::BASELINE);
        let directory = kept
            .as_deref()
            .and_then(std::path::Path::parent)
            .map(std::path::Path::to_path_buf);
        let unwritable = Self(directory);
        unwritable.set(0o555);
        unwritable
    }

    /// Give the directory `mode`.
    fn set(&self, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        if let Some(directory) = &self.0 {
            let _ = std::fs::set_permissions(directory, std::fs::Permissions::from_mode(mode));
        }
    }
}

#[cfg(unix)]
impl Drop for Unwritable {
    fn drop(&mut self) {
        self.set(0o755);
    }
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_part_seen_open_before_the_wait_is_stopped_where_its_record_could_not_be_written() {
    let http = said(vec![holding("open")], vec![holding("open"), Answer::Silent]);
    let machine = machine("seen-open-unwritten", http.clone(), true);
    let mut unlisted = machine.ctx.clone();
    unlisted.seams.engine = Arc::new(
        lemonfiber_fixtures::support::Reporting::absent()
            .refusing(&[lemonfiber_fixtures::support::Question::List]),
    );
    let before = Containers::read(&unlisted).await;
    let unwritable = Unwritable::made(&machine);

    let first = started(&machine.ctx, &before, &[]).await;

    drop(unwritable);
    assert_eq!(
        recorded_as(&machine).as_deref(),
        Some("ours"),
        "the record could not be written"
    );
    assert!(
        first.unclaimed.iter().any(|one| one.service == "answering"),
        "{first:?}"
    );
    assert!(first.unchecked.is_empty(), "{first:?}");
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}

#[tokio::test(start_paused = true)]
async fn a_part_whose_state_a_restore_put_back_is_stopped_where_its_adapter_errs() {
    let http = said(vec![holding("ours")], vec![Answer::Silent]);
    let machine = machine("restored-silent", http.clone(), true);
    let vault = Arc::new(crate::app::fixtures::FakeArchive::of_service("answering"));
    let mut restoring = crate::app::fixtures::keeping(machine.ctx.clone(), &vault);
    restoring.seams.engine = Arc::new(lemonfiber_fixtures::support::Reporting::holding(
        &["answering"],
        crate::ports::docker::Lifecycle::Exited,
        crate::ports::docker::Health::None,
    ));
    restoring.settings.data_root = Some(std::path::PathBuf::from("/srv/media"));

    let restored = crate::app::restore::run(
        &restoring,
        &crate::app::restore::Kept::Named("lemonfiber-answering.tar.gz".to_owned()),
        false,
        &crate::app::restore::Consent::Standing,
    )
    .await;
    let first = brought_up(&machine).await;

    assert!(restored.is_ok_and(|said| said.done.is_some()));
    assert_eq!(vault.extractions().len(), 1);
    assert_eq!(recorded_as(&machine), None);
    assert!(
        first.unclaimed.iter().any(|one| one.service == "answering"),
        "{first:?}"
    );
    assert!(first.unchecked.is_empty(), "{first:?}");
    let seen = machine.runner.seen();
    assert!(stopped_the_part(&seen), "{seen:?}");
}
