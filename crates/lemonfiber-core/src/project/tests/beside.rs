//! A service declared `with` another of its plugin, held back wherever that one is, with
//! the joined siblings only held services name.

use super::{carried, entry, project, sequence};
use crate::model::{Waiting, Wanted};
use crate::plugin::Installed;
use crate::test_support::{a_mark, a_placed, an_installed};

/// A plugin whose adapter speaks a contract, the proof that it speaks it asked and not held
/// where `owed`; a tracker declared `with` the adapter, joining a database only it names and a
/// cache the application names too; and the application, held back by nothing.
fn tracklog(owed: bool) -> Installed {
    let mut adapter = a_placed("tracklog-adapter", &[], Some(18080));
    adapter.speaks = vec!["network.egress-guard@1".to_owned()];
    let mut app = a_placed("tracklog", &[], Some(3000));
    app.fields.joins = vec!["tracklog-cache".to_owned()];
    let mut tracker = a_placed("tracklog-tracker", &[], Some(3001));
    tracker.fields.with = Some("tracklog-adapter".to_owned());
    tracker.fields.joins = vec!["tracklog-db".to_owned(), "tracklog-cache".to_owned()];
    let mut one = an_installed(
        "tracklog",
        vec![
            app,
            adapter,
            tracker,
            a_placed("tracklog-db", &[], None),
            a_placed("tracklog-cache", &[], None),
        ],
    );
    if owed {
        one.owed = vec![crate::plugin::speaking("tracklog-adapter").proof];
        one.marked = vec![a_mark("tracklog-adapter")];
    }
    one
}

/// The profiles `id` is written under in the project `installed` comes to.
fn profiles(installed: &Installed, id: &str) -> Vec<String> {
    sequence(
        &entry(&project(&carried(), std::slice::from_ref(installed)), id),
        "profiles",
    )
}

#[test]
fn a_service_declared_with_another_is_held_back_with_it_and_so_is_a_sibling_only_it_joins() {
    let waiting = crate::project::WAITING.to_owned();
    let owed = tracklog(true);
    for held in ["tracklog-adapter", "tracklog-tracker", "tracklog-db"] {
        assert!(profiles(&owed, held).contains(&waiting), "{held}");
    }
    for running in ["tracklog", "tracklog-cache"] {
        assert!(!profiles(&owed, running).contains(&waiting), "{running}");
    }
    let paid = tracklog(false);
    for id in [
        "tracklog",
        "tracklog-adapter",
        "tracklog-tracker",
        "tracklog-db",
        "tracklog-cache",
    ] {
        assert!(!profiles(&paid, id).contains(&waiting), "{id}");
    }
}

#[test]
fn each_service_held_back_beside_another_waits_for_the_one_it_runs_beside() {
    let installed = [tracklog(false)];
    let held = |service: &str| Waiting {
        service: service.to_owned(),
        wants: Vec::new(),
    };
    let beside = |service: &str, of: &str| Waiting {
        service: service.to_owned(),
        wants: vec![Wanted::Beside {
            service: of.to_owned(),
        }],
    };
    let topology = crate::topology::Topology::default();
    let mut found =
        crate::settings::waiting::through(vec![held("tracklog-adapter")], &topology, &installed);
    found.sort_by(|one, other| one.service.cmp(&other.service));
    assert_eq!(
        found,
        vec![
            held("tracklog-adapter"),
            beside("tracklog-db", "tracklog-tracker"),
            beside("tracklog-tracker", "tracklog-adapter"),
        ]
    );
    let mut both = crate::settings::waiting::through(
        vec![held("tracklog-tracker"), held("tracklog")],
        &topology,
        &installed,
    );
    both.sort_by(|one, other| one.service.cmp(&other.service));
    assert_eq!(
        both,
        vec![
            held("tracklog"),
            beside("tracklog-cache", "tracklog"),
            beside("tracklog-db", "tracklog-tracker"),
            held("tracklog-tracker"),
        ]
    );
}
