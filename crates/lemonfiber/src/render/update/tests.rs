use super::{asking, back, size, update};
use lemonfiber_core::migration::version::Jump;
use lemonfiber_core::model::StackEdit;
use lemonfiber_core::space::Room;
use lemonfiber_core::update::run::Report;
use lemonfiber_core::update::{Applied, Change, Ending, Reversal};

/// One step, from `current` onto `target`.
fn change(jump: Jump, refused: bool) -> Change {
    Change {
        service: "sonarr".to_owned(),
        current: "4.0.15".to_owned(),
        target: "5.0.0".to_owned(),
        jump,
        irreversible: !refused,
        refused,
        because: "it migrates its state on first start".to_owned(),
    }
}

/// A report carrying `changes` and `applied`, agreed to or not.
fn report(changes: Vec<Change>, applied: Vec<Applied>, confirmed: bool) -> Report {
    Report {
        rehearsed: false,
        state: lemonfiber_core::update::state(&changes, &applied),
        changes,
        in_flight: Vec::new(),
        interrupted: Vec::new(),
        interrupts: Vec::new(),
        missed: lemonfiber_core::update::run::Missed::default(),
        backs_up: false,
        confirmed,
        backup: confirmed.then(|| "/tmp/one.tar.gz".to_owned()),
        stack_edits: Vec::new(),
        applied,
        halted: None,
        held: Vec::new(),
        stayed_down: Vec::new(),
        left_stopped: Vec::new(),
        changelog: crate::render::fixtures::notes("0.4.0"),
        offer: String::new(),
        unvetted: None,
        moved: Vec::new(),
        moves: Vec::new(),
        guards: Vec::new(),
        unsettled: Vec::new(),
        barring: lemonfiber_core::update::run::Barring::default(),
        pulled_into: None,
        first: lemonfiber_core::model::FirstStart::default(),
    }
}

/// Driven through the whole funnel rather than through this module's own
/// entry, so the outcome the core hands over is proved to reach these lines
/// rather than only to have a rendering somewhere.
#[test]
fn a_stack_on_every_pin_is_told_once_and_asked_nothing() {
    let outcome = lemonfiber_core::app::Outcome::from(report(Vec::new(), Vec::new(), false));
    let said = crate::render::shaped(&outcome).text();
    assert!(said.contains("Every service is on the version"), "{said}");
    assert!(!said.contains("--confirm"), "{said}");
}

#[test]
fn an_available_update_names_both_versions_and_how_to_take_it() {
    let said = update(&report(vec![change(Jump::Minor, false)], Vec::new(), false)).text();
    assert!(said.contains("4.0.15 to 5.0.0"), "{said}");
    assert!(said.contains("lemonfiber update stack --confirm"), "{said}");
}

#[test]
fn a_first_number_change_is_called_out_rather_than_left_to_the_numbers() {
    let major = update(&report(vec![change(Jump::Major, false)], Vec::new(), false)).text();
    let minor = update(&report(vec![change(Jump::Minor, false)], Vec::new(), false)).text();
    assert!(major.contains("A first-number change"), "{major}");
    assert!(!minor.contains("A first-number change"), "{minor}");
}

#[test]
fn a_step_lemonfiber_will_not_take_says_so_instead_of_warning_about_it() {
    let said = update(&report(vec![change(Jump::Patch, true)], Vec::new(), false)).text();
    assert!(said.contains("Refused:"), "{said}");
}

#[test]
fn each_size_of_step_has_a_word_of_its_own() {
    assert_eq!(size(Jump::Major), "major");
    assert_eq!(size(Jump::Minor), "minor");
    assert_eq!(size(Jump::Patch), "patch");
    assert_eq!(size(Jump::Untellable), "size unknown");
}

