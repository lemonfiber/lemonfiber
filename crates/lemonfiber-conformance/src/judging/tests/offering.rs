use lemonfiber_contract::{Offered, Offers};

use super::super::stating::{REFUSED, SHOWN, UNOFFERED};
use super::super::stepping::NOT_DONE;
use super::super::{Judged, Speaker, UNKNOWN, Verdict, judged, recording_of};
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

/// The contract each step below is a case of.
const CURATING: &str = "books.curate@1";

/// Each step of it, with the operation it asks.
const STEPS: [(&str, &str); 4] = [
    ("request-wants", "request"),
    ("candidate-wanted", "candidate"),
    ("remove-forgets", "remove"),
    ("candidate-forgotten", "candidate"),
];

/// What each of [`STEPS`] is recorded as answered with.
type Answers<'a> = [&'a str; 4];

/// Each fault a step fails for, by the step.
type Faults<'a> = &'a [(&'a str, &'a str)];

/// A refusal for another reason than that the operation is not offered.
const DECLINED: &str = r#"{"status": 500, "headers": {"content-type": "application/problem+json"}, "json": {"type": "refused", "detail": "no"}}"#;

/// An answer that holds nothing.
const NOTHING: &str = r#"{"status": 200, "body_starts_with": "null"}"#;

/// An answer that says how a candidate stands.
fn stands(state: &str) -> String {
    format!(
        r#"{{"status": 200, "json": {{"reference": "a", "name": "b", "by": null, "year": null, "cover": null, "format": null, "state": "{state}"}}}}"#
    )
}

/// What every case comes to where `answers` are what the steps are recorded as answered with, and
/// the manifest states `offers`.
async fn stepped(named: &str, offers: &Offers, answers: Answers<'_>) -> Vec<Judged> {
    let root = source(named, &[]);
    let _ = std::fs::create_dir_all(root.join("conformance").join(CURATING));
    for ((case, operation), response) in STEPS.iter().zip(answers) {
        let path = format!("/lemonfiber/books.curate/v1/{operation}");
        let at = root.join(recording_of(CURATING, case));
        assert!(std::fs::write(at, recording(PINNED, &path, response)).is_ok());
    }
    let speakers = vec![Speaker {
        speaks: vec![CURATING.to_owned()],
        offers: offers.clone(),
        ..speaker(Some(PINNED)).remove(0)
    }];
    let published = vec![lemonfiber_contract::capabilities::books::capability()];
    judged(&root, &speakers, &published).await
}

/// Hold each step of `judged` to failing for its `faults` alone, and to passing where it has none.
fn assert_faults(judged: &[Judged], faults: Faults<'_>) {
    for (case, _) in STEPS {
        let found: Vec<String> = faults
            .iter()
            .filter(|(at, _)| *at == case)
            .map(|(_, fault)| (*fault).to_owned())
            .collect();
        let expected = if found.is_empty() {
            Verdict::Passed
        } else {
            Verdict::Failed { faults: found }
        };
        assert_eq!(of(judged, case), Some(&expected), "{case}: {faults:?}");
    }
}

/// A step proves its operation only where it is done, and what an answer has to show is held
/// to it where the step that brings it about is done: a title removed may be asked for again.
#[tokio::test]
async fn a_step_is_done_and_what_follows_it_stands() {
    let (asked, may_ask) = (stands("asked"), stands("may-ask"));
    let (asked, may_ask) = (asked.as_str(), may_ask.as_str());
    let still_asked =
        "answered \"asked\" at /state, and it is \"may-ask\" once remove-forgets was answered";
    let not_asked = "answered null at /state, and it is \"asked\" once request-wants was answered";
    let rows: [(Answers<'_>, Faults<'_>); 8] = [
        ([asked, asked, NOTHING, may_ask], &[]),
        (
            [asked, asked, DECLINED, may_ask],
            &[("remove-forgets", NOT_DONE)],
        ),
        (
            [DECLINED, NOTHING, NOTHING, may_ask],
            &[("request-wants", NOT_DONE)],
        ),
        (
            [asked, asked, NOTHING, asked],
            &[("candidate-forgotten", still_asked)],
        ),
        (
            [asked, NOTHING, NOTHING, may_ask],
            &[("candidate-wanted", not_asked)],
        ),
        ([asked, asked, NOT_OFFERED, asked], &[]),
        ([asked, NOT_OFFERED, NOTHING, may_ask], &[]),
        (
            [NOT_OFFERED, NOTHING, DECLINED, may_ask],
            &[("remove-forgets", NOT_DONE)],
        ),
    ];

    for (answers, faults) in rows {
        let judged = stepped("steps", &Offers::new(), answers).await;
        assert_faults(&judged, faults);
    }
}

/// A removal refused passes only where the manifest says that no recording shows the ask before
/// it, and that ask is recorded as not offered. The removal is then named as one no recording
/// shows, and nothing after it is held to it.
#[tokio::test]
async fn a_refused_removal_passes_only_where_the_manifest_says_nothing_was_asked_for() {
    let (asked, may_ask) = (stands("asked"), stands("may-ask"));
    let (asked, may_ask) = (asked.as_str(), may_ask.as_str());
    let every = offering(CURATING, &["request", "candidate", "remove"], &[]);
    let no_ask_shown = offering(CURATING, &["candidate", "remove"], &["request"]);
    let no_ask = offering(CURATING, &["candidate", "remove"], &[]);
    let no_removal = offering(CURATING, &["request", "candidate"], &[]);
    let nothing_asked = [NOT_OFFERED, may_ask, DECLINED, may_ask];
    let nothing_removed = [asked, asked, DECLINED, asked];
    let undone = ("remove-forgets", NOT_DONE);
    let rows: [(&Offers, Answers<'_>, Faults<'_>, bool); 11] = [
        (&no_ask_shown, nothing_asked, &[], true),
        (
            &no_ask_shown,
            [NOT_OFFERED, may_ask, DECLINED, asked],
            &[],
            true,
        ),
        (
            &every,
            nothing_asked,
            &[("request-wants", REFUSED), undone],
            false,
        ),
        (&no_ask, nothing_asked, &[undone], false),
        (
            &no_ask_shown,
            nothing_removed,
            &[("request-wants", SHOWN), undone],
            false,
        ),
        (
            &no_ask_shown,
            [DECLINED, may_ask, DECLINED, may_ask],
            &[
                ("request-wants", SHOWN),
                ("request-wants", NOT_DONE),
                undone,
            ],
            false,
        ),
        (
            &no_ask_shown,
            [NOT_OFFERED, DECLINED, DECLINED, may_ask],
            &[("candidate-wanted", NOT_DONE)],
            true,
        ),
        (
            &no_ask_shown,
            [NOT_OFFERED, may_ask, DECLINED, DECLINED],
            &[("candidate-forgotten", NOT_DONE)],
            true,
        ),
        (&every, nothing_removed, &[undone], false),
        (&no_removal, [asked, asked, NOT_OFFERED, asked], &[], false),
        (&every, [asked, asked, NOTHING, may_ask], &[], false),
    ];

    for (offers, answers, faults, is_unshown) in rows {
        let judged = stepped("undone-steps", offers, answers).await;
        assert_faults(&judged, faults);
        let removal = judged.iter().find(|one| one.case == "remove-forgets");
        assert_eq!(
            removal.map(|one| one.unshown.is_some()),
            Some(is_unshown),
            "{faults:?}"
        );
    }
}
