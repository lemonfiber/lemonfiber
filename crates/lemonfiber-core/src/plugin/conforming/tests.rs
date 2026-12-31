use lemonfiber_fixtures::scratch::Scratch;

use super::CaseVerdict as Verdict;
use super::{conformed, conformed_to, Conformed};

/// A plugin whose adapter speaks `subtitles.fetch@1` in front of its own finder.
const MANIFEST: &str = r#"
schema_version = 1

[plugin]
id          = "subber"
name        = "Subber"
version     = "1.0.0"
description = "Finds subtitles"
without_it  = "No subtitles are found"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "subber"
name        = "Subber"
image       = "example.invalid/subber"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "enhancing"

[[service]]
id          = "subber-adapter"
name        = "Subber adapter"
image       = "example.invalid/subber-adapter"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "enhancing"
listens     = 8080
provides    = ["subtitles.fetch"]
speaks      = ["subtitles.fetch@1"]
fronts      = "subber"
"#;

/// The upstream's pin, as a recording names it.
const PINNED: &str =
    "example.invalid/subber@sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";

/// A recording of `path` taken from `from`, answered with `response`.
fn recording(from: &str, path: &str, response: &str) -> String {
    format!(
        r#"{{"recorded_from": "{from}", "note": "what the case asks", "request": {{"method": "POST", "path": "{path}", "accept": "application/json"}}, "response": {response}}}"#
    )
}

const WATCHING: &str = "/lemonfiber/subtitles.fetch/v1/watching";
const WATCH: &str = "/lemonfiber/subtitles.fetch/v1/watch";

/// Every case recorded as an adapter that conforms answers it.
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

/// The plugin's source, holding `manifest` and these recordings by case.
fn source(tag: &str, manifest: &str, recorded: &[(&str, String)]) -> Scratch {
    let root = Scratch::unmade(&format!("conforming-{tag}"));
    let cases = root.join("conformance").join("subtitles.fetch@1");
    let _ = std::fs::create_dir_all(&cases);
    let _ = std::fs::write(root.join("plugin.toml"), manifest);
    for (case, text) in recorded {
        let _ = std::fs::write(cases.join(format!("{case}.json")), text);
    }
    root
}

/// What judging the source at `root` came to.
async fn judged(root: &std::path::Path) -> Conformed {
    match conformed(root).await {
        Ok(read) => read,
        Err(unreadable) => unreachable!("the fixture reads: {unreadable}"),
    }
}

/// Every case `published` holds, each passed.
fn each_passed(published: &[lemonfiber_contract::Capability]) -> Vec<(String, Verdict)> {
    published
        .iter()
        .flat_map(lemonfiber_contract::conformance::cases)
        .map(|case| (case.case, Verdict::Passed))
        .collect()
}

/// Each case's verdict, by case.
fn verdicts(read: &Conformed) -> Vec<(String, Verdict)> {
    read.cases
        .iter()
        .map(|one| (one.case.clone(), one.verdict.clone()))
        .collect()
}

#[tokio::test]
async fn an_adapter_whose_recordings_answer_every_case_conforms() {
    let read = judged(&source("conforms", MANIFEST, &conforming())).await;

    assert!(read.conforms, "{read:?}");
    assert_eq!(read.id, "subber");
    assert_eq!(
        verdicts(&read),
        each_passed(&[lemonfiber_contract::capabilities::subtitles::fetch::capability()])
    );
    assert!(read
        .cases
        .iter()
        .all(|one| one.contract == "subtitles.fetch@1"
            && one.recording == format!("conformance/subtitles.fetch@1/{}.json", one.case)));
}

