use std::collections::BTreeSet;

use super::{Named, Outside, UNWORDED};
use crate::alert::{Alert, Moment};
use crate::app::Ctx;
use crate::test_support::adapted::installed_parts;
use crate::test_support::every_alert::{kinds, naming, NAMES};
use crate::test_support::{a_context, parts_recorded};

/// The most bytes ntfy takes as a message: one of 4096 is a file beside the message on a
/// server before 2.39.0, and one over it is on every server.
const NTFY_TAKES: usize = 4095;

fn services(ids: &[&str]) -> BTreeSet<Named> {
    ids.iter().map(|id| Named::keyed(id)).collect()
}

fn told(alert: &Alert) -> String {
    Outside::of(alert, &services(&["reader"]))
        .as_str()
        .to_owned()
}

#[test]
fn every_kind_there_is_has_words_that_hold_no_name_and_fit_a_message() {
    let every = kinds();
    assert!(every.len() > 100, "{} kinds", every.len());
    for kind in every {
        for moment in [Moment::Onset, Moment::Resolved] {
            let said = told(&naming(&kind, moment));
            assert!(!said.contains(UNWORDED), "{kind} has no words of its own");
            assert!(said.len() <= NTFY_TAKES, "{kind}: {} bytes", said.len());
            let late = Outside::of(&naming(&kind, moment), &services(&["reader"]));
            let late = late.happened(1_893_456_000).as_str().len();
            assert!(late > said.len(), "{kind} sent late says when it happened");
            assert!(late <= NTFY_TAKES, "{kind} sent late: {late} bytes");
            for name in NAMES {
                assert!(!said.contains(name), "{kind} tells {name}: {said}");
            }
        }
    }
}

#[test]
fn a_kind_nobody_wrote_words_for_says_only_that_something_needs_attention() {
    let said = told(&naming("brand.new", Moment::Onset));
    assert_eq!(said, UNWORDED);
}

#[test]
fn a_service_the_stack_runs_is_named_and_how_many_are_counted() {
    let alert = Alert {
        check: "service.reader".to_owned(),
        affected: vec!["service.reader".to_owned(), "service.finder".to_owned()],
        ..naming("service.stopped", Moment::Onset)
    };
    assert_eq!(
        told(&alert),
        "reader: A service has stopped (2 at once)\n\
         What to do: Start it again (lemonfiber up)\n\
         Or: See what is failing (lemonfiber doctor)"
    );
}

#[test]
fn what_is_over_says_so_on_one_line() {
    let alert = Alert {
        check: "service.reader".to_owned(),
        ..naming("service.stopped", Moment::Resolved)
    };
    assert_eq!(told(&alert), "Over: reader: A service has stopped");
}

#[test]
fn a_check_that_only_ends_in_a_services_letters_names_no_service() {
    let alert = Alert {
        check: "service.proofreader".to_owned(),
        ..naming("service.stopped", Moment::Resolved)
    };
    assert_eq!(told(&alert), "Over: A service has stopped");
}

/// A service only an installed plugin declares is one the machine runs, so its id may be
/// told, and where that plugin is not installed nobody here declares it.
#[test]
fn a_service_an_installed_plugin_places_is_named_and_one_nothing_places_is_not() {
    let without = a_context().build();
    let shipped = Named::every(&without);
    let placed = installed_parts()
        .into_iter()
        .flat_map(|part| part.services)
        .map(|service| service.service)
        .find(|id| !shipped.contains(&Named::keyed(id)))
        .unwrap_or_default();
    assert!(!placed.is_empty(), "every part's services are the stack's");
    let with = parts_recorded(a_context().build(), "outside-placed");
    let alert = Alert {
        check: format!("service.{placed}"),
        ..naming("service.stopped", Moment::Resolved)
    };
    let said = |ctx: &Ctx| Outside::of(&alert, &Named::every(ctx)).as_str().to_owned();

    assert_eq!(
        said(&with),
        format!("Over: {placed}: A service has stopped")
    );
    assert_eq!(said(&without), "Over: A service has stopped");
}
