use std::cell::RefCell;
use std::sync::Arc;

use lemonfiber_core::app::plugins::MoveOffered;
use lemonfiber_core::app::{dispatch, Command, Ctx, Outcome};
use lemonfiber_core::migration::version::Jump;
use lemonfiber_core::update::run::{Asked, Report, Underway};
use lemonfiber_core::update::Change;

use lemonfiber_fixtures::pulled::Pulled;

use super::{agreed, answered, settled_by, Agreed, ASK_TO_INTERRUPT, ASK_TO_UPDATE};

/// An update of every service, rehearsed, letting the downloads finish first.
fn bare() -> Asked {
    Asked {
        service: None,
        confirm: false,
        underway: Underway::Finishes,
        offer: None,
        approved: Vec::new(),
    }
}

/// One step of sonarr's, refused where `refused` says so.
fn step(refused: bool) -> Change {
    Change {
        service: "sonarr".to_owned(),
        current: "4.0.15".to_owned(),
        target: "4.0.16".to_owned(),
        jump: Jump::Patch,
        irreversible: false,
        refused,
        because: String::new(),
    }
}

/// A move in place of `plugin`'s, its install listing `approvals`.
fn moving(plugin: &str, approvals: &[&str]) -> MoveOffered {
    MoveOffered {
        plugin: plugin.to_owned(),
        service: plugin.to_owned(),
        interrupts: Vec::new(),
        configured_by: None,
        from: None,
        shipped_in: None,
        withdrawn: None,
        changes: Vec::new(),
        taking: Vec::new(),
        approvals: approvals.iter().map(|one| (*one).to_owned()).collect(),
    }
}

/// The rehearsal of an update carrying `changes` and `moves`.
fn rehearsed(changes: Vec<Change>, moves: Vec<MoveOffered>) -> Report {
    Report {
        rehearsed: false,
        state: lemonfiber_core::update::state(&changes, &[]),
        changes,
        in_flight: Vec::new(),
        in_flight_unread: Vec::new(),
        interrupted: Vec::new(),
        interrupted_unread: Vec::new(),
        interrupts: Vec::new(),
        proxy: None,
        backs_up: false,
        confirmed: false,
        backup: None,
        stack_edits: Vec::new(),
        applied: Vec::new(),
        halted: None,
        held: Vec::new(),
        stayed_down: Vec::new(),
        left_stopped: Vec::new(),
        changelog: crate::render::fixtures::notes("0.4.0"),
        offer: "the-offer".to_owned(),
        unvetted: None,
        moved: Vec::new(),
        moves,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
        pulled_into: None,
        first: lemonfiber_core::model::FirstStart::default(),
    }
}

/// A rehearsal with a step and two moves in place, one approval each.
fn on_offer() -> Report {
    rehearsed(
        vec![step(false)],
        vec![
            moving("jellyfin", &["render@jellyfin"]),
            moving("seerr", &["egress@seerr"]),
        ],
    )
}

/// What `agreed` makes of `report`, the answers given in turn from `says`, and every
/// question it put.
fn put_to(report: &Report, says: &[&str]) -> (Agreed, Vec<String>) {
    let put = RefCell::new(Vec::new());
    let ask = |question: &str| {
        let mut put = put.borrow_mut();
        let said = says.get(put.len()).copied().unwrap_or_default();
        put.push(question.to_owned());
        said.to_owned()
    };
    let agreed = agreed(bare(), report, &ask);
    (agreed, put.into_inner())
}

/// The steps are asked first and each approval after it on its own, and the yes to all
/// of them takes the offer shown with exactly the approvals given.
#[test]
fn each_approval_is_asked_on_its_own_after_the_steps() {
    let (agreed, put) = put_to(&on_offer(), &["y", "y", "y"]);

    assert_eq!(
        put,
        [
            ASK_TO_UPDATE,
            "Approve render@jellyfin, apart from the offer? [y/N]",
            "Approve egress@seerr, apart from the offer? [y/N]",
        ]
    );
    assert_eq!(
        agreed,
        Agreed::Yes(Asked {
            confirm: true,
            offer: Some("the-offer".to_owned()),
            approved: vec!["render@jellyfin".to_owned(), "egress@seerr".to_owned()],
            ..bare()
        })
    );
}