#[test]
fn a_run_says_where_the_backup_went_and_what_each_service_came_to() {
    let taken = change(Jump::Minor, false);
    let applied = vec![
        Applied::ended(
            &taken,
            Ending::NotStarted,
            Some("it did not start".to_owned()),
        ),
        Applied::ended(&taken, Ending::NotReached, None),
    ];
    let mut carried = report(vec![taken], applied, true);
    carried.halted = Some("sonarr did not come back".to_owned());
    carried.stack_edits = vec![StackEdit {
        path: "compose.generated.yml".to_owned(),
        diff: "-yours".to_owned(),
    }];
    let said = update(&carried).text();
    assert!(said.contains("Backed up to /tmp/one.tar.gz"), "{said}");
    assert!(said.contains("started and did not come back"), "{said}");
    assert!(said.contains("not reached"), "{said}");
    assert!(said.contains("sonarr did not come back"), "{said}");
    assert!(said.contains("compose.generated.yml is yours"), "{said}");
}

#[test]
fn a_run_that_halted_and_left_a_part_unclaimed_says_both() {
    let taken = change(Jump::Minor, false);
    let mut carried = report(vec![taken], Vec::new(), true);
    carried.halted = Some("sonarr did not come back".to_owned());
    carried.first.unclaimed = vec![lemonfiber_core::model::Unclaimed {
        service: "trackarr".to_owned(),
        adapter: Some("trackarr-adapter".to_owned()),
        why: "trackarr was claimed and answers that anybody may still take it".to_owned(),
    }];
    let said = update(&carried).text();
    assert!(said.contains("sonarr did not come back"), "{said}");
    assert!(said.contains("trackarr"), "{said}");
    assert!(said.contains("anybody may still take it"), "{said}");
}

#[test]
fn a_run_where_everything_moved_says_so_in_its_first_line() {
    let taken = change(Jump::Patch, false);
    let applied = vec![Applied::ended(&taken, Ending::Updated, None)];
    let said = update(&report(vec![taken], applied, true)).text();
    assert!(said.starts_with("Updated:"), "{said}");
}

#[test]
fn a_run_that_moved_some_of_them_is_told_apart_from_one_that_moved_none() {
    let taken = change(Jump::Patch, false);
    let some = vec![
        Applied::ended(&taken, Ending::Updated, None),
        Applied::ended(&taken, Ending::NotReached, None),
    ];
    let partly = update(&report(vec![taken.clone()], some, true)).text();
    let none = update(&report(
        vec![taken.clone()],
        vec![Applied::ended(&taken, Ending::NotFetched, None)],
        true,
    ))
    .text();
    assert!(partly.starts_with("Partly updated"), "{partly}");
    assert!(none.starts_with("Nothing was updated"), "{none}");
}

#[test]
fn what_is_still_coming_down_is_named_with_the_way_to_let_it_finish() {
    let mut waiting = report(vec![change(Jump::Patch, false)], Vec::new(), false);
    waiting.in_flight = vec!["Ubuntu.iso (94%)".to_owned()];
    let said = update(&waiting).text();
    assert!(said.contains("Ubuntu.iso (94%)"), "{said}");
    assert!(said.contains("--confirm --wait"), "{said}");
    assert!(said.contains("--confirm --interrupt"), "{said}");
}

/// A run that interrupted downloads names each, and no way to let one finish that is over.
#[test]
fn what_a_run_interrupted_is_named_after_it() {
    let taken = change(Jump::Patch, false);
    let applied = vec![Applied::ended(&taken, Ending::Updated, None)];
    let mut run = report(vec![taken], applied, true);
    run.interrupted = vec!["Ubuntu.iso (94%)".to_owned()];
    let said = update(&run).text();
    assert!(said.contains("Interrupted, and not certain"), "{said}");
    assert!(said.contains("Ubuntu.iso (94%)"), "{said}");
    assert!(!said.contains("--wait"), "{said}");
}

#[test]
fn the_way_back_is_the_one_that_can_work_for_how_the_service_ended() {
    assert!(back(Reversal::Rollback).contains("starting it again"));
    assert!(back(Reversal::Restore).contains("lemonfiber restore"));
}

