use super::super::refused::withdrawn_since;
use super::{again, ended, is_withdrawn, leaving, moved, sentence, stopping};
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::plugin::{Asking, Grant, Installed};
use crate::test_support::{a_context, a_placed, an_installed};
use crate::wiring::Chosen;

/// A grant of `credential`, of the service of the same name.
fn grant(credential: &str) -> Grant {
    Grant {
        credential: credential.to_owned(),
        owner: crate::plugin::Owner::Service(credential.to_owned()),
        serves: "library.curate".to_owned(),
        asks: None,
        at: None,
    }
}

/// A grant the update gave ends and one it ended comes back; one given since stays where the
/// earlier version asks for it, and one it asks that nobody gave is not given.
#[test]
fn an_undone_update_puts_its_own_grants_back_and_keeps_what_was_given_since() {
    let asked = [
        grant("kept"),
        grant("given"),
        grant("ended"),
        grant("never"),
    ];
    let held = [grant("kept"), grant("given"), grant("unasked")];

    let back = again(&asked, &held, (&[grant("given")], &[grant("ended")]));

    assert_eq!(back, vec![grant("kept"), grant("ended")]);
}

/// An update of komga, as the journal says it.
fn updated() -> Change {
    Change {
        at: Instant::from_seconds(1),
        operation: crate::plugin::owner("komga"),
        target: "komga".to_owned(),
        kind: Kind::Updated {
            previous: "1.0.0".to_owned(),
            current: "1.1.0".to_owned(),
        },
    }
}

/// What the journal says an update moved is each grant of its own run and no other's.
#[test]
fn the_grants_an_update_moved_are_those_of_its_own_run() {
    let update = updated();
    let change = |at: u64, credential: &str, given: bool| Change {
        at: Instant::from_seconds(at),
        kind: Kind::Granted {
            plugin: "komga".to_owned(),
            grant: grant(credential),
            given,
        },
        ..update.clone()
    };
    let changes = [
        update.clone(),
        change(1, "given", true),
        change(1, "ended", false),
        change(2, "later", true),
    ];

    assert_eq!(moved(&changes, &update, true), vec![grant("given")]);
    assert_eq!(moved(&changes, &update, false), vec![grant("ended")]);
}

/// A version withdrawn since its update is not put back on, and why it was is said.
#[test]
fn a_version_withdrawn_since_is_named_with_why() {
    let update = updated();
    let was = crate::test_support::an_installed("komga", Vec::new());

    let refused = withdrawn_since(&update, &was, Some("it leaks its key"));

    let said = refused.err().map(|why| why.meaning).unwrap_or_default();
    assert!(
        said.contains("komga 1.0.0 was withdrawn: it leaks its key"),
        "{said}"
    );
    assert!(said.contains("Nothing was changed"), "{said}");
    assert!(withdrawn_since(&update, &was, None).is_ok());
}

#[test]
fn a_reason_is_said_as_a_sentence() {
    assert_eq!(sentence("what runs"), "What runs");
    assert_eq!(sentence(""), "");
}

#[test]
fn a_fence_that_was_not_opened_again_is_said_with_why() {
    let said = super::super::still_closed("charts", Some("the engine is away".to_owned()));

    assert!(said.is_some_and(|one| one.target == "charts" && one.because == "the engine is away"));
    assert!(super::super::still_closed("charts", None).is_none());
}

/// A plugin of one service, both called `name`, providing `provides`.
fn brought(name: &str, provides: &[&str]) -> Installed {
    let mut one = an_installed(name, vec![a_placed(name, provides, None)]);
    one.provides = provides.iter().map(|&word| word.to_owned()).collect();
    one
}

