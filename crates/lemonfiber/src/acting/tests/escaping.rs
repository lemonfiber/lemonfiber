//! Every stage this screen can be in, reached the way an operator reaches it: Escape
//! backs out of each, and each list marks the row the keys are on.

use super::super::installing::started;
use super::super::stage::Stage;
use super::*;
use lemonfiber_core::app::InstallOffered;
use std::collections::BTreeSet;

/// Escapes pressed before a stage that has not backed out counts as a trap: more than
/// any flow nests, so a stage that needs them all is one an operator would give up on.
const ESCAPES: usize = 4;

/// What a stage is called, one arm per stage and no wildcard, so a stage added to the
/// screen fails to compile here until it has a name, and then fails
/// [`every_stage_is_reached`] until a walk below reaches it.
fn kind(stage: &Stage) -> &'static str {
    match stage {
        Stage::Idle => "Idle",
        Stage::Choosing { .. } => "Choosing",
        Stage::Inside { .. } => "Inside",
        Stage::Confirming { .. } => "Confirming",
        Stage::Interrupting { account: None, .. } => "Interrupting, asking",
        Stage::Interrupting { .. } => "Interrupting",
        Stage::Installing { .. } => "Installing",
        Stage::Running { .. } => "Running",
        Stage::Came(_) => "Came",
        Stage::Door(_) => "Door",
        Stage::Wondering(_) => "Wondering",
        Stage::Typing { .. } => "Typing",
        Stage::Waiting { .. } => "Waiting",
        Stage::Following(_) => "Following",
        Stage::Narrowing { .. } => "Narrowing",
        Stage::Answered { .. } => "Answered",
        Stage::Sending(_) => "Sending",
        Stage::Naming { .. } => "Naming",
        Stage::Bundling { .. } => "Bundling",
        Stage::Allowing { .. } => "Allowing",
        Stage::Limiting { .. } => "Limiting",
        Stage::Unrated { .. } => "Unrated",
        Stage::Weighing { .. } => "Weighing",
        Stage::Agreeing { .. } => "Agreeing",
        Stage::Doing { .. } => "Doing",
        Stage::Starting(_) => "Starting",
        Stage::Wording { .. } => "Wording",
        Stage::Picking { .. } => "Picking",
        Stage::Beginning { .. } => "Beginning",
        Stage::Keeping { .. } => "Keeping",
        Stage::Deciding(_) => "Deciding",
        Stage::Scoping { .. } => "Scoping",
        Stage::Grading { .. } => "Grading",
        Stage::Costing { .. } => "Costing",
        Stage::Settling { .. } => "Settling",
        Stage::Applying { .. } => "Applying",
        Stage::Righting(_) => "Righting",
        Stage::Looking(_) => "Looking",
        Stage::Marking { .. } => "Marking",
        Stage::Consenting { .. } => "Consenting",
        Stage::Warned { .. } => "Warned",
        Stage::Answering { .. } => "Answering",
        Stage::Putting(_) => "Putting",
        Stage::Disturbing(_) => "Disturbing",
        Stage::Handing { open, .. } => match open {
            super::super::surface::Open::Choosing(_) => "Handing a list",
            _ => "Handing",
        },
    }
}

/// Every name [`kind`] gives, which the walks have to reach between them.
const EVERY: [&str; 46] = [
    "Idle",
    "Choosing",
    "Inside",
    "Confirming",
    "Interrupting, asking",
    "Interrupting",
    "Installing",
    "Running",
    "Came",
    "Door",
    "Wondering",
    "Typing",
    "Waiting",
    "Following",
    "Narrowing",
    "Answered",
    "Sending",
    "Naming",
    "Bundling",
    "Allowing",
    "Limiting",
    "Unrated",
    "Weighing",
    "Agreeing",
    "Doing",
    "Starting",
    "Wording",
    "Picking",
    "Beginning",
    "Keeping",
    "Deciding",
    "Scoping",
    "Grading",
    "Costing",
    "Settling",
    "Applying",
    "Righting",
    "Looking",
    "Marking",
    "Consenting",
    "Warned",
    "Answering",
    "Putting",
    "Disturbing",
    "Handing",
    "Handing a list",
];

