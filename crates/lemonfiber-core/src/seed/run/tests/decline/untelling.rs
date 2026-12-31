//! What a seed says of a decline service that speaks its contract at a minor too low to be
//! told something.

use super::*;

/// What is said of a decline service declaring `spoken`.
fn said_of(tag: &str, spoken: &str) -> Option<(String, String)> {
    let mut speaking = a_contracted_decline();
    for placed in &mut speaking.services {
        placed.speaks = vec![spoken.to_owned()];
    }
    let project = lemonfiber_fixtures::scratch::Scratch::new(tag);
    let installed: Vec<_> = media::moved().into_iter().chain([speaking]).collect();
    let trusted = super::super::beside_the_bundle(&DECLINE_TRUSTED);
    let fillers = super::super::fillers_trusting(stack(true), &installed, &project, &trusted);
    let filling = fillers.filling(lemonfiber_contract::capabilities::invite::decline::CAPABILITY);
    let Some((filler, _)) = filling else {
        unreachable!("the plugin fills it")
    };
    super::super::super::decline::untold(filler)
}

#[test]
fn a_service_too_old_to_be_told_something_is_said_with_what_brings_it_along() {
    for (tag, spoken, what) in [
        (
            "untold-links",
            "invite.decline@1",
            "which media server it acts on",
        ),
        (
            "untold-locks",
            "invite.decline@1.1",
            "whose locks it may take over",
        ),
    ] {
        let said = said_of(tag, spoken);
        assert!(
            said.as_ref().is_some_and(|(breakage, remedy)| {
                breakage.contains(what) && remedy.contains("lemonfiber plugin update ")
            }),
            "{said:?}"
        );
    }
    assert_eq!(said_of("untold-nothing", "invite.decline@1.2"), None);
}