#[tokio::test]
async fn an_answer_outside_the_contract_fails_its_case_and_a_declared_refusal_passes() {
    let recorded = vec![
        (
            "refuses-without-the-key",
            recording(PINNED, WATCHING, r#"{"status": 200, "json": {}}"#),
        ),
        (
            "watching-answers",
            recording(
                PINNED,
                WATCHING,
                r#"{"status": 503, "headers": {"content-type": "application/problem+json"}, "json": {"type": "unavailable", "detail": "the finder is down"}}"#,
            ),
        ),
        (
            "watch-answers",
            recording(PINNED, WATCH, r#"{"status": 401}"#),
        ),
    ];
    let read = judged(&source("outside", MANIFEST, &recorded)).await;

    assert!(!read.conforms);
    let said = verdicts(&read);
    assert!(matches!(&said[..], [
        (_, Verdict::Failed { faults: unkeyed }),
        (_, Verdict::Passed),
        (_, Verdict::Failed { faults: keyed }),
        added @ ..
    ] if unkeyed.iter().any(|fault| fault.contains("answered 200"))
        && keyed.iter().any(|fault| fault.contains("own key"))
        && added.iter().all(|(_, verdict)| *verdict == Verdict::Passed)));

    let unread = vec![(
        "watching-answers",
        recording(
            PINNED,
            WATCHING,
            r#"{"status": 200, "json": {"enabled": "yes"}}"#,
        ),
    )];
    let read = judged(&source("unread", MANIFEST, &unread)).await;
    assert!(read.cases.iter().any(|one| one.case == "watching-answers"
        && matches!(&one.verdict, Verdict::Failed { faults } if !faults.is_empty())));
}

#[tokio::test]
async fn a_recording_of_another_build_or_another_request_is_unproven_and_one_absent_unrecorded() {
    let recorded = vec![
        (
            "refuses-without-the-key",
            recording(
                "example.invalid/subber@sha256:0000",
                WATCHING,
                r#"{"status": 401}"#,
            ),
        ),
        (
            "watching-answers",
            recording(PINNED, WATCH, r#"{"status": 204}"#),
        ),
    ];
    let read = judged(&source("unproven", MANIFEST, &recorded)).await;

    assert!(!read.conforms);
    let whys: Vec<String> = read
        .cases
        .iter()
        .map(|one| match &one.verdict {
            Verdict::Unproven { why } => why.clone(),
            other => format!("{other:?}"),
        })
        .collect();
    let said = |at: usize, words: &str| whys.get(at).is_some_and(|why| why.contains(words));
    assert!(said(0, "is pinned at"), "{whys:?}");
    assert!(said(1, "and the case asks POST"), "{whys:?}");
    assert!(said(2, "Unrecorded"), "{whys:?}");
}

#[tokio::test]
async fn a_recording_whose_author_left_its_note_empty_is_unproven_and_does_not_conform() {
    let unnoted: Vec<(&str, String)> = conforming()
        .into_iter()
        .map(|(case, text)| (case, text.replace("what the case asks", "")))
        .collect();
    let read = judged(&source("unnoted", MANIFEST, &unnoted)).await;

    assert!(!read.conforms);
    let unproven = read
        .cases
        .iter()
        .filter(|one| {
            matches!(&one.verdict, Verdict::Unproven { why } if why.contains("carries no note"))
        })
        .count();
    assert_eq!(unproven, unnoted.len(), "{read:?}");
}

#[tokio::test]
async fn an_adapter_naming_no_upstream_or_an_unspoken_contract_is_refused_and_judged_unproven() {
    let unfronted = MANIFEST.replace("fronts      = \"subber\"\n", "fronts      = \"nowhere\"\n");
    let first = fetch_adding(&[]);
    let read = judged_against(&source("unfronted", &unfronted, &conforming()), &first).await;
    assert!(!read.conforms);
    assert!(read
        .refusals
        .iter()
        .any(|one| one.location == "service subber-adapter.fronts"));
    assert!(read.cases.iter().all(|one| matches!(
        &one.verdict,
        Verdict::Unproven { why } if why.contains("names no upstream")
    )));

    let alone = MANIFEST.replace("fronts      = \"subber\"\n", "");
    let read = judged_against(&source("alone", &alone, &conforming()), &first).await;
    assert!(
        !read.cases.is_empty()
            && read.cases.iter().all(|one| matches!(
                &one.verdict,
                Verdict::Unproven { why } if why.contains("is pinned at")
            )),
        "a speaker fronting nothing is held to its own pin: {:?}",
        read.cases
    );

    let unspoken = MANIFEST.replace(
        "speaks      = [\"subtitles.fetch@1\"]",
        "speaks      = [\"subtitles.fetch@9\"]",
    );
    let read = judged(&source("unspoken", &unspoken, &conforming())).await;
    assert!(!read.conforms && !read.refusals.is_empty());
    assert!(
        read.cases.len() == conforming().len()
            && read.cases.iter().all(|one| matches!(
                &one.verdict,
                Verdict::Unproven { why } if why.contains("answers no case")
            )),
        "a recording of a contract no adapter speaks answers no case: {:?}",
        read.cases
    );

    assert!(conformed(&Scratch::named("conforming-nothing-here"))
        .await
        .is_err());
}

#[tokio::test]
async fn a_case_recorded_as_a_run_is_unproven_naming_the_run() {
    let mut recorded = conforming();
    if let Some(first) = recorded.first_mut() {
        first.1 = format!(
            r#"{{"recorded_from": "{PINNED}", "note": "n", "run": {{"args": ["--version"]}}, "result": {{"exit": 0, "stdout_starts_with": "v1"}}}}"#
        );
    }
    let read = judged(&source("as-a-run", MANIFEST, &recorded)).await;
    assert!(!read.conforms);
    assert!(
        read.cases.first().is_some_and(|one| matches!(&one.verdict,
            Verdict::Unproven { why } if why.contains("records a run, a run of --version"))),
        "{:?}",
        verdicts(&read)
    );
}

/// An upstream refusing the credential the adapter holds for it is a refusal the contract
/// declares, as an unclaimed media server refuses an adapter holding no token; only a
/// bare refusal of the plugin's own key is no answer to the operation.
#[tokio::test]
async fn an_upstream_refusing_the_adapters_credential_passes_as_a_declared_refusal() {
    let recorded: Vec<(&str, String)> = conforming()
        .into_iter()
        .map(|(case, text)| match case {
            "watching-answers" => (
                case,
                recording(
                    PINNED,
                    WATCHING,
                    r#"{"status": 502, "headers": {"content-type": "application/problem+json"}, "json": {"type": "unauthorised", "detail": "the finder rejected the credential"}}"#,
                ),
            ),
            _ => (case, text),
        })
        .collect();
    let read = judged(&source("upstream-unauthorised", MANIFEST, &recorded)).await;

    assert!(read.conforms, "{read:?}");
}

/// `subtitles.fetch@1` as its major was first published, with each operation named in
/// `added` added to it at minor 1.
fn fetch_adding(added: &[&str]) -> Vec<lemonfiber_contract::Capability> {
    let mut fetch = lemonfiber_contract::capabilities::subtitles::fetch::capability();
    fetch.operations.retain(|operation| operation.since == 0);
    for operation in &mut fetch.operations {
        if added.contains(&operation.name) {
            operation.since = 1;
        }
    }
    vec![fetch]
}

/// What judging the source at `root` against `published` came to.
async fn judged_against(
    root: &std::path::Path,
    published: &[lemonfiber_contract::Capability],
) -> Conformed {
    match conformed_to(root, published).await {
        Ok(read) => read,
        Err(unreadable) => unreachable!("the fixture reads: {unreadable}"),
    }
}

/// Every case but `left_out`, recorded as an adapter that conforms answers it.
fn conforming_but(left_out: &[&str]) -> Vec<(&'static str, String)> {
    conforming()
        .into_iter()
        .filter(|(case, _)| !left_out.contains(case))
        .collect()
}

/// An adapter recorded before an operation was added to the major answers it
/// `unsupported`, so a case of it no recording answers passes.
#[tokio::test]
async fn a_case_of_an_operation_added_since_the_recordings_passes_unrecorded() {
    let root = source("added-since", MANIFEST, &conforming_but(&["watch-answers"]));
    let published = fetch_adding(&["watch"]);
    let read = judged_against(&root, &published).await;

    assert!(read.conforms, "{read:?}");
    assert_eq!(verdicts(&read), each_passed(&published));
}

/// A recording of an operation added at a minor holds the adapter to every operation at
/// or below it.
#[tokio::test]
async fn a_recording_of_an_added_operation_holds_the_adapter_to_every_one_at_its_minor() {
    let root = source(
        "recorded-since",
        MANIFEST,
        &conforming_but(&["watching-answers"]),
    );
    let read = judged_against(&root, &fetch_adding(&["watching", "watch"])).await;

    assert!(!read.conforms, "{read:?}");
    assert!(
        read.cases
            .iter()
            .any(|one| one.case == "watching-answers" && one.verdict == Verdict::Unrecorded),
        "{:?}",
        verdicts(&read)
    );
}

/// An operation the major was published with is never passed unrecorded, whatever was
/// added since.
#[tokio::test]
async fn a_case_of_an_operation_the_major_was_published_with_is_held_unrecorded() {
    let root = source(
        "published-with",
        MANIFEST,
        &conforming_but(&["watching-answers", "watch-answers"]),
    );
    let read = judged_against(&root, &fetch_adding(&["watch"])).await;

    assert!(!read.conforms, "{read:?}");
    assert_eq!(
        read.cases
            .iter()
            .filter(|one| one.verdict == Verdict::Unrecorded)
            .map(|one| one.case.as_str())
            .collect::<Vec<_>>(),
        vec!["watching-answers"]
    );
}

/// A recording the adapter does hold of an added operation is judged as any other.
#[tokio::test]
async fn a_recording_of_an_added_operation_is_judged_as_any_other() {
    let recorded: Vec<(&str, String)> = conforming()
        .into_iter()
        .map(|(case, text)| match case {
            "watch-answers" => (
                case,
                recording(PINNED, WATCH, r#"{"status": 200, "json": 7}"#),
            ),
            _ => (case, text),
        })
        .collect();
    let read = judged_against(
        &source("added-judged", MANIFEST, &recorded),
        &fetch_adding(&["watch"]),
    )
    .await;

    assert!(!read.conforms, "{read:?}");
    assert!(read
        .cases
        .iter()
        .any(|one| one.case == "watch-answers" && matches!(one.verdict, Verdict::Failed { .. })));
}

#[tokio::test]
async fn a_plugin_whose_starting_files_an_install_refuses_does_not_conform() {
    let at = source("shipping", MANIFEST, &conforming());
    let _ = std::fs::create_dir_all(at.join("config/subber"));
    let _ = std::fs::write(at.join("config/subber/app.conf"), "key={{secret:nobody}}\n");

    let read = judged(&at).await;

    assert!(!read.conforms && read.not_passed().next().is_none());
    assert_eq!(
        read.refusals
            .iter()
            .map(|one| one.location.as_str())
            .collect::<Vec<_>>(),
        vec!["config/subber/app.conf"]
    );
}

/// What the core asks of the one contract a plugin speaking `spoken` names, and whether the
/// plugin conforms.
async fn asked(tag: &str, spoken: &str) -> (Vec<super::AskedOf>, bool) {
    let manifest = MANIFEST.replace("subtitles.fetch@1", spoken);
    let read = judged(&source(tag, &manifest, &conforming())).await;
    (read.asks, read.conforms)
}

#[tokio::test]
async fn each_contract_says_the_lowest_minor_asked_beside_the_one_declared() {
    for (tag, spoken, contract, least, declared, short) in [
        (
            "older",
            "subtitles.fetch@1",
            "subtitles.fetch@1",
            Some(3),
            0,
            true,
        ),
        (
            "equal",
            "subtitles.fetch@1.3",
            "subtitles.fetch@1",
            Some(3),
            3,
            false,
        ),
        (
            "newer",
            "subtitles.fetch@1.4",
            "subtitles.fetch@1",
            Some(3),
            4,
            false,
        ),
        ("unknown", "made.up@7.2", "made.up@7", None, 2, false),
    ] {
        let expected = super::AskedOf {
            service: "subber-adapter".to_owned(),
            contract: contract.to_owned(),
            asked: least,
            declared,
            short,
            without: Vec::new(),
        };

        assert_eq!(asked(tag, spoken).await.0, [expected], "{tag}");
    }
}

/// A plugin older than what the core asks is somebody's own choice, and conforms.
#[tokio::test]
async fn a_plugin_asked_a_later_minor_than_it_declares_conforms_all_the_same() {
    let (asks, conforms) = asked("short-conforms", "subtitles.fetch@1").await;

    assert!(asks.iter().all(|one| one.short) && conforms, "{asks:?}");
}

/// An operation a service may go without raises no minor, and is named apart.
#[tokio::test]
async fn an_operation_the_core_does_without_is_named_and_asks_no_minor() {
    let (asks, _) = asked("without", "media.serve@1.9").await;

    let said: Vec<_> = asks
        .iter()
        .map(|one| (one.asked, one.short, one.without.clone()))
        .collect();
    let sessions = super::Without {
        operation: "sessions".to_owned(),
        field: None,
        from: 10,
    };
    assert_eq!(said, [(Some(0), false, vec![sessions])]);
}

/// A field the core leaves out is named with the operation it belongs to.
#[tokio::test]
async fn a_field_the_core_leaves_out_is_named_with_its_operation() {
    let (asks, _) = asked("left-out", "library.curate@1").await;

    let left_out = super::Without {
        operation: "register_download_client".to_owned(),
        field: Some("completed".to_owned()),
        from: 10,
    };
    assert!(
        matches!(asks.as_slice(), [one] if !one.short && one.without == [left_out]),
        "{asks:?}"
    );
}