/// A move in place on offer is shown with every service on its pin, with how to take it,
/// and the reading put before the question at a terminal leaves that command out.
#[test]
fn a_move_in_place_is_shown_on_every_pin_and_asked_without_the_command() {
    let mut on_offer = report(Vec::new(), Vec::new(), false);
    on_offer.moves = vec![lemonfiber_core::app::plugins::MoveOffered {
        plugin: "jellyfin".to_owned(),
        service: "jellyfin".to_owned(),
        interrupts: Vec::new(),
        configured_by: None,
        from: None,
        shipped_in: None,
        withdrawn: None,
        changes: Vec::new(),
        taking: Vec::new(),
        reaching: Vec::new(),
        approvals: Vec::new(),
    }];

    let told = update(&on_offer).text();
    let asked = asking(&on_offer).text();

    assert!(told.contains("Every service is on the version"), "{told}");
    assert!(told.contains("runs jellyfin as a plugin"), "{told}");
    assert!(told.contains("lemonfiber update stack --confirm"), "{told}");
    assert!(asked.contains("runs jellyfin as a plugin"), "{asked}");
    assert!(!asked.contains("--confirm"), "{asked}");
}

#[test]
fn a_run_whose_engine_store_was_not_measured_says_so() {
    let taken = change(Jump::Patch, false);
    let applied = vec![Applied::ended(&taken, Ending::Updated, None)];
    let mut carried = report(vec![taken], applied, true);
    carried.pulled_into = Some(Room::Unverified {
        reason: "the container engine keeps its images inside a virtual machine".to_owned(),
    });
    let said = update(&carried).text();
    assert!(
        said.contains("not checked before they were fetched: the container engine keeps"),
        "{said}"
    );
}

#[test]
fn a_run_that_moved_nothing_held_back_names_each_and_says_its_first_start_takes_it() {
    let mut held = report(vec![change(Jump::Minor, false)], Vec::new(), true);
    held.held = vec!["sonarr".to_owned()];
    let said = update(&held).text();
    assert!(
        said.contains("Not moved, as each is held back: sonarr."),
        "{said}"
    );
    assert!(said.contains("its first start"), "{said}");
}

#[test]
fn a_service_stopped_for_the_backup_and_held_back_is_named_with_why() {
    let mut run = report(vec![change(Jump::Minor, false)], Vec::new(), true);
    assert!(!update(&run).text().contains("not started again"));
    run.stayed_down = vec![lemonfiber_core::model::Unran {
        service: "gluetun".to_owned(),
        because: "gluetun waits for a key".to_owned(),
    }];

    let said = update(&run).text();

    assert!(
        said.contains("Stopped for the backup and not started again")
            && said.contains("  gluetun waits for a key"),
        "{said}"
    );
}

/// A stack on every pin with a plugin still at an earlier release's copy does not say that
/// everything is up to date.
#[test]
fn a_plugin_that_is_behind_is_never_shown_as_up_to_date() {
    let mut behind = report(Vec::new(), Vec::new(), false);
    behind.moves = vec![lemonfiber_core::app::plugins::MoveOffered {
        plugin: "seerr".to_owned(),
        service: "seerr".to_owned(),
        interrupts: Vec::new(),
        configured_by: None,
        from: Some("0.19.2".to_owned()),
        shipped_in: None,
        withdrawn: None,
        changes: Vec::new(),
        taking: Vec::new(),
        reaching: Vec::new(),
        approvals: vec!["render@seerr".to_owned()],
    }];

    behind.state = lemonfiber_core::update::State::UpdatesAvailable;
    behind.in_flight = vec!["Ubuntu.iso (94%)".to_owned()];

    let told = update(&behind).text();

    assert!(told.contains("Ubuntu.iso (94%)"), "{told}");
    assert!(
        told.contains("what is installed from an earlier release is not"),
        "{told}"
    );
    assert!(told.contains("seerr is installed at 0.19.2"), "{told}");
    assert!(
        told.contains("lemonfiber update stack --confirm --approve render@seerr"),
        "{told}"
    );
}