/// The stages that are a list the keys move over.
const LISTS: [&str; 17] = [
    "Choosing",
    "Inside",
    "Wondering",
    "Narrowing",
    "Sending",
    "Bundling",
    "Limiting",
    "Unrated",
    "Starting",
    "Picking",
    "Deciding",
    "Scoping",
    "Grading",
    "Righting",
    "Marking",
    "Warned",
    "Handing a list",
];

/// The screen with one stage put in place, for the stages a flow's own tests build.
fn in_stage(stage: Stage) -> Acting {
    let mut acting = Acting::opened();
    acting.stage = stage;
    acting
}

/// Characters typed onto whatever line is open.
fn typed(acting: &mut Acting, said: &str) {
    for character in said.chars() {
        acting.pressed(&Press::Typed(character));
    }
}

/// The screen with a start's list open, at the stack's first form.
fn listing() -> Acting {
    choosing('u', a_listing()).0
}

/// A start that installs a part nobody has agreed to install, which is what puts the
/// question before it.
fn an_unanswered_install() -> Acting {
    let Some(offer) = super::super::offer::tests::offering("up") else {
        unreachable!("the dashboard offers up");
    };
    let mut report = a_lifecycle("up", a_plan("library", Vec::new()));
    report.status = None;
    report.offer = Some("the-offer".to_owned());
    report.installing = vec![InstallOffered {
        plugin: "jellyfin".to_owned(),
        offer: Some("its-install".to_owned()),
        why: None,
        taking: Vec::new(),
        reaching: Vec::new(),
        approvals: Vec::new(),
    }];
    let taken = super::super::offer::Taken {
        covers: Vec::new(),
        command: Command::Up {
            forms: Vec::new(),
            offer: None,
        },
        each: "form",
    };
    in_stage(started(offer, taken, &report))
}

/// A listing of two stuck downloads, which a question narrows by taking one.
fn two_stuck() -> StuckReport {
    StuckReport {
        items: ["The Expanse", "Dune"]
            .into_iter()
            .map(|title| StuckEntry {
                title: title.to_owned(),
                service: "sonarr".to_owned(),
                stage: TraceStage::Downloading,
            })
            .collect(),
        incomplete: false,
    }
}

/// The screen having been answered with two stuck downloads to narrow by.
fn narrowing() -> Acting {
    let mut acting = asking("what is stuck");
    acting.came_to(Ok(Outcome::Stuck(two_stuck())));
    acting
}

/// The screen having been answered with a diagnosis, a widening offered under it.
fn diagnosed() -> Acting {
    let mut acting = asking("how this stack is doing");
    acting.came_to(Ok(Outcome::Doctor(a_diagnosis())));
    acting
}

/// The screen having named who an invitation is for and which libraries it opens.
fn inviting() -> Acting {
    let (mut acting, _) = sending("invite");
    typed(&mut acting, "ana");
    acting.pressed(&Press::Accept);
    typed(&mut acting, "Films");
    acting.pressed(&Press::Accept);
    acting
}

/// The screen having been told what a reset would throw away.
fn weighed() -> Acting {
    let (mut acting, _) = sending("reset");
    acting.came_to(Ok(Outcome::Reset(ResetReport {
        rehearsed: false,
        reverted: Vec::new(),
        reverted_connections: Vec::new(),
        not_put_back: Vec::new(),
        unstopped: Vec::new(),
        confirmed: false,
        offer: "00000000-00000000".to_owned(),
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
    })));
    acting
}

/// The screen having a guard's forms to choose between.
fn picking() -> Acting {
    let mut acting = starting("watch");
    acting.told(Ok(Outcome::Forms(a_listing())));
    acting
}

/// The screen with a quality choice made and the question put over it.
fn settling() -> Acting {
    let (mut acting, _) = changing("quality-set");
    acting.pressed(&Press::Accept);
    acting.pressed(&Press::Forward);
    acting.pressed(&Press::Accept);
    acting
}

