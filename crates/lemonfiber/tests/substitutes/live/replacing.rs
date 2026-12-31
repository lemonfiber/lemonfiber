//! A secret lemonfiber minted for a service replaced live: counted as replaced only where the
//! service takes the new one, put back where it does not, and settled by the next start and
//! seed where the run that replaced it was cut off.

use std::time::Duration;

use super::core::{strings_under, Core};
use super::starting::runs_trackarr;
use super::{step, waited};

/// Where a rotation's outcome is named in what is answered.
const SETTLED: &str = "/data/rotated/settled/settled";

/// Where what a rotation's outcome says is.
const DETAIL: &str = "/data/rotated/settled/detail";

/// How long a run may take to hold a new value.
const HELD_WITHIN: Duration = Duration::from_secs(120);

/// How often the store is looked at while a run is under way.
const GLANCING: Duration = Duration::from_millis(5);

/// A secret, and what becomes of a new one.
struct Replacing {
    /// The name it is replaced by.
    credential: String,
    /// Whether the service reads it at every start, and not only when it is first set up.
    is_taken: bool,
}

/// Every secret replaced in an arm that runs `curator` with `forms`: the curator's own key,
/// and the password of Trackarr's database where the forms run it.
fn replaced_with(curator: &str, forms: &[&str]) -> Vec<Replacing> {
    let key = if curator == "bindery" {
        "api-key"
    } else {
        "upstream-key"
    };
    let mut every = vec![Replacing {
        credential: format!("{curator}:{key}"),
        is_taken: curator != "bindery",
    }];
    if runs_trackarr(forms) {
        every.push(Replacing {
            credential: "trackarr:db-password".to_owned(),
            is_taken: false,
        });
    }
    every
}

/// Each secret [`replaced_with`] names replaced twice in the stack `core` runs with `forms`,
/// the second time cut off once the store holds the new value; after each, what is in force
/// works.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn settled(core: &Core, curator: &str, forms: &[&str]) {
    for one in replaced_with(curator, forms) {
        let ran = core.run(&["credentials", "--rotate", &one.credential], "");
        let said = |at: &str| {
            ran.said
                .pointer(at)
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        if one.is_taken {
            assert_eq!(said(SETTLED), "replaced", "{}", ran.printed);
        } else {
            assert_eq!(said(SETTLED), "refused", "{}", ran.printed);
            assert!(
                said(DETAIL).contains("takes it. Nothing was replaced."),
                "{}",
                ran.printed
            );
        }
        works(core, curator);
        cut_off(core, &one, forms);
        works(core, curator);
    }
}

/// `one` replaced by a run killed once the store holds the new value and before it says it is
/// written everywhere, then settled by a start and a seed.
fn cut_off(core: &Core, one: &Replacing, forms: &[&str]) {
    let running = core.kept_running(&["credentials", "--rotate", &one.credential]);
    assert!(running.is_ok(), "{:?}", running.err());
    let until = std::time::Instant::now() + HELD_WITHIN;
    while !marked(core, "unwritten") && std::time::Instant::now() < until {
        std::thread::sleep(GLANCING);
    }
    drop(running);
    assert!(
        marked(core, "unwritten"),
        "the run of {} was over before it was cut off",
        one.credential
    );

    let mut up = vec!["up"];
    up.extend(forms);
    step(&core.approved_installs(&up), "up after the cut");
    let mut seeded = core.run(&["seed"], "");
    assert!(
        waited(HELD_WITHIN, || {
            if marked(core, "unwritten") || marked(core, "unproven") {
                seeded = core.run(&["seed"], "");
            }
            !marked(core, "unwritten") && !marked(core, "unproven")
        }),
        "a seed did not settle {}:\n{}",
        one.credential,
        seeded.printed
    );
}

/// Whether a secret in the store of `core` carries the mark `named`.
fn marked(core: &Core, named: &str) -> bool {
    std::fs::read_to_string(core.paths().secrets())
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|store| store.get("held").cloned())
        .and_then(|held| held.as_object().cloned())
        .is_some_and(|held| held.values().any(|one| one.get(named).is_some()))
}

/// The stack of `core` seeded with nothing failing, and the adapter of `curator` proved.
fn works(core: &Core, curator: &str) {
    let seeded = core.run(&["seed"], "");
    step(&seeded, "seed after a replacement");
    assert!(
        !strings_under(&seeded.said, "state")
            .iter()
            .any(|state| state == "failed"),
        "{}",
        seeded.printed
    );
    step(
        &core.agreed(&["plugin", "prove", curator]),
        "the curator after a replacement",
    );
}