/// Each capability only the version taken off fills is said with every service that asks for
/// it, lemonfiber and the version coming on among them where they do, and one nothing is known to ask for says so of
/// whatever does.
#[test]
fn a_capability_nothing_fills_any_more_is_said_with_what_asks_for_it() {
    let watched = lemonfiber_contract::capabilities::status::watch::CAPABILITY;
    let now = brought("shelf", &[watched, "shelf.only", "shelf.kept"]);
    let mut would = brought("shelf", &["shelf.kept"]);
    let mut readers = [brought("reader", &[]), brought("another", &[])];
    let asking = readers.iter_mut().chain([&mut would]);
    for placed in asking.flat_map(|one| &mut one.services) {
        placed.asks = vec![Asking {
            capability: watched.to_owned(),
            each: false,
            native: None,
            files: None,
            media_types: Vec::new(),
        }];
    }
    let mut stack = a_context()
        .build()
        .stack
        .manifest()
        .unwrap_or_else(|why| unreachable!("the carried stack reads: {why}"));
    stack.services.clear();
    stack.wirings.clear();

    let said = leaving((&now, &would), (&readers, &stack), &Chosen::default());

    let about = |capability: &str| {
        let mut said = said.iter();
        let one = said.find(|one| one.target == capability);
        one.map(|one| one.because.clone()).unwrap_or_default()
    };
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        about(watched).ends_with("these go without it: another, lemonfiber, reader, shelf"),
        "{said:?}"
    );
    assert!(
        about("shelf.only").contains("whatever asks for it goes without"),
        "{said:?}"
    );
}

/// An approval for the core withdrawn after the update is not given back by its undo, whichever
/// of the plugin's services it was withdrawn of; one given again since is, and what the update
/// itself moved says nothing.
#[test]
fn an_approval_for_the_core_withdrawn_since_stays_withdrawn() {
    let update = updated();
    let core = |at: u64, service: &str, given: bool| Change {
        at: Instant::from_seconds(at),
        kind: Kind::Granted {
            plugin: "komga".to_owned(),
            grant: Grant::of_the_core(service, "metrics.render"),
            given,
        },
        ..update.clone()
    };
    let credential = Change {
        at: Instant::from_seconds(4),
        kind: Kind::Granted {
            plugin: "komga".to_owned(),
            grant: grant("other"),
            given: false,
        },
        ..update.clone()
    };
    let elsewhere = Change {
        operation: crate::plugin::owner("another"),
        ..core(5, "newer", false)
    };
    let of_the_update = [
        core(1, "older", false),
        core(1, "newer", true),
        update.clone(),
    ];
    let since = |later: &[Change]| {
        let all = [&of_the_update[..], later].concat();
        is_withdrawn(&all, &update)
    };

    assert!(!since(&[]));
    assert!(!since(&[credential.clone(), elsewhere]));
    assert!(since(&[core(2, "newer", false), credential]));
    assert!(!since(&[core(2, "newer", false), core(3, "newer", true)]));

    let mut all = of_the_update.to_vec();
    let given_back = ended(&all, &update);
    assert_eq!(given_back, [Grant::of_the_core("older", "metrics.render")]);
    all.push(core(2, "newer", false));
    assert!(ended(&all, &update).is_empty());
}

/// What runs inside the network of the plugin's services, or starts again with them for any other
/// reason, is named as stopping beside them.
#[test]
fn what_starts_again_with_the_plugin_is_named_as_stopping() {
    let now = an_installed("komga", vec![a_placed("komga", &[], None)]);
    let aside = super::Aside {
        stamp: Instant::from_seconds(1),
        was: now.clone(),
        to: now.clone(),
        claimed: Vec::new(),
        credentials: std::collections::BTreeMap::new(),
        state: std::collections::BTreeMap::new(),
        withdrawn: Vec::new(),
        shut: Vec::new(),
    };
    let returning = super::Returning {
        aside: &aside,
        at: std::path::Path::new("nowhere"),
    };

    let said = stopping((&now, &returning), &["inside".to_owned()]);

    let targets: Vec<&str> = said.iter().map(|one| one.target.as_str()).collect();
    assert_eq!(targets, ["komga", "inside"]);
    assert!(said
        .last()
        .is_some_and(|one| one.because.contains("stopped and started again")));
}
