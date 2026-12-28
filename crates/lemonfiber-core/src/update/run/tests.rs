use super::{
    left_whole, named, narrowed, stands, still_transferring, update, Asked, Interrupting, Moved,
    Report, Underway,
};
use crate::app::engine::Unfinished;
use crate::app::Ctx;
use crate::dashboard::Protocol;
use crate::ports::process::{Output, Runner};
use crate::test_support::{a_context, nowhere};
use crate::update::State as Standing;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::Recording;
use std::sync::Arc;

/// What was asked, with nothing narrowed and nothing agreed to.
fn asking() -> Asked {
    Asked {
        approved: Vec::new(),
        service: None,
        confirm: false,
        underway: Underway::Unsaid,
        offer: None,
    }
}

/// A run against an engine that has pulled nothing.
///
/// Named rather than left to the default, which is this machine's own daemon: a
/// test that read a real engine would answer differently on every machine it ran
/// on, and would answer nothing at all where no daemon is installed.
fn nothing_pulled() -> Ctx {
    a_context().build().with_images(Pulled::holding(Vec::new()))
}

/// The manifest the shipped stack declares.
fn manifest() -> Option<lemonfiber_manifest::Manifest> {
    let ctx = a_context().build();
    let today = ctx.today();
    ctx.stack.checked_manifest(today).ok()
}

#[tokio::test]
async fn a_stack_whose_engine_answers_nothing_is_already_on_its_pins() {
    let ctx = nothing_pulled();
    let read = update(&ctx, asking()).await;
    let state = read.map(|report| (report.state, report.changes.len(), report.confirmed));
    assert_eq!(state.ok(), Some((Standing::Current, 0, false)));
}