/// The screen having read a diagnosis warning about two things, either of which can
/// be accepted.
fn warned_twice() -> Acting {
    let warning = |check: &str| {
        Finding::in_category(
            Category::Vpn,
            check,
            "The download client is not behind the tunnel",
            Verdict::Warn(a_failure()),
        )
    };
    let (mut acting, _) = putting("accept");
    acting.came_to(Ok(Outcome::Doctor(DoctorReport {
        rehearsed: false,
        overall: Overall::Degraded,
        findings: vec![warning("vpn.unprotected"), warning("vpn.leaking")],
    })));
    acting
}

/// The screen after one more press.
fn then(mut acting: Acting, press: &Press) -> Acting {
    acting.pressed(press);
    acting
}

/// The screen in each stage of an action taken on a key, and of the front door's code.
fn actions() -> Vec<(&'static str, Acting)> {
    let mut door = Acting::opened();
    door.door = Some("http://kitchen-nas.local:5055".to_owned());
    vec![
        ("Idle", Acting::opened()),
        ("Choosing", listing()),
        ("Inside", {
            let mut acting = holding('u');
            onto(&mut acting, "Full stack");
            then(acting, &Press::Accept)
        }),
        ("Confirming", then(listing(), &Press::Accept)),
        (
            "Interrupting, asking",
            then(choosing('t', a_listing()).0, &Press::Accept),
        ),
        ("Interrupting", {
            let mut acting = then(choosing('t', a_listing()).0, &Press::Accept);
            acting.came_to(Ok(Outcome::InFlight(coming_down())));
            acting
        }),
        ("Installing", an_unanswered_install()),
        (
            "Running",
            then(then(listing(), &Press::Accept), &Press::Typed('y')),
        ),
        ("Came", {
            let mut acting = then(then(listing(), &Press::Accept), &Press::Typed('y'));
            acting.came_to(Err(Box::new(a_failure())));
            acting
        }),
        ("Door", then(door, &Press::Typed(super::super::door::KEY))),
    ]
}

/// The screen in each stage of a question, and of the run a diagnosis widens to.
fn questions() -> Vec<(&'static str, Acting)> {
    vec![
        (
            "Wondering",
            then(Acting::opened(), &Press::Typed(question::KEY)),
        ),
        ("Typing", asking_where()),
        ("Waiting", asking("how this stack is doing")),
        ("Following", then(narrowing(), &Press::Accept)),
        ("Narrowing", narrowing()),
        ("Answered", diagnosed()),
        ("Disturbing", then(diagnosed(), &Press::Typed('y'))),
    ]
}

/// The screen in each stage of an errand.
fn errands() -> Vec<(&'static str, Acting)> {
    vec![
        (
            "Sending",
            then(Acting::opened(), &Press::Typed(errand::KEY)),
        ),
        ("Naming", sending("restore").0),
        ("Bundling", {
            let (mut acting, _) = sending("support");
            typed(&mut acting, "50");
            then(acting, &Press::Accept)
        }),
        ("Allowing", {
            let (mut acting, _) = sending("invite");
            typed(&mut acting, "ana");
            then(acting, &Press::Accept)
        }),
        ("Limiting", inviting()),
        ("Unrated", {
            let mut acting = inviting();
            let twelve = lemonfiber_core::age_limit::OFFERED
                .iter()
                .find(|step| step.age == 12)
                .map_or_else(String::new, |step| {
                    lemonfiber_words::age::reading(Some(step.age))
                });
            onto(&mut acting, &twelve);
            then(acting, &Press::Accept)
        }),
        ("Weighing", sending("reset").0),
        ("Agreeing", weighed()),
        ("Doing", then(sending("backup").0, &Press::Typed('y'))),
    ]
}

/// The screen in each stage of the two that keep going, and of a quality change.
fn going() -> Vec<(&'static str, Acting)> {
    vec![
        (
            "Starting",
            then(Acting::opened(), &Press::Typed(lasting::KEY)),
        ),
        ("Wording", starting("walkthrough")),
        ("Picking", picking()),
        ("Beginning", then(starting("walkthrough"), &Press::Accept)),
        (
            "Keeping",
            then(then(picking(), &Press::Accept), &Press::Typed('y')),
        ),
        (
            "Deciding",
            then(Acting::opened(), &Press::Typed(quality::KEY)),
        ),
        ("Scoping", changing("quality-set").0),
        ("Grading", then(changing("quality-set").0, &Press::Accept)),
        ("Costing", changing("quality-upgrade").0),
        ("Settling", settling()),
        ("Applying", then(settling(), &Press::Typed('y'))),
    ]
}

