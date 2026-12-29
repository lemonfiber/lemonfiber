use lemonfiber_core::credential::{CoreKey, CoreReached, Given, Granted, Opens, Renewed, Revoked};
use lemonfiber_core::instant::Instant;
use lemonfiber_core::plugin::Grant;
use lemonfiber_core::seed::{State, Wiring};

use super::{connected, giving, keyed, listed, revoking};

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

/// The key of `service` of the plugin `charts`, which opens `opens`.
fn key(service: &str, opens: Opens, renewed: Renewed) -> CoreKey {
    CoreKey {
        plugin: Some("charts".to_owned()),
        service: service.to_owned(),
        opens,
        renewed,
        revoke: "lemonfiber credentials revoke charts core".to_owned(),
    }
}

/// The key of a service nothing installed brings.
fn orphan() -> CoreKey {
    CoreKey {
        plugin: None,
        revoke: "lemonfiber credentials revoke gone core".to_owned(),
        ..key("gone", Opens::Events, Renewed::Nothing)
    }
}

/// Dropping `key` of a service no fence stands before.
fn unfenced(key: CoreKey, ended: bool) -> Revoked {
    Revoked {
        grant: None,
        keys: vec![key],
        restarts: Vec::new(),
        ..revoked(ended)
    }
}

/// Whether `said` stand in `text` in that order.
fn in_order(text: &str, said: &[&str]) -> bool {
    let mut rest = text;
    said.iter().all(|one| match rest.split_once(one) {
        Some((_, after)) => {
            rest = after;
            true
        }
        None => false,
    })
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
        grant: Some(grant("charts", true)),
        keys: vec![key(
            "charts-adapter",
            Opens::Metrics,
            Renewed::LettingThrough,
        )],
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
fn a_grant_given_says_what_was_let_through_and_what_keeps_it_closed() {
    let text = giving(
        &Given {
            unrestarted: Some("the engine is away".to_owned()),
            core: Some(CoreReached {
                closed: Some("no port is drawn".to_owned()),
                wirings: Vec::new(),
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
    ] {
        assert!(text.contains(said), "{said}: {text}");
    }
    assert!(!text.contains("--offer"), "{text}");
}

#[test]
fn a_revoke_says_that_the_keys_stop_and_whether_each_fence_closed() {
    let read = revoking(&revoked(false), false).text();
    assert!(
        read.contains("the key lemonfiber made") && read.contains("--offer an-offer"),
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
    one.keys = vec![key("charts-adapter", Opens::Events, Renewed::Seed)];
    if let Some(grant) = &mut one.grant {
        grant.serves = "media.serve".to_owned();
    }
    let text = revoking(&one, false).text();
    assert_eq!(text.matches("be told what happened through it").count(), 2);
    assert!(!text.contains("draw its numbers"), "{text}");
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
        },
        "",
    )
    .text();
    assert!(text.contains("The metrics renderer's dashboards"), "{text}");
    assert!(!text.contains("stays closed"), "{text}");
}

#[test]
fn each_key_is_listed_by_whose_it_is_what_it_opens_and_what_drops_it() {
    let text = keyed(
        &[
            key("charts-adapter", Opens::Metrics, Renewed::Seed),
            key("teller", Opens::Events, Renewed::Nothing),
            orphan(),
        ],
        None,
    )
    .text();

    for said in [
        "charts-adapter of the plugin charts, to draw the numbers lemonfiber keeps; lemonfiber \
         credentials revoke charts core drops it",
        "teller of the plugin charts, to tell lemonfiber what happened, and you declared it \
         unmanaged, so it gets no other; lemonfiber credentials revoke charts core drops it",
        "  gone, to tell lemonfiber what happened, though nothing installed here brings it; \
         lemonfiber credentials revoke gone core drops it",
    ] {
        assert!(text.contains(said), "{said}: {text}");
    }
    assert!(keyed(&[], None).text().is_empty());
    let unread = keyed(&[], Some("the file is damaged")).text();
    assert!(
        unread.contains("could not be read, so they are not listed")
            && unread.contains("the file is damaged"),
        "{unread}"
    );
}

#[test]
fn a_key_dropped_without_an_approval_says_what_stopped_until_when_and_how_to_keep_it_so() {
    let managed = key("teller", Opens::Events, Renewed::Seed);
    let read = revoking(&unfenced(managed.clone(), false), false).text();
    assert!(
        in_order(
            &read,
            &[
                "This drops the key lemonfiber made for teller of the plugin charts",
                "Nothing has been changed",
                "--offer an-offer"
            ]
        ),
        "{read}"
    );

    let ended = revoking(&unfenced(managed, true), false).text();
    assert!(
        in_order(
            &ended,
            &[
                "The old key of teller opens nothing any more",
                "can no longer be told what happened",
                "lemonfiber seed gives it a new one",
                "declare it unmanaged first",
                "lemonfiber config show LEMONFIBER_UNMANAGED"
            ]
        ),
        "{ended}"
    );
    assert!(!ended.contains("fence"), "{ended}");
}

#[test]
fn a_key_no_seed_replaces_says_so() {
    let ended = revoking(
        &unfenced(key("teller", Opens::Events, Renewed::Nothing), true),
        false,
    )
    .text();
    assert!(ended.contains("makes it no new one"), "{ended}");
    assert!(!ended.contains("lemonfiber seed"), "{ended}");

    let gone = revoking(&unfenced(orphan(), true), false).text();
    assert!(
        gone.contains("The old key of gone opens nothing any more")
            && gone.contains("Nothing installed here brings it")
            && !gone.contains("unmanaged"),
        "{gone}"
    );

    let fenced = revoking(&revoked(true), false).text();
    assert!(
        fenced.contains("once you let it through again: lemonfiber credentials grant charts core"),
        "{fenced}"
    );
    assert!(!fenced.contains("lemonfiber seed"), "{fenced}");
}