/// The word a run comes to counts the plugins beside the services, and is never that the
/// stack is current while one is on offer.
#[test]
fn a_stack_with_anything_on_offer_is_never_current() {
    let moved = |taken: &[bool]| -> Vec<Moved> {
        taken
            .iter()
            .map(|taken| Moved {
                plugin: "seerr".to_owned(),
                service: "seerr".to_owned(),
                from: Some("0.19.2".to_owned()),
                taken: *taken,
                why: (!taken).then(|| "it did not hold".to_owned()),
            })
            .collect()
    };

    for (services, taken, on_offer, came_to) in [
        (Standing::Current, vec![], false, Standing::Current),
        (Standing::Current, vec![], true, Standing::UpdatesAvailable),
        (Standing::Current, vec![true], false, Standing::Updated),
        (Standing::Current, vec![true], true, Standing::Updated),
        (
            Standing::Current,
            vec![true, false],
            true,
            Standing::Partial,
        ),
        (Standing::Current, vec![false], true, Standing::Failed),
        (Standing::Updated, vec![true], false, Standing::Updated),
        (
            Standing::Updated,
            vec![true, false],
            true,
            Standing::Partial,
        ),
        (Standing::Partial, vec![], true, Standing::Partial),
        (
            Standing::UpdatesAvailable,
            vec![true],
            false,
            Standing::UpdatesAvailable,
        ),
    ] {
        assert_eq!(
            stands(services, &moved(&taken), on_offer),
            came_to,
            "{services:?} {taken:?} {on_offer}"
        );
    }
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_is_refused_rather_than_reported_as_current() {
    let ctx = a_context()
        .over(nowhere())
        .build()
        .with_images(Pulled::holding(Vec::new()));
    let read = update(&ctx, asking()).await;
    assert!(
        read.is_err(),
        "a stack nothing could read said what it holds"
    );
}

#[tokio::test]
async fn an_engine_that_will_not_say_what_it_pulled_stops_the_reading() {
    let ctx = a_context()
        .build()
        .with_images(Pulled::unreachable("no daemon here"));
    let read = update(&ctx, asking()).await;
    let code = read.err().map(|problem| problem.code.to_string());
    assert_eq!(code.as_deref(), Some("UPDATE-1"));
}

#[tokio::test]
async fn a_service_the_stack_does_not_declare_is_refused_by_name() {
    let ctx = nothing_pulled();
    let read = update(
        &ctx,
        Asked {
            approved: Vec::new(),
            service: Some("not-a-service".to_owned()),
            ..asking()
        },
    )
    .await;
    let code = read.err().map(|problem| problem.code.to_string());
    assert_eq!(code.as_deref(), Some("UPDATE-2"));
}

#[test]
fn narrowing_to_one_service_leaves_the_rest_of_the_stack_alone() {
    let manifest = manifest();
    let only = manifest
        .as_ref()
        .and_then(|manifest| narrowed(manifest, Some("sonarr")).ok())
        .unwrap_or_default();
    let names: Vec<String> = only.into_iter().map(|pin| pin.service).collect();
    assert_eq!(names, vec!["sonarr".to_owned()]);
}

#[test]
fn narrowing_to_nothing_takes_every_service_the_stack_declares() {
    let manifest = manifest();
    let every = manifest
        .as_ref()
        .and_then(|manifest| narrowed(manifest, None).ok())
        .unwrap_or_default();
    let count = every.len();
    assert!(count > 10, "{count} services");
}

#[test]
fn what_is_in_flight_is_named_with_how_far_along_it_is() {
    let active = [Unfinished {
        protocol: Protocol::Torrent,
        name: "Ubuntu.iso".to_owned(),
        progress: 94,
    }];
    assert_eq!(named(&active), vec!["Ubuntu.iso (94%)".to_owned()]);
}

#[test]
fn a_run_that_would_interrupt_a_transfer_says_how_to_let_it_finish() {
    let problem = still_transferring(&["Ubuntu.iso (94%)".to_owned()]);
    let remedy = problem.remedies.first().and_then(|one| one.detail.clone());
    assert_eq!(problem.code.to_string(), "UPDATE-3");
    assert_eq!(
        remedy.as_deref(),
        Some("lemonfiber update stack --confirm --wait")
    );
    assert!(
        problem.remedies.iter().any(|one| {
            one.detail.as_deref() == Some("lemonfiber update stack --confirm --interrupt")
        }),
        "{:?}",
        problem.remedies
    );
}

#[test]
fn a_proposal_carries_nothing_a_run_would_have_left_behind() {
    let report = Report::proposed(Vec::new(), Vec::new(), false);
    assert_eq!(report.clone(), report);
    assert_eq!(report.backup, None);
    assert_eq!(report.halted, None);
    assert!(report.applied.is_empty());
}

/// A wait asked for stands before an interruption, and neither is nothing said.
#[test]
fn what_becomes_of_what_is_coming_down_is_what_was_asked() {
    use crate::app::Waiting;

    assert_eq!(
        Underway::asked(Waiting::Never, false.into()),
        Underway::Unsaid
    );
    assert_eq!(
        Underway::asked(Waiting::Never, true.into()),
        Underway::Interrupted
    );
    for interrupt in [Interrupting::Never, Interrupting::TheDownloads] {
        assert_eq!(
            Underway::asked(Waiting::ForTheDownloads, interrupt),
            Underway::Finishes
        );
    }
}

/// A rehearsal answers an offer, and carrying it back unchanged is answered as asked.
#[tokio::test]
async fn an_update_answering_the_offer_it_was_rehearsed_with_goes_ahead() {
    let ctx = nothing_pulled();
    let rehearsed = update(&ctx, asking()).await.map(|report| report.offer);
    let offer = rehearsed.unwrap_or_default();
    assert!(!offer.is_empty());
    let answered = update(
        &ctx,
        Asked {
            approved: Vec::new(),
            offer: Some(offer.clone()),
            ..asking()
        },
    )
    .await;
    assert!(answered.is_ok_and(|report| report.offer == offer));
}

/// An offer for other steps is refused before anything is pulled, stopped or started.
#[tokio::test]
async fn an_update_answering_an_offer_that_moved_is_refused() {
    let ctx = nothing_pulled();
    let refused = update(
        &ctx,
        Asked {
            approved: Vec::new(),
            confirm: true,
            offer: Some("ffffffff".to_owned()),
            ..asking()
        },
    )
    .await
    .err();
    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::update::UPDATE_MOVED)
    );
}

/// One step named differently is a different offer, and the same steps are the same one.
#[test]
fn an_offer_names_every_step_it_was_made_over() {
    let step = |target: &str| crate::update::Change {
        service: "sonarr".to_owned(),
        current: "4.0.1".to_owned(),
        target: target.to_owned(),
        jump: crate::migration::version::Jump::Patch,
        irreversible: false,
        refused: false,
        because: String::new(),
    };
    let offer = super::offered(&[step("4.0.2")], &[]);
    assert_eq!(offer, super::offered(&[step("4.0.2")], &[]));
    assert_ne!(offer, super::offered(&[step("4.0.3")], &[]));
    assert_ne!(offer, super::offered(&[], &[]));
    let moving = ["jellyfin".to_owned(), "1a2b".to_owned()];
    assert_ne!(offer, super::offered(&[step("4.0.2")], &moving));
    assert_ne!(
        super::offered(&[step("4.0.2")], &moving),
        super::offered(
            &[step("4.0.2")],
            &["jellyfin".to_owned(), "3c4d".to_owned()]
        )
    );
}