/// The screen in each stage of putting right what a diagnosis found, and of handing the terminal over.
fn repairs() -> Vec<(&'static str, Acting)> {
    vec![
        (
            "Righting",
            then(Acting::opened(), &Press::Typed(mending::KEY)),
        ),
        ("Looking", putting("repair").0),
        ("Marking", in_stage(mending::tests::an_offer())),
        ("Consenting", in_stage(mending::tests::an_agreement())),
        ("Warned", warned_twice()),
        ("Answering", in_stage(mending::tests::an_answer())),
        (
            "Putting",
            in_stage(mending::tests::pressed(mending::tests::an_agreement(), &Press::Typed('y')).1),
        ),
        (
            "Handing",
            then(Acting::opened(), &Press::Typed(surface::KEY)),
        ),
        (
            "Handing a list",
            then(
                then(Acting::opened(), &Press::Typed(surface::KEY)),
                &Press::Accept,
            ),
        ),
    ]
}

/// The screen in every stage, each reached the way an operator reaches it, beside the
/// stage the walk is meant to land on.
fn walks() -> Vec<(&'static str, Acting)> {
    [actions(), questions(), errands(), going(), repairs()]
        .into_iter()
        .flatten()
        .collect()
}

/// Each walk lands on the stage it is named for, and between them they reach every
/// stage there is.
#[test]
fn every_stage_is_reached() {
    let walked = walks();
    let astray: Vec<String> = walked
        .iter()
        .filter(|(meant, acting)| kind(&acting.stage) != *meant)
        .map(|(meant, acting)| format!("{meant} landed on {}", kind(&acting.stage)))
        .collect();
    let reached: BTreeSet<&str> = walked
        .iter()
        .map(|(_, acting)| kind(&acting.stage))
        .collect();
    let missed: Vec<&str> = EVERY
        .into_iter()
        .filter(|name| !reached.contains(name))
        .collect();

    assert!(astray.is_empty(), "{astray:?}");
    assert!(missed.is_empty(), "{missed:?}");
}

/// Escape backs out of every stage: to the screen with nothing open, or off the screen,
/// never staying where it was however often it is pressed.
#[test]
fn escape_backs_out_of_every_stage() {
    let trapped: Vec<&str> = walks()
        .into_iter()
        .filter_map(|(meant, mut acting)| {
            let out = (0..ESCAPES).any(|_| {
                acting.pressed(&Press::Abandon) == Wanted::Leave
                    || matches!(acting.stage, Stage::Idle)
            });
            (!out).then_some(meant)
        })
        .collect();

    assert!(
        trapped.is_empty(),
        "Escape does not back out of {trapped:?}"
    );
}

/// The rows of a pane the cursor is on.
fn under_the_cursor(acting: &Acting) -> Vec<String> {
    showing(acting)
        .lines()
        .filter(|line| line.starts_with("> "))
        .map(str::to_owned)
        .collect()
}

/// Every list marks the one row the keys are on, the mark moves with them, and coming
/// back puts it back on the row it left.
#[test]
fn every_list_marks_the_row_the_keys_are_on() {
    let unmarked: Vec<String> = walks()
        .into_iter()
        .filter(|(meant, _)| LISTS.contains(meant))
        .filter_map(|(meant, mut acting)| {
            let first = under_the_cursor(&acting);
            acting.pressed(&Press::Forward);
            let moved = under_the_cursor(&acting);
            acting.pressed(&Press::Back);
            let back = under_the_cursor(&acting);
            (first.len() != 1 || moved.len() != 1 || moved == first || back != first)
                .then(|| format!("{meant}: {first:?} then {moved:?} then {back:?}"))
        })
        .collect();

    assert!(unmarked.is_empty(), "{unmarked:?}");
}
