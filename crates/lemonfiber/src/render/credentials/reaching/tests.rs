use lemonfiber_core::credential::{CoreReached, Given, Granted, Revoked};
use lemonfiber_core::instant::Instant;
use lemonfiber_core::plugin::Grant;
use lemonfiber_core::seed::{State, Wiring};

use super::{connected, giving, listed, revoking};

/// The grant letting `service` of the plugin `charts` draw the core's numbers, approved or not.
fn grant(service: &str, approved: bool) -> Granted {
    let grant = Grant::of_the_core(service, "metrics.render");
    if approved {
        Granted::of(
            "charts",
            &Grant {
                at: Some(Instant::from_seconds(1)),
                ..grant
            },
        )
    } else {
        Granted::waiting("charts", &grant)
    }
}

fn both() -> Vec<String> {
    vec!["charts".to_owned(), "charts-adapter".to_owned()]
}

fn given(given: bool) -> Given {
    Given {
        grant: grant("charts", given),
        restarts: both(),
        given,
        unrestarted: None,
        agreement: "an-offer".to_owned(),
        core: None,
    }
}

fn revoked(ended: bool) -> Revoked {
    Revoked {
        grant: grant("charts", true),
        restarts: both(),
        ended,
        unrestarted: None,
        agreement: "an-offer".to_owned(),
        held: false,
        rotate: None,
    }
}

#[test]
fn each_service_let_through_or_waiting_is_listed_with_the_command_that_changes_it() {
    let text = listed(&[grant("charts", true), grant("charts-adapter", false)]).text();

    assert!(text.contains("charts of the plugin charts, to "), "{text}");
    assert!(
        text.contains("lemonfiber credentials revoke charts core stops it"),
        "{text}"
    );
    assert!(
        text.contains("not let through; lemonfiber credentials grant charts core lets it"),
        "{text}"
    );
    assert!(listed(&[]).text().is_empty());
}

#[test]
fn a_grants_reading_says_what_it_opens_what_stays_closed_and_how_it_is_answered() {
    let text = giving(&given(false), false).text();
    for said in [
        "This lets charts, charts-adapter of charts reach lemonfiber",
        "keeps it off the internet, your network and this",
        "Everything else stays closed",
        "Nothing is let through yet",
        "--offer an-offer",
    ] {
        assert!(text.contains(said), "{said}: {text}");
    }
    let rehearsed = giving(&given(false), true).text();
    assert!(rehearsed.contains("without --dry-run"), "{rehearsed}");
}

#[test]
fn a_grant_given_says_what_was_let_through_and_what_is_still_owed() {
    let text = giving(
        &Given {
            unrestarted: Some("the engine is away".to_owned()),
            core: Some(CoreReached {
                closed: Some("no port is drawn".to_owned()),
                wirings: Vec::new(),
                owed: Some("charts gets nothing from here on".to_owned()),
            }),
            ..given(true)
        },
        false,
    )
    .text();
    for said in [
        "may reach lemonfiber, and nothing else of this machine",
        "the engine is away; lemonfiber up finishes it",
        "stays closed to lemonfiber for now: no port is drawn",
        "charts gets nothing from here on",
    ] {
        assert!(text.contains(said), "{said}: {text}");
    }
    assert!(!text.contains("--offer"), "{text}");
}

#[test]
fn a_revoke_says_that_the_keys_stop_and_whether_each_fence_closed() {
    let read = revoking(&revoked(false), false).text();
    assert!(
        read.contains("the keys lemonfiber made") && read.contains("--offer an-offer"),
        "{read}"
    );
    assert!(read.contains("draw its numbers"), "{read}");
    let ended = revoking(&revoked(true), false).text();
    assert!(ended.contains("Each fence is closed again"), "{ended}");
    let unread = revoking(
        &Revoked {
            unrestarted: Some("what runs could not be read".to_owned()),
            ..revoked(true)
        },
        false,
    )
    .text();
    assert!(
        unread.contains("may still be open: what runs could not be read; lemonfiber up closes it")
            && !unread.contains("closed again"),
        "{unread}"
    );
}

#[test]
fn a_service_told_what_happened_stops_being_told_and_not_drawing() {
    let mut one = revoked(false);
    one.grant.serves = "media.serve".to_owned();
    let text = revoking(&one, false).text();
    assert!(text.contains("be told what happened through it"), "{text}");
}

#[test]
fn what_connecting_came_to_names_each_connection() {
    let text = connected(
        &CoreReached {
            closed: None,
            wirings: vec![Wiring::settled(
                "The metrics renderer's dashboards".to_owned(),
                State::Wired,
            )],
            owed: None,
        },
        "",
    )
    .text();
    assert!(text.contains("The metrics renderer's dashboards"), "{text}");
    assert!(!text.contains("stays closed"), "{text}");
}
