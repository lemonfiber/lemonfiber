use lemonfiber_core::app::Outcome;
use lemonfiber_core::companion::{Material, Pairing, Replacement};
use lemonfiber_core::instant::Instant;
use lemonfiber_core::notify::events::Heard;
use lemonfiber_core::screening::{Renewed, Untuned};

use super::{certificate, paired, pairing};
use crate::render::fixtures::drawn_under;

/// When the material in these tests stops being good.
const UNTIL: Instant = Instant::from_seconds(1_790_813_400);

/// Material as a phone would be handed it, from a machine answering to its own name.
fn made(caution: Option<&str>) -> Pairing {
    let material = Material {
        address: "https://den.local:8443".to_owned(),
        fingerprint: "ab".repeat(32),
        expires: UNTIL,
        stack: "000102030405060708090a0b0c0d0e0f".to_owned(),
    };
    Pairing {
        written: serde_json::to_string(&material).unwrap_or_default(),
        compare: lemonfiber_core::companion::comparable(&material.fingerprint),
        material,
        until: UNTIL,
        replacing: "It changes only when somebody replaces it.".to_owned(),
        caution: caution.map(str::to_owned),
    }
}

/// The code comes first, then the same line to type, then what to check and know.
#[test]
fn pairing_leads_with_the_code_and_repeats_it_as_a_line_to_type() {
    let report = made(None);
    let said = pairing(&report).text();
    let code = said.find('\u{2588}').or_else(|| said.find("##"));
    let typed = said.find(&report.written);
    assert!(code.is_some() && code < typed, "{said}");
    assert!(
        drawn_under(
            &said,
            "Point the phone's camera at this, or type the line under it where it has none:",
            &report.written
        ),
        "{said}"
    );
    for part in [
        "https://den.local:8443",
        report.material.fingerprint.as_str(),
        report.compare.as_str(),
        "2026-10-01T00:10:00 UTC, 10 minutes from now",
        "holds no password",
        "It changes only when somebody replaces it.",
        "`lemonfiber companion certificate` says what replacing it costs.",
    ] {
        assert!(said.contains(part), "{part} in {said}");
    }
    assert!(!said.contains("number"), "{said}");
}

/// An address that is a number says so beside it.
#[test]
fn a_numbered_address_is_cautioned_beside_it() {
    let said = pairing(&made(Some("That address is a number."))).text();
    assert!(said.contains("  That address is a number."), "{said}");
}

/// A reading of a replacement, of the certificate `kept`.
fn read(kept: Option<String>) -> Replacement {
    Replacement {
        replaced: false,
        compare: kept.as_deref().map(lemonfiber_core::companion::comparable),
        fingerprint: kept,
        consequence: "Every phone refuses it.".to_owned(),
        browsers: "A browser meets a new one.".to_owned(),
        device_keys: Some(vec!["pixel".to_owned()]),
        push_endpoints: Some(Vec::new()),
        offer: Some("1a2b3c4d".to_owned()),
        pairing: None,
        unpaired: None,
        rehearsed: false,
    }
}

/// Read, nothing is replaced and the cost comes first, then what phones pin, what is on
/// them, and the offer that answers it; answered, what a phone pins from now on and the
/// material each is paired again with.
#[test]
fn replacing_says_its_cost_before_and_its_new_certificate_after() {
    let kept = Some("ab".repeat(32));
    let asked = certificate(&read(kept.clone())).text();
    assert!(asked.starts_with("Nothing was replaced."), "{asked}");
    for part in [
        "Replacing it: Every phone refuses it.",
        "A browser meets a new one.",
        "Paired phones pin",
        "Device keys registered, on phones paired again: pixel.",
        "`lemonfiber companion certificate --offer 1a2b3c4d`",
    ] {
        assert!(asked.contains(part), "{part} in {asked}");
    }
    assert!(!asked.contains("Push endpoints"), "{asked}");

    let done = certificate(&Replacement {
        replaced: true,
        offer: None,
        pairing: Some(made(None)),
        ..read(kept)
    })
    .text();
    assert!(done.starts_with("The certificate was replaced."), "{done}");
    assert!(done.contains("A phone paired from now on pins"), "{done}");
    assert!(done.contains("Pair each phone again:"), "{done}");
    assert!(done.contains(&made(None).written), "{done}");
    assert!(!done.contains("--offer"), "{done}");

    let none = certificate(&Replacement {
        device_keys: None,
        unpaired: Some("nothing reaches it".to_owned()),
        ..read(None)
    })
    .text();
    for part in [
        "No certificate is kept, or the one kept cannot be read.",
        "Device keys registered could not be read.",
        "No pairing material could be made: nothing reaches it.",
    ] {
        assert!(none.contains(part), "{part} in {none}");
    }
}

/// Both answers reach their renderer from the one place every outcome is shaped.
#[test]
fn both_answers_are_shaped_by_their_own_renderer() {
    let report = made(None);
    assert_eq!(
        crate::render::shaped(&lemonfiber_core::app::Outcome::Pairing(report.clone())).text(),
        pairing(&report).text()
    );
    let replaced = Replacement {
        replaced: true,
        ..read(Some("ab".repeat(32)))
    };
    assert_eq!(
        crate::render::shaped(&lemonfiber_core::app::Outcome::Certificate(
            replaced.clone()
        ))
        .text(),
        certificate(&replaced).text()
    );
}

#[test]
fn what_the_surface_answers_itself_is_said_in_a_line() {
    let said = |outcome: &Outcome| crate::render::shaped(outcome).text();
    let heard = Heard {
        service: "sonarr".to_owned(),
    };
    assert!(said(&Outcome::Surfaced(
        lemonfiber_core::app::surfacing::Answer::Heard(heard)
    ))
    .contains("from sonarr"));
    let renewed = |rehearsed| Renewed {
        member: "ada".to_owned(),
        lasts_until: "2026-12-25".to_owned(),
        rehearsed,
    };
    let holds = said(&Outcome::Surfaced(
        lemonfiber_core::app::surfacing::Answer::Renewed(renewed(false)),
    ));
    assert!(
        holds.contains("ada's grant to play holds until 2026-12-25"),
        "{holds}"
    );
    assert!(!holds.contains("rehearsal"), "{holds}");
    let rehearsed = said(&Outcome::Surfaced(
        lemonfiber_core::app::surfacing::Answer::Renewed(renewed(true)),
    ));
    assert!(
        rehearsed.contains("A rehearsal renews nothing"),
        "{rehearsed}"
    );
    let closed = |closed| {
        said(&Outcome::Surfaced(
            lemonfiber_core::app::surfacing::Answer::Untuned(Untuned { closed }),
        ))
    };
    assert!(closed(1).contains("1 live stream closed"));
    assert!(closed(2).contains("2 live streams closed"));
}

#[test]
fn pairing_or_a_certificate_is_drawn_and_nothing_else() {
    assert_eq!(
        paired(&Outcome::Pairing(made(None))).text(),
        pairing(&made(None)).text()
    );
    assert!(paired(&Outcome::Playing(
        lemonfiber_core::model::PlayingReport::default()
    ))
    .text()
    .is_empty());
}
