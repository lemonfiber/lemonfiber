use std::path::{Path, PathBuf};

use lemonfiber_contract::conformance::{cases, filed};
use lemonfiber_contract::{Capability, Offers};

use super::{Judged, Speaker, Verdict, judged, judged_now, owed, recording_of};

mod offering;

/// The upstream's pin, as a recording names it.
const PINNED: &str = "example.invalid/subber@sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// The contract the adapter speaks.
const CONTRACT: &str = "subtitles.fetch@1";

const WATCHING: &str = "/lemonfiber/subtitles.fetch/v1/watching";
const WATCH: &str = "/lemonfiber/subtitles.fetch/v1/watch";

/// An adapter speaking `subtitles.fetch@1`, a contract nothing publishes and a word that
/// names no contract, in front of an upstream pinned at `pinned`.
fn speaker(pinned: Option<&str>) -> Vec<Speaker> {
    vec![Speaker {
        service: "subber-adapter".to_owned(),
        speaks: vec![
            CONTRACT.to_owned(),
            "nothing.published@1".to_owned(),
            "no contract".to_owned(),
        ],
        offers: Offers::new(),
        pinned: pinned.map(str::to_owned),
        files: Vec::new(),
        accounts_elsewhere: false,
    }]
}

/// A recording of `path` taken from `from`, answered with `response`.
fn recording(from: &str, path: &str, response: &str) -> String {
    format!(
        r#"{{"recorded_from": "{from}", "note": "what the case asks", "request": {{"method": "POST", "path": "{path}", "accept": "application/json"}}, "response": {response}}}"#
    )
}