/// Something still coming down is asked about once, after the steps, where nothing typed
/// says what to do with it: a yes interrupts it and anything else takes nothing.
#[test]
fn what_is_still_coming_down_is_interrupted_only_by_a_yes_of_its_own() {
    let mut report = rehearsed(vec![step(false)], Vec::new());
    report.in_flight = vec!["Ubuntu.iso (94%)".to_owned()];
    let answering = |underway, says: &[&str]| {
        let put = RefCell::new(Vec::new());
        let ask = |question: &str| {
            let mut put = put.borrow_mut();
            let said = says.get(put.len()).copied().unwrap_or_default();
            put.push(question.to_owned());
            said.to_owned()
        };
        let agreed = agreed(Asked { underway, ..bare() }, &report, &ask);
        let took = match agreed {
            Agreed::Yes(asked) => Some(asked.underway),
            Agreed::No | Agreed::Nothing => None,
        };
        (took, put.into_inner())
    };
    let both = vec![ASK_TO_UPDATE.to_owned(), ASK_TO_INTERRUPT.to_owned()];

    assert_eq!(
        answering(Underway::Unsaid, &["y", "y"]),
        (Some(Underway::Interrupted), both.clone())
    );
    assert_eq!(answering(Underway::Unsaid, &["y", ""]), (None, both));
    for said in [Underway::Finishes, Underway::Interrupted] {
        assert_eq!(
            answering(said, &["y"]),
            (Some(said), vec![ASK_TO_UPDATE.to_owned()])
        );
    }
}

/// A download client that did not say what it is downloading is asked about as a download is.
#[test]
fn a_client_that_did_not_say_is_interrupted_only_by_a_yes_of_its_own() {
    let mut report = rehearsed(vec![step(false)], Vec::new());
    report.in_flight_unread = vec![lemonfiber_core::app::Unread {
        service: "qbittorrent".to_owned(),
        protocol: lemonfiber_core::dashboard::Protocol::Torrent,
        because: lemonfiber_core::app::Because::Silent,
    }];
    let put = RefCell::new(Vec::new());
    let ask = |question: &str| {
        put.borrow_mut().push(question.to_owned());
        "y".to_owned()
    };
    let unsaid = Asked {
        underway: Underway::Unsaid,
        ..bare()
    };

    let agreed = agreed(unsaid, &report, &ask);

    assert!(
        matches!(&agreed, Agreed::Yes(asked) if asked.underway == Underway::Interrupted),
        "{agreed:?}"
    );
    assert_eq!(put.into_inner(), [ASK_TO_UPDATE, ASK_TO_INTERRUPT]);
}

/// A no, or a stray return, to the steps or to any one approval takes nothing, and
/// nothing is asked after it.
#[test]
fn any_no_takes_nothing() {
    for (says, asked) in [
        (&["n"][..], 1),
        (&[""][..], 1),
        (&["y", "n"][..], 2),
        (&["y", "y", "no"][..], 3),
        (&["y", "y", ""][..], 3),
    ] {
        let (agreed, put) = put_to(&on_offer(), says);

        assert_eq!(agreed, Agreed::No, "{says:?}");
        assert_eq!(put.len(), asked, "{says:?}: {put:?}");
    }
}

/// A stack with nothing to take, or only steps that are refused, is asked nothing.
#[test]
fn nothing_to_take_is_asked_nothing() {
    for report in [
        rehearsed(Vec::new(), Vec::new()),
        rehearsed(vec![step(true)], Vec::new()),
    ] {
        let (agreed, put) = put_to(&report, &["y"]);

        assert_eq!(agreed, Agreed::Nothing);
        assert!(put.is_empty(), "{put:?}");
    }
}

/// A move in place alone, with every service on its pin, is still asked, approval
/// included.
#[test]
fn a_move_in_place_alone_is_asked() {
    let report = rehearsed(Vec::new(), vec![moving("jellyfin", &["render@jellyfin"])]);

    let (agreed, put) = put_to(&report, &["y", "y"]);

    assert_eq!(put.len(), 2, "{put:?}");
    assert!(
        matches!(agreed, Agreed::Yes(Asked { ref approved, .. }) if approved == &["render@jellyfin"])
    );
}

/// Where an update is answered: whether it is machine-readable and whether anybody is at
/// a terminal.
#[derive(Clone, Copy)]
struct Where {
    /// Whether the run answers in machine-readable form.
    json: bool,
    /// Whether anybody is at a terminal to ask.
    at_a_terminal: bool,
}

/// A run in words with somebody at a terminal.
const AT_A_TERMINAL: Where = Where {
    json: false,
    at_a_terminal: true,
};

/// A context over the stack this repository carries, its images those of `images`.
fn holding(images: Arc<Pulled>) -> Ctx {
    lemonfiber_testing::a_context().build().with_images(images)
}

/// A context whose stack stands behind the curator's pin, so a rehearsal has a step.
fn behind() -> Ctx {
    holding(Pulled::holding(vec![Pulled::image(
        "lscr.io/linuxserver/sonarr:4.0.14",
        1,
        &["lemonfiber"],
    )]))
}

