use super::{marks, stalled, Mark, MarkedProof, Stands};
use crate::plugin::{Proving, Verdict};
use crate::test_support::{a_placed, an_installed};

fn proof(id: &str) -> MarkedProof {
    MarkedProof {
        proof: id.to_owned(),
        establishes: format!("{id} holds"),
        of: "tunnel".to_owned(),
        came_to: Verdict::Failed {
            faults: vec!["answered 401".to_owned()],
        },
        said: Vec::new(),
    }
}

fn mark(service: &str, stands: Stands, proofs: &[&str]) -> Mark {
    Mark {
        plugin: None,
        service: service.to_owned(),
        stands,
        proofs: Some(proofs.iter().map(|id| proof(id)).collect()),
    }
}

fn running() -> Stands {
    Stands::Running {
        because: Some("busy".to_owned()),
    }
}

#[test]
fn a_mark_takes_the_place_of_the_one_its_service_carried_and_the_rest_stay_in_order() {
    let mut one = an_installed("guard", Vec::new());
    one.mark(vec![
        mark("tunnel", running(), &["speaks"]),
        mark("relay", Stands::Stopped, &["speaks"]),
    ]);
    one.mark(vec![mark("tunnel", Stands::Stopped, &["answers"])]);
    assert_eq!(
        one.marked,
        vec![
            mark("relay", Stands::Stopped, &["speaks"]),
            mark("tunnel", Stands::Stopped, &["answers"]),
        ]
    );
}

#[test]
fn a_mark_is_cleared_once_every_proof_it_names_is_owed_no_longer() {
    let mut one = an_installed("guard", Vec::new());
    one.mark(vec![
        mark("relay", Stands::Stopped, &["speaks"]),
        mark("tunnel", Stands::Stopped, &["speaks", "answers"]),
    ]);
    one.owed = vec!["answers".to_owned()];
    one.unmark_paid();
    assert_eq!(
        one.marked,
        vec![mark("tunnel", Stands::Stopped, &["speaks", "answers"])]
    );
    one.owed.clear();
    one.unmark_paid();
    assert_eq!(one.marked, Vec::new());
}

#[test]
fn only_the_marks_on_the_services_named_are_carried() {
    let mut one = an_installed("guard", Vec::new());
    one.mark(vec![
        mark("relay", Stands::Stopped, &["speaks"]),
        mark("tunnel", running(), &["speaks"]),
    ]);
    assert_eq!(
        one.marks_on(&["tunnel".to_owned(), "elsewhere".to_owned()]),
        vec![mark("tunnel", running(), &["speaks"])]
    );
}

#[test]
fn a_service_left_running_found_stopped_is_marked_stopped_again_with_the_proofs_it_named() {
    let mut one = an_installed("guard", Vec::new());
    one.mark(vec![
        mark("relay", Stands::Stopped, &["speaks"]),
        mark("tunnel", running(), &["answers"]),
        mark("window", running(), &["answers"]),
    ]);
    assert_eq!(
        one.left_running(),
        vec!["tunnel".to_owned(), "window".to_owned()]
    );
    assert!(!one.stopped_again(&["relay".to_owned()]));
    assert!(one.stopped_again(&["tunnel".to_owned(), "relay".to_owned()]));
    assert_eq!(
        one.marked,
        vec![
            mark("relay", Stands::Stopped, &["speaks"]),
            mark("tunnel", Stands::Stopped, &["answers"]),
            mark("window", running(), &["answers"]),
        ]
    );
}

#[test]
fn every_mark_is_listed_those_left_running_first() {
    let mut first = an_installed("guard", Vec::new());
    first.mark(vec![mark("tunnel", Stands::Stopped, &["speaks"])]);
    let mut second = an_installed("indexer", Vec::new());
    second.mark(vec![
        mark("window", running(), &["answers"]),
        mark("adapter", Stands::Stopped, &["answers"]),
    ]);
    let of = |plugin: &str, one: Mark| Mark {
        plugin: Some(plugin.to_owned()),
        ..one
    };
    assert_eq!(
        marks(&[first, second]),
        vec![
            of("indexer", mark("window", running(), &["answers"])),
            of("indexer", mark("adapter", Stands::Stopped, &["answers"])),
            of("guard", mark("tunnel", Stands::Stopped, &["speaks"])),
        ]
    );
}