/// Every case, recorded as an adapter that conforms answers it.
fn conforming() -> Vec<(&'static str, String)> {
    vec![
        (
            "refuses-without-the-key",
            recording(PINNED, WATCHING, r#"{"status": 401}"#),
        ),
        (
            "watching-answers",
            recording(
                PINNED,
                WATCHING,
                r#"{"status": 200, "json": {"enabled": true, "host": "tv", "port": 8989, "keyed": true}}"#,
            ),
        ),
        (
            "watch-answers",
            recording(PINNED, WATCH, r#"{"status": 204}"#),
        ),
    ]
}

/// A plugin's source of this test's own, holding these recordings by case.
fn source(tag: &str, recorded: &[(&str, String)]) -> PathBuf {
    let root = std::env::temp_dir()
        .join("lemonfiber-conformance-tests")
        .join(format!("judging-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::create_dir_all(root.join("conformance").join(CONTRACT));
    for (case, text) in recorded {
        let _ = std::fs::write(root.join(recording_of(CONTRACT, case)), text);
    }
    root
}

/// `subtitles.fetch@1` as its major was first published, with each operation in `added`
/// added to it at minor 1.
fn fetch_adding(added: &[&str]) -> Vec<Capability> {
    let mut fetch = lemonfiber_contract::capabilities::subtitles::fetch::capability();
    fetch.operations.retain(|operation| operation.since == 0);
    for operation in &mut fetch.operations {
        if added.contains(&operation.name) {
            operation.since = 1;
        }
    }
    vec![fetch]
}

/// Every case `published` holds, each with `verdict`.
fn each(published: &[Capability], verdict: &Verdict) -> Vec<(String, Verdict)> {
    published
        .iter()
        .flat_map(cases)
        .map(|case| (case.case, verdict.clone()))
        .collect()
}

/// The verdict of `case`, where it was judged.
fn of<'a>(judged: &'a [Judged], case: &str) -> Option<&'a Verdict> {
    judged
        .iter()
        .find(|one| one.case == case)
        .map(|one| &one.verdict)
}

/// What judging the recordings at `root` came to for the adapter pinned at [`PINNED`].
async fn read(root: &Path, published: &[Capability]) -> Vec<Judged> {
    judged(root, &speaker(Some(PINNED)), published).await
}

#[test]
fn an_adapter_owes_a_recording_of_each_case_of_each_contract_published_it_speaks() {
    let published = lemonfiber_contract::capabilities::all();

    let owed = owed(&speaker(Some(PINNED)), &published);

    let fetch = lemonfiber_contract::capabilities::subtitles::fetch::capability();
    assert_eq!(
        owed.iter()
            .map(|one| (one.contract.clone(), one.recording.clone()))
            .collect::<Vec<_>>(),
        filed(&fetch, &[])
            .iter()
            .map(|case| (CONTRACT.to_owned(), recording_of(CONTRACT, &case.case)))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        owed.first().map(|one| one.recording.as_str()),
        Some("conformance/subtitles.fetch@1/refuses-without-the-key.json")
    );
    assert!(
        owed.iter()
            .all(|one| one.service == "subber-adapter" && one.pinned.as_deref() == Some(PINNED))
    );
}

#[tokio::test]
async fn every_case_answered_as_the_contract_declares_passes() {
    let published = fetch_adding(&[]);
    let judged = read(&source("conforms", &conforming()), &published).await;

    assert_eq!(
        judged
            .iter()
            .map(|one| (one.case.clone(), one.verdict.clone()))
            .collect::<Vec<_>>(),
        each(&published, &Verdict::Passed)
    );
}

#[tokio::test]
async fn a_case_with_no_recording_is_unrecorded_and_one_not_judged_is_unproven() {
    let recorded = vec![
        (
            "refuses-without-the-key",
            recording(
                "example.invalid/other@sha256:00",
                WATCHING,
                r#"{"status": 401}"#,
            ),
        ),
        ("watching-answers", "not a recording".to_owned()),
    ];

    let judged = read(&source("unrecorded", &recorded), &fetch_adding(&[])).await;

    assert!(
        matches!(
            &judged[..],
            [
                Judged { verdict: Verdict::Unproven { why: other }, .. },
                Judged { verdict: Verdict::Unproven { why: unread }, .. },
                Judged { verdict: Verdict::Unrecorded, .. },
            ] if other.contains("is pinned at") && unread.contains("is not a recording")
        ),
        "{judged:?}"
    );
}

#[tokio::test]
async fn an_answer_outside_the_contract_fails_and_a_refusal_of_the_plugins_own_key_fails() {
    let recorded: Vec<(&str, String)> = conforming()
        .into_iter()
        .map(|(case, text)| match case {
            "watching-answers" => (case, recording(PINNED, WATCHING, r#"{"status": 401}"#)),
            "watch-answers" => (
                case,
                recording(PINNED, WATCH, r#"{"status": 200, "json": 7}"#),
            ),
            _ => (case, text),
        })
        .collect();

    let judged = read(&source("failing", &recorded), &fetch_adding(&[])).await;

    assert!(matches!(
        of(&judged, "watching-answers"),
        Some(Verdict::Failed { faults }) if faults == &["refused the plugin's own key".to_owned()]
    ));
    assert!(matches!(
        of(&judged, "watch-answers"),
        Some(Verdict::Failed { faults }) if !faults.is_empty()
    ));
}

#[tokio::test]
async fn an_operation_added_after_the_minor_recorded_against_is_no_case_of_it() {
    let recorded: Vec<(&str, String)> = conforming()
        .into_iter()
        .filter(|(case, _)| *case != "watch-answers")
        .collect();
    let root = source("added", &recorded);

    let added = read(&root, &fetch_adding(&["watch"])).await;
    let published_with = read(&root, &fetch_adding(&[])).await;

    assert_eq!(of(&added, "watch-answers"), Some(&Verdict::Passed));
    assert_eq!(
        of(&published_with, "watch-answers"),
        Some(&Verdict::Unrecorded)
    );
}

#[tokio::test]
async fn an_adapter_declaring_a_minor_owes_every_case_at_or_below_it() {
    let recorded: Vec<(&str, String)> = conforming()
        .into_iter()
        .filter(|(case, _)| *case != "watch-answers")
        .collect();
    let root = source("declared", &recorded);
    let declaring = |speaks: &str| {
        vec![Speaker {
            speaks: vec![speaks.to_owned()],
            ..speaker(Some(PINNED)).remove(0)
        }]
    };

    let at_one = judged(
        &root,
        &declaring("subtitles.fetch@1.1"),
        &fetch_adding(&["watch"]),
    )
    .await;
    let at_zero = judged(
        &root,
        &declaring("subtitles.fetch@1.0"),
        &fetch_adding(&["watch"]),
    )
    .await;

    assert_eq!(of(&at_one, "watch-answers"), Some(&Verdict::Unrecorded));
    assert_eq!(of(&at_zero, "watch-answers"), Some(&Verdict::Passed));
    assert!(at_one.iter().all(|one| one.contract == CONTRACT
        && one.recording.starts_with("conformance/subtitles.fetch@1/")));
}

#[tokio::test]
async fn an_adapter_answering_for_no_pinned_upstream_is_unproven() {
    let judged = judged(
        &source("unpinned", &conforming()),
        &speaker(None),
        &fetch_adding(&[]),
    )
    .await;

    assert!(!judged.is_empty());
    assert!(judged.iter().all(|one| matches!(
        &one.verdict,
        Verdict::Unproven { why } if why.contains("names no upstream")
    )));
}

#[test]
fn a_case_is_named_with_its_contract_and_what_it_came_to() {
    let named = |verdict: Verdict| {
        Judged {
            contract: CONTRACT.to_owned(),
            case: "watch-answers".to_owned(),
            recording: String::new(),
            verdict,
            unshown: None,
        }
        .to_string()
    };

    assert_eq!(
        named(Verdict::Passed),
        "subtitles.fetch@1/watch-answers — passed"
    );
    assert_eq!(
        named(Verdict::Failed {
            faults: vec!["one".to_owned(), "two".to_owned()]
        }),
        "subtitles.fetch@1/watch-answers — failed: one; two"
    );
    assert_eq!(
        named(Verdict::Unrecorded),
        "subtitles.fetch@1/watch-answers — no recording answers it"
    );
    assert_eq!(
        named(Verdict::Unproven {
            why: "why".to_owned()
        }),
        "subtitles.fetch@1/watch-answers — unproven: why"
    );
}

#[test]
fn a_build_script_with_no_runtime_of_its_own_judges_it_to_the_end() {
    let root = source("now", &conforming());

    let published = fetch_adding(&[]);

    let judged = judged_now(&root, &speaker(Some(PINNED)), &published).unwrap_or_default();

    assert_eq!(
        judged
            .into_iter()
            .map(|one| (one.case, one.verdict))
            .collect::<Vec<_>>(),
        each(&published, &Verdict::Passed)
    );
}

#[tokio::test]
async fn a_media_type_added_at_a_later_minor_is_owed_only_by_an_adapter_recorded_at_it() {
    let curator = vec![Speaker {
        service: "lidarr-adapter".to_owned(),
        speaks: vec!["library.curate@1".to_owned()],
        offers: Offers::new(),
        pinned: Some(PINNED.to_owned()),
        files: vec!["music".to_owned()],
        accounts_elsewhere: false,
    }];
    let published = vec![lemonfiber_contract::capabilities::library::capability()];

    let judged = judged(&source("albums", &[]), &curator, &published).await;

    assert_eq!(of(&judged, "library-answers-music"), Some(&Verdict::Passed));
    assert_eq!(
        of(&judged, "records-answers-music"),
        Some(&Verdict::Unrecorded)
    );
}

#[tokio::test]
async fn a_recording_whose_author_left_its_note_empty_is_unproven() {
    let unnoted = |note: &str| {
        conforming()
            .into_iter()
            .map(|(case, text)| {
                (
                    case,
                    text.replace(
                        r#""note": "what the case asks""#,
                        &format!(r#""note": "{note}""#),
                    ),
                )
            })
            .collect::<Vec<_>>()
    };
    let stood_in = crate::recording::noted("", &["SUBBER_URL".to_owned()]);

    let empty = read(&source("unnoted", &unnoted("")), &fetch_adding(&[])).await;
    let stood = read(&source("stood-in", &unnoted(&stood_in)), &fetch_adding(&[])).await;

    for judged in [empty, stood] {
        assert!(!judged.is_empty());
        assert!(
            judged.iter().all(|one| matches!(
                &one.verdict,
                Verdict::Unproven { why } if why == super::UNNOTED
            )),
            "{judged:?}"
        );
    }
}

/// The recordings of the two operations that left their contract are passed over, and nothing
/// beside them is, however near its name.
#[tokio::test]
async fn only_the_recordings_of_the_two_operations_that_left_are_passed_over() {
    let root = source("left", &conforming());
    let recordings = root.join(super::RECORDINGS);
    let near = [
        "identity.source@1/claim-refuses.json",
        "identity.source@1/older/claim-answers.json",
        "identity.source@1/reclaim-answers.json",
        "identity.source@2/claim-answers.json",
        "subtitles.fetch@1/claim-answers.json",
    ];
    for at in super::LEFT.iter().chain(&near) {
        let at = recordings.join(at);
        let made = at.parent().map(std::fs::create_dir_all);
        assert!(made.is_some_and(|made| made.is_ok()));
        assert!(std::fs::write(&at, "{}").is_ok());
    }

    let judged = read(&root, &fetch_adding(&[])).await;

    let refused: Vec<&str> = judged
        .iter()
        .filter(|one| matches!(&one.verdict, Verdict::Unproven { why } if why == super::UNOWED))
        .filter_map(|one| one.recording.strip_prefix("conformance/"))
        .collect();
    assert_eq!(refused, near);
}

#[tokio::test]
async fn a_file_beneath_the_recordings_that_answers_no_case_is_unproven_naming_it() {
    let root = source("unowed", &conforming());
    let recordings = root.join(super::RECORDINGS);
    let _ = std::fs::create_dir_all(recordings.join("gone.contract@1").join("older"));
    for (at, text) in [
        ("stray.json", "{}"),
        ("subtitles.fetch@1/retired-answers.json", "{}"),
        ("subtitles.fetch@1/README", "notes"),
        ("gone.contract@1/older/watch-answers.json", "{}"),
    ] {
        let _ = std::fs::write(recordings.join(at), text);
    }

    let published = fetch_adding(&[]);
    let unowed = Verdict::Unproven {
        why: super::UNOWED.to_owned(),
    };

    let judged = read(&root, &published).await;

    let owed = each(&published, &Verdict::Passed);
    assert_eq!(
        judged
            .iter()
            .skip(owed.len())
            .map(|one| (
                one.contract.as_str(),
                one.case.as_str(),
                one.recording.as_str(),
                &one.verdict
            ))
            .collect::<Vec<_>>(),
        [
            (
                "gone.contract@1/older",
                "watch-answers",
                "conformance/gone.contract@1/older/watch-answers.json",
            ),
            ("", "stray", "conformance/stray.json"),
            (
                "subtitles.fetch@1",
                "README",
                "conformance/subtitles.fetch@1/README"
            ),
            (
                "subtitles.fetch@1",
                "retired-answers",
                "conformance/subtitles.fetch@1/retired-answers.json",
            ),
        ]
        .map(|(contract, case, recording)| (contract, case, recording, &unowed))
    );
    assert!(
        judged
            .iter()
            .take(owed.len())
            .all(|one| one.verdict == Verdict::Passed)
    );
}

#[tokio::test]
async fn a_plugin_holding_no_recordings_owes_every_case_and_holds_nothing_else() {
    let root = std::env::temp_dir()
        .join("lemonfiber-conformance-tests")
        .join(format!("judging-none-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let published = fetch_adding(&[]);

    let judged = read(&root, &published).await;

    assert_eq!(
        judged
            .into_iter()
            .map(|one| (one.case, one.verdict))
            .collect::<Vec<_>>(),
        each(&published, &Verdict::Unrecorded)
    );
}

#[cfg(unix)]
#[tokio::test]
async fn recordings_reached_through_a_link_are_never_walked() {
    let elsewhere = source("elsewhere", &conforming());
    let _ = std::fs::write(elsewhere.join("outside.json"), "{}");
    let root = std::env::temp_dir()
        .join("lemonfiber-conformance-tests")
        .join(format!("judging-linked-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::create_dir_all(&root);
    let _ = std::os::unix::fs::symlink(&elsewhere, root.join(super::RECORDINGS));

    let judged = read(&root, &fetch_adding(&[])).await;

    assert!(
        judged
            .iter()
            .all(|one| !matches!(&one.verdict, Verdict::Unproven { why } if why == super::UNOWED)),
        "{judged:?}"
    );
}

/// A source whose accounts a host outside holds has to answer that it asks for none by a
/// password; any other answer is refused only where its manifest says so of it.
#[tokio::test]
async fn a_source_whose_accounts_are_held_elsewhere_offers_no_password() {
    let contract = "identity.source@1";
    let root = source("held-elsewhere", &[]);
    let _ = std::fs::create_dir_all(root.join("conformance").join(contract));
    let at = root.join(recording_of(contract, "whoever-answers"));
    let published = vec![lemonfiber_contract::capabilities::identity::source::capability()];

    let unsupported = r#"{"status": 500, "headers": {"content-type": "application/problem+json"}, "json": {"type": "unsupported", "detail": "no"}}"#;
    let nobody = r#"{"status": 200, "body_starts_with": "null"}"#;

    for (elsewhere, response, refused) in [
        (true, unsupported, false),
        (false, unsupported, false),
        (true, nobody, true),
        (false, nobody, false),
    ] {
        let path = "/lemonfiber/identity.source/v1/whoever";
        assert!(std::fs::write(&at, recording(PINNED, path, response)).is_ok());
        let speakers = vec![Speaker {
            speaks: vec![contract.to_owned()],
            accounts_elsewhere: elsewhere,
            ..speaker(Some(PINNED)).remove(0)
        }];
        let judged = judged(&root, &speakers, &published).await;
        let asked = of(&judged, "whoever-answers");
        let offered = matches!(
            asked,
            Some(Verdict::Failed { faults }) if faults.iter().any(|one| one.contains("a host outside"))
        );
        assert_eq!(offered, refused, "{asked:?}");
        assert_eq!(asked == Some(&Verdict::Passed), !refused, "{asked:?}");
    }
}

/// A plugin may answer that it does not know an operation added after the minor it declares,
/// and never one that minor holds; that it does not offer one, it may answer of any.
#[tokio::test]
async fn an_adapter_knows_every_operation_of_the_minor_it_declares() {
    let contract = "identity.source@1";
    let root = source("not-known", &[]);
    let _ = std::fs::create_dir_all(root.join("conformance").join(contract));
    let case = "opens_without_password-answers";
    let at = root.join(recording_of(contract, case));
    let path = "/lemonfiber/identity.source/v1/opens_without_password";
    let published = vec![lemonfiber_contract::capabilities::identity::source::capability()];
    let refusing = |kind: &str| {
        format!(
            r#"{{"status": 500, "headers": {{"content-type": "application/problem+json"}}, "json": {{"type": "{kind}", "detail": "no"}}}}"#
        )
    };

    for (spoken, kind, passes) in [
        ("identity.source@1.1", "not-known", true),
        ("identity.source@1.2", "not-known", false),
        ("identity.source@1.2", "unsupported", true),
    ] {
        assert!(std::fs::write(&at, recording(PINNED, path, &refusing(kind))).is_ok());
        let speakers = vec![Speaker {
            speaks: vec![spoken.to_owned()],
            ..speaker(Some(PINNED)).remove(0)
        }];
        let judged = judged(&root, &speakers, &published).await;
        let asked = of(&judged, case);
        assert_eq!(
            asked == Some(&Verdict::Passed),
            passes,
            "{spoken} {kind}: {asked:?}"
        );
    }
}
