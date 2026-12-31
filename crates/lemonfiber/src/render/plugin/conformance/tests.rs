use lemonfiber_core::plugin::{
    AskedOf, CaseVerdict as Verdict, Conformed, Judged, Violation, Without,
};

use super::judged;

fn case(contract: &str, case: &str, verdict: Verdict) -> Judged {
    Judged {
        contract: contract.to_owned(),
        case: case.to_owned(),
        recording: format!("conformance/{contract}/{case}.json"),
        verdict,
        unshown: None,
    }
}

fn read(refusals: Vec<Violation>, cases: Vec<Judged>, conforms: bool) -> Conformed {
    Conformed {
        id: "subber".to_owned(),
        refusals,
        cases,
        asks: Vec::new(),
        conforms,
    }
}

fn said(read: &Conformed) -> String {
    judged(read).text()
}

#[test]
fn each_case_is_said_under_its_contract_and_the_whole_is_judged() {
    let passing = read(
        Vec::new(),
        vec![
            case(
                "subtitles.fetch@1",
                "refuses-without-the-key",
                Verdict::Passed,
            ),
            case("subtitles.fetch@1", "watch-answers", Verdict::Passed),
            Judged {
                unshown: Some("it needs a licence".to_owned()),
                ..case("subtitles.fetch@1", "fetch-answers", Verdict::Passed)
            },
        ],
        true,
    );
    let text = said(&passing);
    assert_eq!(text.matches("subtitles.fetch@1").count(), 1, "{text}");
    for expected in [
        "subber — what its recordings say about the contracts it speaks",
        "watch-answers",
        "the recording answers it",
        "offered, and no recording shows it: it needs a licence",
        "It conforms to every contract it speaks.",
    ] {
        assert!(
            text.contains(expected),
            "{expected:?} missing from:\n{text}"
        );
    }

    let failing = read(
        vec![Violation {
            location: "service subber-adapter.fronts".to_owned(),
            message: "is absent".to_owned(),
        }],
        vec![
            case("subtitles.fetch@1", "watching-answers", Verdict::Unrecorded),
            case(
                "subtitles.fetch@1",
                "refuses-without-the-key",
                Verdict::Failed {
                    faults: vec!["answered 200".to_owned(), "unkeyed".to_owned()],
                },
            ),
            case(
                "subtitles.fetch@1",
                "watch-answers",
                Verdict::Unproven {
                    why: "could not be read".to_owned(),
                },
            ),
        ],
        false,
    );
    let text = said(&failing);
    for expected in [
        "Refused, 1 violation:",
        "service subber-adapter.fronts — is absent",
        "unrecorded: no recording of it is there",
        "refuted: answered 200; unkeyed",
        "unproven: could not be read",
        "It does not conform",
    ] {
        assert!(
            text.contains(expected),
            "{expected:?} missing from:\n{text}"
        );
    }

    assert!(said(&read(Vec::new(), Vec::new(), true))
        .contains("It speaks no contract, so there is nothing to judge."));
    let outcome = lemonfiber_core::app::Outcome::PluginConformance(passing.clone());
    assert!(crate::render::answer(&outcome, false)
        .text()
        .starts_with(&said(&passing)));
    assert_eq!(
        crate::exit::shown(crate::exit::settled(&outcome)),
        crate::exit::success()
    );
    let json = crate::render::answer(&outcome, true).text();
    assert!(json.contains(r#""kind":"plugin-conformance""#), "{json}");
    assert!(json.contains(r#""api_version""#), "{json}");
    assert!(json.contains(r#""conforms":true"#), "{json}");
}

/// Each contract gets a line of its own, whether the plugin is older, at it, newer or speaks
/// one this build does not know, and none of them changes what the whole comes to.
#[test]
fn what_is_asked_of_each_contract_is_said_and_fails_no_plugin() {
    let one = |contract: &str, asked: Option<u32>, declared: u32| AskedOf {
        service: "subber-adapter".to_owned(),
        contract: contract.to_owned(),
        asked,
        declared,
        short: asked.is_some_and(|asked| declared < asked),
        without: Vec::new(),
    };
    let mut whole = read(Vec::new(), Vec::new(), true);
    whole.cases = vec![case("subtitles.fetch@1", "watch-answers", Verdict::Passed)];
    whole.asks = vec![
        one("identity.source@1", Some(3), 1),
        one("invite.decline@1", Some(2), 2),
        AskedOf {
            without: vec![
                Without {
                    operation: "sessions".to_owned(),
                    field: None,
                    from: 10,
                },
                Without {
                    operation: "register".to_owned(),
                    field: Some("folder".to_owned()),
                    from: 11,
                },
            ],
            ..one("media.serve@1", Some(0), 9)
        },
        one("made.up@7", None, 4),
    ];

    let text = said(&whole);

    for (contract, line) in [
        ("identity.source@1", "asks at least minor 3, it declares 1"),
        ("invite.decline@1", "asks at least minor 2, it declares 2"),
        (
            "media.serve@1",
            "asks at least minor 0, it declares 9; does without sessions (minor 10), \
             folder of register (minor 11)",
        ),
        ("made.up@7", "this build does not know it, it declares 4"),
    ] {
        assert!(
            text.lines()
                .any(|one| one.trim_start().starts_with(contract) && one.ends_with(line)),
            "{contract}: {text}"
        );
    }
    assert!(
        text.contains("It conforms to every contract it speaks."),
        "{text}"
    );
}
