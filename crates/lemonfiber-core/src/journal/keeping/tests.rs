use super::{Held, RUNS_KEPT, horizon, kept, runs};
use crate::instant::Instant;
use crate::journal::{Change, Kind};

/// One change of one run, stamped so that a stamp is a run.
fn change(at: u64, key: &str) -> Change {
    Change {
        at: Instant::from_seconds(at),
        operation: "apply".to_owned(),
        target: ".env".to_owned(),
        kind: Kind::Set {
            key: key.to_owned(),
            previous: None,
            current: "1".to_owned(),
        },
    }
}

/// A record of `many` runs, two changes each, oldest first.
fn record(many: usize) -> Vec<Change> {
    (0_u64..)
        .take(many)
        .flat_map(|at| [change(at, "PUID"), change(at, "PGID")])
        .collect()
}

#[test]
fn a_record_inside_the_bound_is_left_whole_and_says_so() {
    let held = record(3);
    assert_eq!(kept(&held, None).len(), held.len(), "nothing was dropped");
    assert_eq!(runs(&held), 3, "three runs, not six changes");
    let said = horizon(&held);
    assert!(
        said.contains("holds 3 of them") && said.contains("nothing has been dropped"),
        "the horizon says the record is whole: {said}"
    );
}

#[test]
fn a_record_past_the_bound_keeps_the_newest_runs_and_drops_the_oldest() {
    let held = record(RUNS_KEPT + 5);
    let left: Vec<Change> = kept(&held, None).into_iter().cloned().collect();
    let left = left.as_slice();

    assert_eq!(runs(left), RUNS_KEPT, "the bound is what is left");
    assert_eq!(
        left.len(),
        RUNS_KEPT * 2,
        "and every run left is whole, both of its changes"
    );
    assert_eq!(
        left.first().map(|change| change.at),
        Some(Instant::from_seconds(5)),
        "the five oldest runs went, newest kept"
    );
    assert!(
        horizon(left).contains("anything older has been dropped"),
        "and the horizon stops promising the whole record"
    );
}

#[test]
fn an_empty_record_still_has_a_horizon() {
    assert!(kept(&[], None).is_empty(), "nothing to keep");
    assert!(
        horizon(&[]).contains("holds 0 of them"),
        "and a machine that has changed nothing says so"
    );
}

/// Two changes of the update of `plugin` at `at`.
fn update(at: u64, plugin: &str) -> [Change; 2] {
    let updated = Change {
        operation: format!("plugin:{plugin}"),
        target: plugin.to_owned(),
        kind: Kind::Updated {
            previous: "1".to_owned(),
            current: "2".to_owned(),
        },
        ..change(at, "PUID")
    };
    let made = Change {
        kind: Kind::Made {
            path: "/made".to_owned(),
        },
        ..updated.clone()
    };
    [made, updated]
}

/// The bound leaves out the whole run of the last update of each plugin installed while its
/// days last, and nothing else.
#[test]
fn the_last_update_of_a_plugin_outlasts_the_bound_for_its_days() {
    let updates = [(0, "kiosk"), (1, "kiosk"), (2, "gone")];
    let mut held: Vec<Change> = updates
        .iter()
        .flat_map(|(at, plugin)| update(*at, plugin))
        .collect();
    held.extend((10_u64..).take(RUNS_KEPT).map(|at| change(at, "PUID")));
    let left = |days: u32, installed: Option<&str>, held: &[Change]| -> Vec<Change> {
        let installed = installed.map(|one| [one.to_owned()].into());
        let undoable = Held { days, installed };
        kept(held, Some(&undoable)).into_iter().cloned().collect()
    };
    let older = |left: &[Change]| -> Vec<(u64, String)> {
        let older = left.iter().filter(|change| change.at.seconds() < 10);
        older
            .map(|one| (one.at.seconds(), one.target.clone()))
            .collect()
    };
    let kiosk = vec![(1, "kiosk".to_owned()), (1, "kiosk".to_owned())];

    let still = left(3, Some("kiosk"), &held);
    assert_eq!(older(&still), kiosk);
    assert_eq!(runs(&still), RUNS_KEPT + 1);
    assert!(horizon(&still).contains("each older update of a plugin that can still be undone"));
    assert_eq!(older(&left(3, None, &held)).len(), 4);
    assert!(older(&left(0, Some("kiosk"), &held)).is_empty());

    held.push(change(1 + 3 * crate::instant::DAY, "PGID"));
    assert!(older(&left(3, Some("kiosk"), &held)).is_empty());
}

/// However often each plugin was updated, the record grows past its bound by one run of each
/// one installed, and by none of a plugin that is not.
#[test]
fn the_record_grows_by_one_run_of_each_plugin_installed_and_no_more() {
    let plugins = ["kiosk", "navidrome", "gone"];
    let mut held: Vec<Change> = (0_u64..15)
        .zip(plugins.iter().cycle())
        .flat_map(|(at, plugin)| update(at, plugin))
        .collect();
    let mut installed = std::collections::BTreeSet::new();
    installed.extend(plugins.iter().take(2).map(|&one| one.to_owned()));
    let undoable = Held {
        days: 3650,
        installed: Some(installed),
    };
    for at in (20_u64..).take(RUNS_KEPT * 2) {
        held.push(change(at, "PUID"));
        held = kept(&held, Some(&undoable)).into_iter().cloned().collect();
    }

    assert_eq!(runs(&held), RUNS_KEPT + 2);
    let updates: Vec<(u64, &str)> = held
        .iter()
        .filter(|one| matches!(one.kind, Kind::Updated { .. }))
        .map(|one| (one.at.seconds(), one.target.as_str()))
        .collect();
    assert_eq!(updates, [(12, "kiosk"), (13, "navidrome")]);
}