/// What `answered` makes of `asked` against `ctx`, answered from `at`, every question
/// answered yes, and every question it put.
async fn answering(ctx: &Ctx, asked: Asked, at: Where) -> (Result<Command, ()>, Vec<String>) {
    let put = RefCell::new(Vec::new());
    let ask = |question: &str| {
        put.borrow_mut().push(question.to_owned());
        "y".to_owned()
    };
    let command = answered(ctx, asked, at.json, at.at_a_terminal, &ask)
        .await
        .map_err(|_| ());
    (command, put.into_inner())
}

/// At a terminal, a stack behind its pins is asked to take the steps, and the yes takes
/// them with the offer the rehearsal showed.
#[tokio::test]
async fn a_step_on_offer_at_a_terminal_is_asked_and_takes_the_offer_shown() {
    let ctx = behind();
    let shown = match dispatch(Command::Update(bare()), &ctx).await {
        Ok(Outcome::Update(report)) => Some(report.offer),
        _ => None,
    };

    let (command, put) = answering(&ctx, bare(), AT_A_TERMINAL).await;

    assert!(shown.is_some(), "the rehearsal was refused");
    assert_eq!(put, [ASK_TO_UPDATE]);
    assert_eq!(
        command,
        Ok(Command::Update(Asked {
            confirm: true,
            offer: shown,
            ..bare()
        }))
    );
}

/// A machine-readable run, a run with nobody at a terminal and a rehearsal each stay the
/// update they were typed as, with a step on offer: nothing is asked, confirmed or
/// approved, and one saying nothing of a download is left to be refused over it.
#[tokio::test]
async fn a_run_nobody_can_answer_stays_as_typed() {
    for (ctx, at) in [
        (
            behind(),
            Where {
                json: true,
                at_a_terminal: true,
            },
        ),
        (
            behind(),
            Where {
                json: false,
                at_a_terminal: false,
            },
        ),
        (behind().rehearsing(), AT_A_TERMINAL),
    ] {
        for underway in [Underway::Unsaid, Underway::Finishes] {
            let typed = Asked { underway, ..bare() };
            let (command, put) = answering(&ctx, typed.clone(), at).await;

            assert_eq!(command, Ok(Command::Update(typed)));
            assert!(put.is_empty(), "{put:?}");
        }
    }
}

/// A run that typed its yes, its offer or an approval goes ahead as typed, and nothing it
/// did not type is approved for it.
#[tokio::test]
async fn a_typed_answer_is_asked_nothing_and_approves_only_what_it_typed() {
    for typed in [
        Asked {
            confirm: true,
            ..bare()
        },
        Asked {
            offer: Some("the-offer".to_owned()),
            ..bare()
        },
        Asked {
            approved: vec!["render@jellyfin".to_owned()],
            ..bare()
        },
    ] {
        let (command, put) = answering(&behind(), typed.clone(), AT_A_TERMINAL).await;

        assert_eq!(command, Ok(Command::Update(typed)));
        assert!(put.is_empty(), "{put:?}");
    }
}

/// At a terminal, a stack already on every pin is shown and asked nothing, and moves
/// nothing.
#[tokio::test]
async fn a_stack_on_every_pin_is_shown_and_asked_nothing_at_a_terminal() {
    let ctx = holding(Pulled::holding(Vec::new()));

    let (command, put) = answering(&ctx, bare(), AT_A_TERMINAL).await;

    assert!(command.is_err(), "{command:?}");
    assert!(put.is_empty(), "{put:?}");
}

/// At a terminal, a rehearsal that is refused is answered as the update typed, which
/// says why, and nothing is asked.
#[tokio::test]
async fn a_refused_rehearsal_at_a_terminal_is_answered_as_typed() {
    let ctx = holding(Pulled::unreachable("no engine here"));

    let (command, put) = answering(&ctx, bare(), AT_A_TERMINAL).await;

    assert_eq!(command, Ok(Command::Update(bare())));
    assert!(put.is_empty(), "{put:?}");
}

/// A yes takes the update agreed; a no and nothing to take each take nothing.
#[test]
fn only_a_yes_is_taken() {
    let confirmed = Asked {
        confirm: true,
        ..bare()
    };

    assert_eq!(
        settled_by(Agreed::Yes(confirmed.clone()), on_offer()).ok(),
        Some(Command::Update(confirmed))
    );
    assert!(settled_by(Agreed::No, on_offer()).is_err());
    assert!(settled_by(Agreed::Nothing, on_offer()).is_err());
}
