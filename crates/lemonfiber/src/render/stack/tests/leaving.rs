//! What a start says of what it left out.

use super::*;

#[test]
fn a_start_that_leaves_forms_out_says_what_lemonfiber_goes_by() {
    let mut report = a_lifecycle("up", a_plan("media", Vec::new()));
    report.narrowed = Some("lemonfiber now only looks after library".to_owned());

    let text = lifecycle(&report).text();

    assert!(
        text.contains("lemonfiber now only looks after library"),
        "{text}"
    );
}

#[test]
fn a_service_left_outside_its_fence_is_named_with_what_puts_it_behind() {
    let mut report = a_lifecycle("up", a_plan("media", Vec::new()));
    assert!(!lifecycle(&report).text().contains("outside their fence"));
    report.outside_fence = vec!["jellyfin".to_owned(), "seerr".to_owned()];

    let text = lifecycle(&report).text();

    assert!(
        text.contains("running outside their fence, as they did before it: jellyfin, seerr."),
        "{text}"
    );
}

#[test]
fn a_start_that_left_a_service_out_says_the_others_were_started_unless_it_did_not_get_there() {
    for (status, are_started) in [(Some(0), true), (Some(1), false)] {
        let report = LifecycleReport {
            status,
            carried_over: lemonfiber_core::model::CarriedOver {
                left_out: vec![lemonfiber_core::model::LeftOut {
                    service: "books".to_owned(),
                    runs_on: false,
                    wants: lemonfiber_core::model::Wanted::Files {
                        why: "the disk is full".to_owned(),
                        remedy: "Free 1 GiB".to_owned(),
                    },
                }],
                ..lemonfiber_core::model::CarriedOver::default()
            },
            ..a_lifecycle("up", a_plan("media", Vec::new()))
        };
        let text = lifecycle(&report).text();
        assert!(text.contains("books is not started"), "{text}");
        assert_eq!(
            text.contains("The other services were started"),
            are_started,
            "{text}"
        );
    }
}

#[test]
fn a_start_that_leaves_the_pass_service_out_says_why() {
    let report = LifecycleReport {
        status: Some(0),
        passing: Some("no image of lemonfiber 0.0.0 is published".to_owned()),
        ..a_lifecycle("up", a_plan("media", Vec::new()))
    };
    let text = lifecycle(&report).text();
    assert!(
        text.contains("left out: pass — no image of lemonfiber 0.0.0 is published"),
        "{text}"
    );
}

#[test]
fn a_start_that_holds_a_fenced_or_egressed_service_back_says_why_and_what_was_not_asked() {
    let report = LifecycleReport {
        status: Some(0),
        fencing: Some("the engine's host answered no address that can be read".to_owned()),
        unfenced: vec![
            "flaresolverr is fenced, and the addresses of the engine's host are not known"
                .to_owned(),
        ],
        unegressed: vec!["seerr declares egress, and no image is pinned".to_owned()],
        ..a_lifecycle("up", a_plan("media", Vec::new()))
    };
    let text = lifecycle(&report).text();
    assert!(
        text.contains("left out: flaresolverr is fenced, and the addresses")
            && text.contains("left out: seerr declares egress")
            && text.contains("not asked: the engine's host answered no address"),
        "{text}"
    );
}