/// A confirmed update with nothing to move is answered as confirmed, and moves nothing.
#[tokio::test]
async fn a_confirmed_update_with_nothing_to_move_moves_nothing() {
    let ctx = nothing_pulled();
    let confirmed = update(
        &ctx,
        Asked {
            approved: Vec::new(),
            confirm: true,
            ..asking()
        },
    )
    .await
    .map(|report| (report.confirmed, report.changes.len(), report.applied.len()));
    assert_eq!(confirmed.ok(), Some((true, 0, 0)));
}

/// A confirmed update whose one change moves a service the stack holds back stops,
/// captures, fetches and moves nothing, names that service as held, and leaves the change
/// on offer for the next update.
#[tokio::test]
async fn a_confirmed_update_whose_only_change_is_held_back_moves_nothing_and_names_it() {
    let pin = manifest()
        .as_ref()
        .and_then(|manifest| narrowed(manifest, Some("gluetun")).ok())
        .and_then(|pins| pins.into_iter().next());
    assert!(pin.is_some(), "the stack declares gluetun");
    let (image, older) = pin.map_or_else(Default::default, |pin| {
        let older = if pin.tag.starts_with('v') {
            "v0.0.1"
        } else {
            "0.0.1"
        };
        (pin.image, older.to_owned())
    });
    let runner = Arc::new(Recording::answering(Ok(Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    })));
    let mut ctx = a_context().build();
    ctx.seams.runner = Arc::clone(&runner) as Arc<dyn Runner>;
    let project = ctx.settings.project.clone();
    let ctx = ctx.with_images(Pulled::holding(vec![Pulled::image(
        &format!("{image}:{older}"),
        1,
        &[project.as_str()],
    )]));

    let report = update(
        &ctx,
        Asked {
            service: Some("gluetun".to_owned()),
            confirm: true,
            ..asking()
        },
    )
    .await;

    assert!(report.is_ok(), "{:?}", report.as_ref().err());
    let report = report.ok();
    assert_eq!(
        report.as_ref().map(|one| one.held.clone()),
        Some(vec!["gluetun".to_owned()])
    );
    assert_eq!(
        report.as_ref().map(|one| (
            one.state,
            one.changes.len(),
            one.applied.len(),
            one.backup.is_none()
        )),
        Some((Standing::UpdatesAvailable, 1, 0, true))
    );
    let moved: Vec<&str> = ["pull", "stop", "up", "start"]
        .into_iter()
        .filter(|subcommand| runner.ran(subcommand))
        .collect();
    assert_eq!(moved, Vec::<&str>::new(), "{:?}", runner.seen());
}

#[test]
fn only_a_run_that_left_every_part_it_first_started_claimed_and_proved_takes_the_moves() {
    let whole = Report::proposed(Vec::new(), Vec::new(), true);
    let mut unclaimed = whole.clone();
    unclaimed.first.unclaimed = vec![crate::model::Unclaimed {
        service: "trackarr".to_owned(),
        adapter: Some("trackarr-adapter".to_owned()),
        why: "nobody holds it".to_owned(),
    }];
    let mut unstopped = whole.clone();
    unstopped.first.unstopped = vec![crate::model::Unstopped {
        service: "trackarr".to_owned(),
        because: "the engine would not stop it".to_owned(),
    }];
    let mut halted = whole.clone();
    halted.halted = Some("sonarr did not come back".to_owned());
    let mut unproved = whole.clone();
    unproved.first.stopped = vec!["trackarr".to_owned()];
    let mut unasked = whole.clone();
    unasked.first.unasked = Some("the stack could not be read".to_owned());

    assert!(left_whole(&whole));
    assert!(!left_whole(&unclaimed));
    assert!(!left_whole(&unstopped));
    assert!(!left_whole(&halted));
    assert!(!left_whole(&unproved));
    assert!(!left_whole(&unasked));
}

mod behind;