/// What an update started only to prove it is said to be stopped again, with what starts it.
#[test]
fn a_service_stopped_again_after_the_update_is_said_with_what_starts_it() {
    let mut run = report(Vec::new(), Vec::new(), true);
    run.backup = Some("one.tar.gz".to_owned());
    run.moves = vec![lemonfiber_core::app::plugins::MoveOffered {
        plugin: "seerr".to_owned(),
        service: "seerr".to_owned(),
        interrupts: Vec::new(),
        configured_by: None,
        from: Some("0.19.2".to_owned()),
        shipped_in: None,
        withdrawn: None,
        changes: Vec::new(),
        taking: Vec::new(),
        reaching: Vec::new(),
        approvals: Vec::new(),
    }];
    run.left_stopped = vec!["sonarr".to_owned(), "seerr".to_owned()];

    let told = update(&run).text();

    assert!(
        told.contains("did not run before the update: sonarr, seerr"),
        "{told}"
    );
    assert!(told.contains("lemonfiber up"), "{told}");
}

/// What stops is named before the yes, with why, and that nothing answers at the household's
/// names while their proxy is stopped; a run that is done does not say it again.
#[test]
fn what_an_update_stops_is_named_before_it_is_agreed_to() {
    let mut read = report(vec![change(Jump::Minor, false)], Vec::new(), false);
    assert!(!update(&read).text().contains("stops"));
    read.interrupts = vec!["caddy".to_owned(), "sonarr".to_owned()];
    read.backs_up = true;

    let said = update(&read).text();
    assert!(
        said.contains("Everything running stops while the backup is made"),
        "{said}"
    );
    assert!(said.contains("caddy, sonarr"), "{said}");
    assert!(!said.contains("nothing answers"), "{said}");

    assert!(!said.contains("Nobody can watch"), "{said}");

    read.missed = lemonfiber_core::update::run::Missed {
        proxy: Some("caddy".to_owned()),
        watching: Some("jellyfin".to_owned()),
    };
    let said = asking(&read).text();
    assert!(
        said.contains("While caddy is stopped, nothing answers at the names your household opens."),
        "{said}"
    );
    assert!(
        said.contains("Nobody can watch while jellyfin is stopped: a minute or two"),
        "{said}"
    );

    read.confirmed = true;
    let said = update(&read).text();
    assert!(!said.contains("Everything running stops"), "{said}");
}

/// Moves in place alone make no backup, and are not said to stop everything.
#[test]
fn an_update_that_makes_no_backup_names_only_what_it_takes_the_place_of() {
    let mut read = report(Vec::new(), Vec::new(), false);
    read.interrupts = vec!["sonarr".to_owned()];

    let said = update(&read).text();

    assert!(said.contains("Taking them stops these"), "{said}");
    assert!(!said.contains("backup"), "{said}");
}

/// An update something stands in the way of says that alone, and none of what it would do.
#[test]
fn an_update_something_stands_in_the_way_of_says_only_that() {
    let mut read = report(vec![change(Jump::Minor, false)], Vec::new(), false);
    read.barring.in_the_way = vec![lemonfiber_core::model::InTheWay {
        plugin: "komga".to_owned(),
        service: "komga".to_owned(),
        name: "Komga".to_owned(),
        found: Some("10.11.11".to_owned()),
        unknown: None,
        oldest: "12".to_owned(),
        directory: "/srv/stack/config/komga".to_owned(),
        keeping: None,
        lost: "its accounts are lost.".to_owned(),
        kept: "Your files are not touched.".to_owned(),
        steps: Vec::new(),
    }];

    let said = update(&read).text();

    assert!(
        said.contains("the new Komga takes data from 12 on"),
        "{said}"
    );
    assert!(!said.contains("4.0.15"), "{said}");
}
