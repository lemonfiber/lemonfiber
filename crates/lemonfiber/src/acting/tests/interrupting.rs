//! What a stop, a restart and a switch would interrupt, named before the yes.

use super::*;

/// The screen with the act on `key` taken on the first thing it lists, and what it asked for.
fn stopping(key: char) -> (Acting, Wanted) {
    let (mut acting, _) = choosing(key, a_listing());
    let wanted = acting.pressed(&Press::Accept);
    (acting, wanted)
}

/// Each act that stops something reads what it would interrupt, takes no yes while that is
/// read, and names each download and each client that did not say above the question.
#[test]
fn each_act_that_stops_names_what_it_interrupts_before_the_yes() {
    for key in ['d', 's', 't'] {
        let (mut acting, wanted) = stopping(key);
        let Wanted::Weigh(command) = wanted else {
            unreachable!("{key} stops something, so what that interrupts is read");
        };
        assert!(showing(&acting).contains("asking the download clients"));
        assert_eq!(acting.pressed(&Press::Typed('y')), Wanted::Nothing);
        assert!(showing(&acting).contains("asking the download clients"));

        acting.came_to(Ok(Outcome::InFlight(coming_down())));

        let said = showing(&acting);
        assert!(said.contains("Some.Release"), "{key}: {said}");
        assert!(said.contains("sabnzbd did not answer"), "{key}: {said}");
        assert_eq!(acting.pressed(&Press::Forward), Wanted::Nothing);
        assert_eq!(
            acting.pressed(&Press::Typed('y')),
            Wanted::Carry(command),
            "{key}"
        );
    }
}

/// Where nothing is coming down the question is put on its own, and an act that stops nothing
/// asks no client.
#[test]
fn an_act_that_interrupts_nothing_is_asked_about_on_its_own() {
    let (mut acting, _) = stopping('t');
    acting.came_to(Ok(Outcome::InFlight(InFlightReport::default())));
    let said = showing(&acting);

    assert!(said.contains("Restart Full stack?"), "{said}");
    assert!(!said.contains("interrupt"), "{said}");
    assert_eq!(stopping('u').1, Wanted::Nothing);
    assert_eq!(stopping('p').1, Wanted::Nothing);
}

/// Several forms stopped together are each named above what that interrupts.
#[test]
fn several_forms_are_named_above_what_stopping_them_interrupts() {
    let (mut acting, _) = choosing('t', a_listing());
    acting.pressed(&Press::Typed(' '));
    acting.pressed(&Press::Forward);
    acting.pressed(&Press::Typed(' '));
    acting.pressed(&Press::Accept);
    acting.came_to(Ok(Outcome::InFlight(coming_down())));
    let said = showing(&acting);

    for named in ["Full stack", "Lean stack", "Restart 2 forms?"] {
        assert!(said.contains(named), "{named}: {said}");
    }
}

/// Any other key leaves without stopping anything, while it is read and once it is.
#[test]
fn leaving_what_it_interrupts_stops_nothing() {
    let (mut reading, _) = stopping('d');
    assert_eq!(reading.pressed(&Press::Abandon), Wanted::Nothing);
    assert!(showing(&reading).is_empty());
    reading.came_to(Ok(Outcome::InFlight(coming_down())));
    assert!(showing(&reading).is_empty(), "nobody waits for it any more");

    let (mut read, _) = stopping('d');
    read.came_to(Ok(Outcome::InFlight(coming_down())));
    assert_eq!(read.pressed(&Press::Typed('n')), Wanted::Nothing);
    assert!(showing(&read).is_empty());
}

/// A reading that failed, or that answered something else, is said and nothing is stopped.
#[test]
fn a_reading_that_failed_is_said() {
    for answer in [
        Err(Box::new(a_failure())),
        Ok(Outcome::Version(a_version())),
    ] {
        let (mut acting, _) = stopping('t');
        acting.came_to(answer);

        assert!(!showing(&acting).contains('?'), "{}", showing(&acting));
        assert!(!showing(&acting).is_empty());
        assert_eq!(acting.pressed(&Press::Typed('y')), Wanted::Nothing);
    }
}
