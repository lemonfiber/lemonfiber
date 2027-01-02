use lemonfiber_contract::adapter::Statement;
use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::subtitles::fetch;
use lemonfiber_contract::wire::{Answer, Kind};
use lemonfiber_contract::{Reasoned, Refusal, Served, Spoken};
use lemonfiber_ports::service::Failure;
use serde_json::json;

use super::unborne;
use crate::Kit;
use crate::testing::KEY;

const WATCH_WITHHELD: &[Reasoned] = &[Reasoned {
    operation: fetch::watch::OPERATION,
    why: "it watches nothing",
}];

/// An adapter stating `speaks`, whose `subtitles.fetch` answers each of `answering` and
/// refuses every other operation as one it does not offer.
fn kit(speaks: &'static [Spoken], answering: &'static [&'static str]) -> Kit {
    Kit::new(
        KEY,
        Statement {
            speaks,
            upstream: "a finder",
            releases: Vec::new(),
        },
    )
    .serving(Served::new(
        fetch::CAPABILITY,
        fetch::MAJOR,
        move |operation, body| {
            let given = String::from_utf8_lossy(&body).contains("the one it takes");
            Box::pin(async move {
                if given || answering.contains(&operation.as_str()) {
                    Err(Refusal::new(Kind::Unavailable, "nothing answers"))
                } else {
                    Err(Refusal::from(&Failure::withheld()))
                }
            })
        },
    ))
}

#[tokio::test]
async fn what_an_adapter_states_and_does_departs_in_nothing() {
    static WHOLE: [Spoken; 1] = [fetch::speaking(0)];
    static LESS: [Spoken; 1] = [fetch::speaking(0).without(WATCH_WITHHELD)];
    for (stated, answering) in [(&WHOLE, &["watching", "watch"][..]), (&LESS, &["watching"])] {
        assert_eq!(
            unborne(&kit(stated, answering), &[]).await,
            Vec::<String>::new()
        );
    }
}

#[tokio::test]
async fn an_operation_offered_and_always_refused_is_named() {
    static WHOLE: [Spoken; 1] = [fetch::speaking(0)];
    assert_eq!(
        unborne(&kit(&WHOLE, &["watching"]), &[]).await,
        ["subtitles.fetch@1/watch is offered, and refused in every case it was asked"]
    );
}

#[tokio::test]
async fn an_operation_refused_in_every_case_published_is_borne_out_by_one_it_takes() {
    static WHOLE: [Spoken; 1] = [fetch::speaking(0)];
    let taken = json!({"watched": "the one it takes"});
    assert_eq!(
        unborne(
            &kit(&WHOLE, &["watching"]),
            &[(fetch::watch::OPERATION, taken.clone())]
        )
        .await,
        Vec::<String>::new()
    );
    assert_eq!(
        unborne(
            &kit(&WHOLE, &["watching"]),
            &[(fetch::watching::OPERATION, taken)]
        )
        .await
        .len(),
        1
    );
}

#[tokio::test]
async fn an_operation_answered_that_is_withheld_or_newer_than_the_minor_is_named() {
    static LESS: [Spoken; 1] = [fetch::speaking(0).without(WATCH_WITHHELD)];
    assert_eq!(
        unborne(&kit(&LESS, &["watching", "watch", "missing"]), &[]).await,
        [
            "subtitles.fetch@1/watch is withheld, and answered",
            "subtitles.fetch@1/missing is answered, and came at minor 1, and the adapter \
             declares subtitles.fetch@1",
        ]
    );
}

/// An operation answered ahead of the minor declared is one the adapter names so; one so named
/// that it refuses, or that is another contract's, is named.
#[tokio::test]
async fn an_operation_answered_ahead_of_the_minor_is_borne_out_only_where_it_is_said() {
    static AHEAD: [Spoken; 1] = [fetch::speaking(0).answering_ahead(&[fetch::missing::OPERATION])];
    static ASTRAY: [Spoken; 1] =
        [fetch::speaking(0).answering_ahead(&[serve::approve_code::OPERATION])];
    for (stated, answering, departs) in [
        (&AHEAD, &["watching", "watch", "missing"][..], None),
        (
            &AHEAD,
            &["watching", "watch"],
            Some("missing is said to be answered ahead, and refused in every case"),
        ),
        (
            &ASTRAY,
            &["watching", "watch"],
            Some(
                "approve_code is said to be answered ahead, and is no operation above the minor \
                 it declares",
            ),
        ),
    ] {
        assert_eq!(
            unborne(&kit(stated, answering), &[]).await,
            departs
                .map(|said| format!("subtitles.fetch@1/{said}"))
                .into_iter()
                .collect::<Vec<_>>()
        );
    }
}

/// Once the minor declared holds it, an operation still said to be answered ahead is named, and
/// it alone.
#[tokio::test]
async fn an_operation_said_to_be_answered_ahead_is_named_once_the_minor_holds_it() {
    static RAISED: [Spoken; 1] = [fetch::speaking(fetch::missing::OPERATION.since)
        .answering_ahead(&[fetch::missing::OPERATION])];
    let ahead: Vec<String> = unborne(&kit(&RAISED, &["watching", "watch", "missing"]), &[])
        .await
        .into_iter()
        .filter(|fault| fault.contains("/missing "))
        .collect();
    assert_eq!(
        ahead,
        [
            "subtitles.fetch@1/missing is said to be answered ahead, and is no operation above \
             the minor it declares"
        ]
    );
}

#[tokio::test]
async fn an_entry_of_another_contract_without_a_reason_or_of_nothing_offered_is_named() {
    static ASTRAY: [Spoken; 1] = [fetch::speaking(0)
        .without(&[
            Reasoned {
                operation: serve::approve_code::OPERATION,
                why: "elsewhere",
            },
            Reasoned {
                operation: fetch::watch::OPERATION,
                why: " ",
            },
        ])
        .unshown(WATCH_WITHHELD)];
    assert_eq!(
        unborne(&kit(&ASTRAY, &["watching"]), &[]).await,
        [
            "subtitles.fetch@1/approve_code is withheld and is no operation of it",
            "subtitles.fetch@1/watch is withheld without saying why",
            "subtitles.fetch@1/watch is unshown and not offered",
        ]
    );
}

#[tokio::test]
async fn a_contract_stated_and_not_served_or_served_and_not_stated_is_named() {
    static OTHER: [Spoken; 1] = [serve::speaking(0)];
    assert_eq!(
        unborne(&kit(&OTHER, &[]), &[]).await,
        [
            "subtitles.fetch@1 is served and not stated",
            "media.serve@1 is stated and not served",
        ]
    );
}

/// An operation that takes longer than its contract gives it was asked of its upstream.
#[tokio::test(start_paused = true)]
async fn an_operation_that_does_not_answer_in_time_is_not_one_refused() {
    static WHOLE: [Spoken; 1] = [fetch::speaking(0)];
    let kit = Kit::new(
        KEY,
        Statement {
            speaks: &WHOLE,
            upstream: "a finder",
            releases: Vec::new(),
        },
    )
    .serving(Served::new(fetch::CAPABILITY, fetch::MAJOR, |_, _| {
        Box::pin(std::future::pending::<Result<Answer, Refusal>>())
    }));
    assert_eq!(unborne(&kit, &[]).await.len(), OTHER_OPERATIONS);
}

/// Every operation of `subtitles.fetch` that came after minor 0, which none answering in time
/// is read as answered.
const OTHER_OPERATIONS: usize = fetch::OPERATIONS.len() - 2;
