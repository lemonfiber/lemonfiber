use std::collections::BTreeMap;

use super::{chosen, remembered, Skipped};
use crate::instant::Instant;
use crate::ports::service::{SubtitleProvider, SubtitleProviderState};

const NOW: Instant = Instant::from_seconds(1_000);

fn provider(
    name: &str,
    paid: bool,
    account: bool,
    state: SubtitleProviderState,
) -> SubtitleProvider {
    SubtitleProvider {
        name: name.to_owned(),
        paid,
        account,
        state,
    }
}

fn working(name: &str, paid: bool, account: bool) -> SubtitleProvider {
    provider(name, paid, account, SubtitleProviderState::Working)
}

fn names(chosen: &crate::ports::service::ChosenProviders) -> Vec<&str> {
    chosen.names.iter().map(String::as_str).collect()
}

#[test]
fn every_free_provider_is_handed_and_one_needing_an_account_only_where_the_operator_opted_in() {
    let offered = [
        working("free", false, false),
        working("account", false, true),
        working("opted", false, true),
        working("paid", true, false),
        working("paid-opted", true, true),
        provider("off", false, false, SubtitleProviderState::Off),
    ];
    let opted = ["opted".to_owned(), "paid-opted".to_owned()];

    assert_eq!(
        names(&chosen(&offered, &opted, &BTreeMap::new())),
        ["free", "opted", "off"]
    );
}

#[test]
fn a_refused_provider_is_skipped_until_it_answers_working_again() {
    let refused = |why: &str| {
        provider(
            "refusing",
            false,
            false,
            SubtitleProviderState::Refused {
                why: why.to_owned(),
            },
        )
    };

    let skipped = remembered(BTreeMap::new(), &[refused("bad key")], NOW);
    assert_eq!(
        skipped.get("refusing"),
        Some(&Skipped::Refused {
            why: "bad key".to_owned()
        })
    );
    let switched_off = [provider(
        "refusing",
        false,
        false,
        SubtitleProviderState::Off,
    )];
    let still = remembered(skipped, &switched_off, NOW);
    assert!(chosen(&switched_off, &[], &still).names.is_empty());
    let working_again = [working("refusing", false, false)];
    let cleared = remembered(still, &working_again, NOW);
    assert!(cleared.is_empty());
    assert_eq!(names(&chosen(&working_again, &[], &cleared)), ["refusing"]);
}

#[test]
fn a_rate_limited_provider_is_asked_nothing_before_the_instant_it_named() {
    let limited = [provider(
        "busy",
        false,
        false,
        SubtitleProviderState::RateLimited {
            until: NOW.later(60),
        },
    )];
    let switched_off = [provider("busy", false, false, SubtitleProviderState::Off)];

    let skipped = remembered(BTreeMap::new(), &limited, NOW);
    assert!(chosen(&limited, &[], &skipped).names.is_empty());
    let before = remembered(skipped.clone(), &switched_off, NOW.later(59));
    assert!(chosen(&switched_off, &[], &before).names.is_empty());
    let after = remembered(skipped, &switched_off, NOW.later(60));
    assert!(after.is_empty());
    assert_eq!(names(&chosen(&switched_off, &[], &after)), ["busy"]);
}

#[test]
fn an_unavailable_provider_stays_in_use_and_keeps_what_was_remembered_of_it() {
    let unavailable = [provider(
        "down",
        false,
        false,
        SubtitleProviderState::Unavailable {
            why: "timed out".to_owned(),
        },
    )];
    let refused: BTreeMap<String, Skipped> = [(
        "other".to_owned(),
        Skipped::Refused {
            why: "bad key".to_owned(),
        },
    )]
    .into();

    let skipped = remembered(refused.clone(), &unavailable, NOW);
    assert_eq!(skipped, refused);
    assert_eq!(names(&chosen(&unavailable, &[], &skipped)), ["down"]);
}
