use lemonfiber_contract::{Offered, Offers};

use super::super::stating::{REFUSED, SHOWN, UNOFFERED};
use super::super::{NOT_DONE, Speaker, UNKNOWN, Verdict, judged, recording_of};
use super::{CONTRACT, PINNED, WATCH, conforming, fetch_adding, of, recording, source, speaker};

/// What an adapter speaking `contract` says it offers of it: each of `operations`, and each of
/// `unshown` as one no recording shows.
fn offering(contract: &str, operations: &[&str], unshown: &[&str]) -> Offers {
    Offers::from([(
        contract.to_owned(),
        Offered {
            operations: operations
                .iter()
                .chain(unshown)
                .map(ToString::to_string)
                .collect(),
            unshown: unshown
                .iter()
                .map(|one| ((*one).to_owned(), "it needs a licence".to_owned()))
                .collect(),
        },
    )])
}

/// A refusal to offer an operation, as an adapter answers it.
const NOT_OFFERED: &str = r#"{"status": 500, "headers": {"content-type": "application/problem+json"}, "json": {"type": "unsupported", "detail": "no"}}"#;

/// Each operation recorded as answered is one the manifest offers, each it offers is recorded
/// as answered in some case, and one it says no recording shows is recorded as refused.
#[tokio::test]
async fn what_the_manifest_offers_is_what_its_recordings_answer() {
    let refusing: Vec<(&str, String)> = conforming()
        .into_iter()
        .map(|(case, text)| match case {
            "watch-answers" => (case, recording(PINNED, WATCH, NOT_OFFERED)),
            _ => (case, text),
        })
        .collect();
    let answers = source("offers-answered", &conforming());
    let refuses = source("offers-refused", &refusing);
    let both = offering(CONTRACT, &["watching", "watch"], &[]);
    let one = offering(CONTRACT, &["watching"], &[]);
    let unshown = offering(CONTRACT, &["watching"], &["watch"]);
    let other = offering("other@1", &["watch"], &[]);

    for (root, offers, fault) in [
        (&answers, &Offers::new(), None),
        (&answers, &both, None),
        (&answers, &one, Some(UNOFFERED)),
        (&answers, &other, Some(UNOFFERED)),
        (&answers, &unshown, Some(SHOWN)),
        (&refuses, &Offers::new(), None),
        (&refuses, &both, Some(REFUSED)),
        (&refuses, &one, None),
        (&refuses, &unshown, None),
    ] {
        let speakers = vec![Speaker {
            offers: offers.clone(),
            ..speaker(Some(PINNED)).remove(0)
        }];
        let judged = judged(root, &speakers, &fetch_adding(&[])).await;
        let expected = fault.map_or(Verdict::Passed, |fault| Verdict::Failed {
            faults: vec![fault.to_owned()],
        });
        assert_eq!(of(&judged, "watch-answers"), Some(&expected), "{offers:?}");
        assert_eq!(
            of(&judged, "refuses-without-the-key"),
            Some(&Verdict::Passed),
            "{offers:?}"
        );
    }
}

/// An operation offered and shown by no recording passes, and says so with why wherever its
/// case is named.
#[tokio::test]
async fn an_operation_no_recording_shows_is_named_with_why() {
    let recorded = vec![("watch-answers", recording(PINNED, WATCH, NOT_OFFERED))];
    let speakers = vec![Speaker {
        offers: offering(CONTRACT, &["watching"], &["watch"]),
        ..speaker(Some(PINNED)).remove(0)
    }];

    let judged = judged(&source("unshown", &recorded), &speakers, &fetch_adding(&[])).await;

    let named: Vec<String> = judged
        .iter()
        .filter(|one| one.unshown.is_some())
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        named,
        [
            "subtitles.fetch@1/watch-answers — passed; offered, and no recording shows it: it \
             needs a licence"
        ]
    );
}