#[test]
fn a_mark_stalls_what_its_service_fills_and_what_a_service_fronting_it_fills() {
    let mut adapter = a_placed("speaker", &["media.serve"], None);
    adapter.fronts = Some("server".to_owned());
    let mut one = an_installed(
        "media",
        vec![
            adapter,
            a_placed("server", &["identity.source"], None),
            a_placed("bystander", &["request.intake"], None),
        ],
    );
    assert_eq!(stalled(std::slice::from_ref(&one)), Vec::<String>::new());
    one.mark(vec![mark("server", Stands::Stopped, &["speaks"])]);
    assert_eq!(
        stalled(&[one.clone(), one]),
        vec!["identity.source".to_owned(), "media.serve".to_owned()]
    );
}

#[test]
fn a_proof_is_named_by_a_mark_only_where_it_was_asked_of_a_service() {
    let asked = Proving {
        proof: "answers".to_owned(),
        establishes: "it answers".to_owned(),
        of: Some("tunnel".to_owned()),
        asks: "GET /health".to_owned(),
        why: "it has to".to_owned(),
        came_to: Some(Verdict::Unproven {
            why: "it did not answer".to_owned(),
        }),
        said: Vec::new(),
    };
    assert_eq!(
        MarkedProof::of(&asked),
        Some(MarkedProof {
            proof: "answers".to_owned(),
            establishes: "it answers".to_owned(),
            of: "tunnel".to_owned(),
            came_to: Verdict::Unproven {
                why: "it did not answer".to_owned(),
            },
            said: Vec::new(),
        })
    );
    let unasked = Proving {
        came_to: None,
        ..asked.clone()
    };
    assert_eq!(MarkedProof::of(&unasked), None);
    let unsettled = Proving { of: None, ..asked };
    assert_eq!(MarkedProof::of(&unsettled), None);
}

#[test]
fn a_mark_told_to_any_but_the_operator_keeps_how_it_stands_and_drops_its_detail() {
    let mut one = an_installed("guard", Vec::new());
    one.mark(vec![
        mark("relay", Stands::Stopped, &["speaks"]),
        mark("tunnel", running(), &["answers"]),
    ]);
    let told = one.undetailed();
    assert_eq!(
        told.marked,
        vec![
            Mark {
                plugin: None,
                service: "relay".to_owned(),
                stands: Stands::Stopped,
                proofs: None,
            },
            Mark {
                plugin: None,
                service: "tunnel".to_owned(),
                stands: Stands::Running { because: None },
                proofs: None,
            },
        ]
    );
    assert_eq!(
        serde_json::to_string(&told.marked).unwrap_or_default(),
        r#"[{"service":"relay","stands":{"is":"stopped"}},{"service":"tunnel","stands":{"is":"running"}}]"#
    );
}

#[test]
fn a_mark_reads_back_as_it_was_written() {
    let written = mark("tunnel", running(), &["speaks"]);
    let text = serde_json::to_string(&written).unwrap_or_default();
    assert_eq!(
        text,
        r#"{"service":"tunnel","stands":{"is":"running","because":"busy"},"proofs":[{"proof":"speaks","establishes":"speaks holds","of":"tunnel","came_to":{"outcome":"failed","faults":["answered 401"]}}]}"#
    );
    assert_eq!(serde_json::from_str::<Mark>(&text).ok(), Some(written));
    assert_eq!(
        serde_json::to_string(&Stands::Stopped).unwrap_or_default(),
        r#"{"is":"stopped"}"#
    );
}