/// An operation asked once for each kind of media is offered where one kind is answered.
#[tokio::test]
async fn one_answered_case_shows_an_operation_offered() {
    let contract = "library.curate@1";
    let published = vec![lemonfiber_contract::capabilities::library::capability()];
    let root = source("offered-by-kind", &[]);
    let _ = std::fs::create_dir_all(root.join("conformance").join(contract));
    let path = "/lemonfiber/library.curate/v1/search_upgrades";
    let speakers = vec![Speaker {
        speaks: vec![contract.to_owned()],
        offers: offering(contract, &["search_upgrades"], &[]),
        files: vec!["tv".to_owned(), "movies".to_owned()],
        ..speaker(Some(PINNED)).remove(0)
    }];
    let (tv, movies) = (
        "search_upgrades-answers-tv",
        "search_upgrades-answers-movies",
    );

    for (films, passes) in [(r#"{"status": 204}"#, true), (NOT_OFFERED, false)] {
        for (case, response) in [(tv, NOT_OFFERED), (movies, films)] {
            let at = root.join(recording_of(contract, case));
            assert!(std::fs::write(at, recording(PINNED, path, response)).is_ok());
        }
        let judged = judged(&root, &speakers, &published).await;
        for case in [tv, movies] {
            assert_eq!(
                of(&judged, case) == Some(&Verdict::Passed),
                passes,
                "{case}: {judged:?}"
            );
        }
    }
}

/// An answered operation the manifest leaves out is refused whatever minor it came at, one
/// newer than the declared minor included.
#[tokio::test]
async fn an_answer_newer_than_the_declared_minor_and_not_offered_is_refused() {
    for (offers, passes) in [
        (Offers::new(), true),
        (offering(CONTRACT, &["watching"], &[]), false),
    ] {
        let speakers = vec![Speaker {
            offers,
            ..speaker(Some(PINNED)).remove(0)
        }];
        let judged = judged(
            &source("newer-unoffered", &conforming()),
            &speakers,
            &fetch_adding(&["watch"]),
        )
        .await;
        assert_eq!(
            of(&judged, "watch-answers") == Some(&Verdict::Passed),
            passes,
            "{judged:?}"
        );
    }
}

/// One answered case does not excuse another that says the operation is not known at the minor
/// the adapter declares.
#[tokio::test]
async fn a_case_not_known_is_refused_beside_one_that_is_answered() {
    let contract = "library.curate@1";
    let published = vec![lemonfiber_contract::capabilities::library::capability()];
    let root = source("not-known-by-kind", &[]);
    let _ = std::fs::create_dir_all(root.join("conformance").join(contract));
    let path = "/lemonfiber/library.curate/v1/search_upgrades";
    let speakers = vec![Speaker {
        speaks: vec![contract.to_owned()],
        offers: offering(contract, &["search_upgrades"], &[]),
        files: vec!["tv".to_owned(), "movies".to_owned()],
        ..speaker(Some(PINNED)).remove(0)
    }];
    let not_known = NOT_OFFERED.replace("unsupported", "not-known");
    for (films, faults, said) in [
        (r#"{"status": 204}"#, vec![UNKNOWN], Verdict::Passed),
        (
            NOT_OFFERED,
            vec![UNKNOWN, REFUSED],
            Verdict::Failed {
                faults: vec![REFUSED.to_owned()],
            },
        ),
    ] {
        for (case, response) in [
            ("search_upgrades-answers-tv", not_known.as_str()),
            ("search_upgrades-answers-movies", films),
        ] {
            let at = root.join(recording_of(contract, case));
            assert!(std::fs::write(at, recording(PINNED, path, response)).is_ok());
        }

        let judged = judged(&root, &speakers, &published).await;

        assert_eq!(
            of(&judged, "search_upgrades-answers-tv"),
            Some(&Verdict::Failed {
                faults: faults.into_iter().map(str::to_owned).collect()
            })
        );
        assert_eq!(of(&judged, "search_upgrades-answers-movies"), Some(&said));
    }
}

/// A step proves its operation only where it is done, and what an answer has to show is held
/// to it where the step that brings it about is done: a title removed may be asked for again.
#[tokio::test]
async fn a_step_is_done_and_what_follows_it_stands() {
    let contract = "books.curate@1";
    let published = vec![lemonfiber_contract::capabilities::books::capability()];
    let root = source("steps", &[]);
    let _ = std::fs::create_dir_all(root.join("conformance").join(contract));
    let refused = r#"{"status": 500, "headers": {"content-type": "application/problem+json"}, "json": {"type": "refused", "detail": "no"}}"#;
    let nothing = r#"{"status": 200, "body_starts_with": "null"}"#;
    let stands = |state: &str| {
        format!(
            r#"{{"status": 200, "json": {{"reference": "a", "name": "b", "by": null, "year": null, "cover": null, "format": null, "state": "{state}"}}}}"#
        )
    };
    let (asked, may_ask) = (stands("asked"), stands("may-ask"));
    let (asked, may_ask) = (asked.as_str(), may_ask.as_str());
    let named = [
        ("request-wants", "request"),
        ("candidate-wanted", "candidate"),
        ("remove-forgets", "remove"),
        ("candidate-forgotten", "candidate"),
    ];

    for (answers, failing, said) in [
        ([asked, asked, nothing, may_ask], "", ""),
        ([asked, asked, refused, may_ask], "remove-forgets", NOT_DONE),
        (
            [refused, nothing, nothing, may_ask],
            "request-wants",
            NOT_DONE,
        ),
        (
            [asked, asked, nothing, asked],
            "candidate-forgotten",
            "answered \"asked\" at /state, and it is \"may-ask\" once remove-forgets was answered",
        ),
        (
            [asked, nothing, nothing, may_ask],
            "candidate-wanted",
            "answered null at /state, and it is \"asked\" once request-wants was answered",
        ),
        ([asked, asked, NOT_OFFERED, asked], "", ""),
        ([asked, NOT_OFFERED, nothing, may_ask], "", ""),
    ] {
        for ((case, operation), response) in named.iter().zip(answers) {
            let path = format!("/lemonfiber/books.curate/v1/{operation}");
            let at = root.join(recording_of(contract, case));
            assert!(std::fs::write(at, recording(PINNED, &path, response)).is_ok());
        }
        let speakers = vec![Speaker {
            speaks: vec![contract.to_owned()],
            ..speaker(Some(PINNED)).remove(0)
        }];
        let judged = judged(&root, &speakers, &published).await;
        for (case, _) in named {
            let expected = if case == failing {
                Verdict::Failed {
                    faults: vec![said.to_owned()],
                }
            } else {
                Verdict::Passed
            };
            assert_eq!(of(&judged, case), Some(&expected), "{case}: {answers:?}");
        }
    }
}
