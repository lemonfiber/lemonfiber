//! What is installed, as its listing says it.

use super::installed::listing;
use super::*;
use lemonfiber_core::instant::Instant;

#[test]
fn a_machine_with_no_plugins_says_so_rather_than_drawing_an_empty_heading() {
    let said = installs(&listing(Vec::new())).text();
    assert_eq!(said, "No plugins are installed.");
}

/// Where the configuration directory landed is the fact this record exists to
/// keep, so it is on the page rather than only in the document.
#[test]
fn the_listing_says_where_each_service_keeps_its_state_and_what_pins_it() {
    let said = installs(&listing(vec![recorded("komga", Some(household()))])).text();
    assert!(said.contains("One plugin is installed:"), "{said}");
    assert!(said.contains("komga 1.2.0"), "{said}");
    assert!(said.contains("config  /app/data"), "{said}");
    assert!(said.contains("sha256:4f53cda1"), "{said}");
    assert!(
        said.contains("the household, as comics, on port 25600"),
        "{said}"
    );
    assert!(said.contains("under Library"), "{said}");
    assert!(said.contains("library mounted"), "{said}");
}

#[test]
fn more_than_one_installed_is_counted_rather_than_listed_as_one() {
    let said = installs(&listing(vec![
        recorded("komga", Some(household())),
        recorded("plex", None),
    ]))
    .text();
    assert!(said.contains("2 plugins are installed:"), "{said}");
    assert!(said.contains("nothing — it publishes no port"), "{said}");
    assert_eq!(
        said.matches("library mounted").count(),
        1,
        "the service that does not mount the library said it did: {said}"
    );
}

/// Each installed plugin says, beneath its name, everything the record knows about
/// what it is doing — and a record that kept none of it says so rather than going
/// quiet.
#[test]
fn the_listing_says_what_each_plugin_is_doing() {
    let mut full = recorded("komga", None);
    full.from = "/srv/plugins/komga".to_owned();
    full.installed_at = Some(Instant::from_seconds(1_709_287_200));
    full.provides = vec!["media.serve".to_owned()];
    full.contributions = Vec::new();
    full.declared = lemonfiber_core::plugin::Declaration {
        upstream: "https://github.com/gotson/komga".to_owned(),
        license: "MIT".to_owned(),
        reviewed: false,
        claims: vec!["media.serve".to_owned(), "komga:kobo-sync".to_owned()],
        overrides: vec![Overriding {
            setting: "homepage.services".to_owned(),
            why: "Add its own entry".to_owned(),
        }],
        reaches: vec!["metadata.example.org".to_owned()],
        stops: Vec::new(),
        secrets: vec![lemonfiber_core::plugin::Secret {
            serves: None,
            id: "api-key".to_owned(),
            of: "komga".to_owned(),
            why: "Read the library counts".to_owned(),
            minted: false,
            was: None,
            needs: lemonfiber_manifest::container::choices::Needs::new(),
            needed_to_start: false,
            lapses_s: None,
            captured: false,
        }],
    };
    let said = installs(&Installs {
        demand: None,
        nonconforming: vec![
            lemonfiber_core::plugin::Nonconforming {
                plugin: "komga".to_owned(),
                capability: "media.serve".to_owned(),
                operation: "playing".to_owned(),
                why: "the answer did not read".to_owned(),
                at: Instant::from_seconds(1_791_576_000),
            },
            lemonfiber_core::plugin::Nonconforming {
                plugin: "elsewhere".to_owned(),
                capability: "identity.source".to_owned(),
                operation: "household".to_owned(),
                why: "not this plugin's".to_owned(),
                at: Instant::from_seconds(1_791_576_000),
            },
        ],
        proof: None,
        rehearsed: false,
        agreement: None,
        installed: vec![full, recorded("bare", None)],
        install: None,
        removal: None,
        update: None,
        substituted: vec![lemonfiber_core::plugin::Substituted {
            plugin: "komga".to_owned(),
            capability: "media.serve".to_owned(),
            service: "komga".to_owned(),
        }],
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    for expected in [
        "from       /srv/plugins/komga — unreviewed: nobody vouched for it",
        "installed  at 2024-03-01T10:00:00 UTC",
        "upstream   https://github.com/gotson/komga (MIT)",
        "claims     media.serve, komga:kobo-sync",
        "fills      media.serve",
        "stands in  komga fills media.serve, because you chose it",
        "outside    media.serve playing at 2026-10-09T20:00:00 UTC: the answer did not read — it \
         fills none of media.serve until a proof it passes clears this",
        "may change homepage.services — Add its own entry",
        "reaches    metadata.example.org",
        "holds      api-key for komga — Read the library counts",
        "from       not recorded — unreviewed",
        "installed  at a moment the record does not hold",
    ] {
        assert!(
            said.contains(expected),
            "{expected:?} missing from:\n{said}"
        );
    }
    assert!(!said.contains("not this plugin's"));
}

/// A reviewed plugin says so and what signed it, and one row it adds is counted in the
/// singular.
#[test]
fn a_reviewed_plugin_says_so_and_one_row_reads_as_one() {
    let mut one = recorded("komga", None);
    one.declared.reviewed = true;
    "the lemonfiber-plugins catalogue key (sha256:ab12)".clone_into(&mut one.signed);
    one.contributions = serde_json::from_str(
        r#"[{"at":"doctor.remedy","id":"komga:a","for":"komga:b","why":"w","action":"a"}]"#,
    )
    .unwrap_or_default();
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        installed: vec![one],
        install: None,
        removal: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(
        said.contains(
            "— reviewed: from the catalogue, signed by the lemonfiber-plugins catalogue key \
             (sha256:ab12)"
        ),
        "{said}"
    );
    assert!(said.contains("adds       1 row to registers"), "{said}");
}

/// A plugin from a git source is said with the commit it was installed at.
#[test]
fn a_plugin_from_a_git_source_is_said_with_its_commit() {
    let one = Installed {
        from: "https://example.org/plugin-komga".to_owned(),
        revision: "8fa05ba718f70624f2c122f8c0371d47e6c90d0e".to_owned(),
        ..recorded("komga", Some(household()))
    };
    let said = installs(&listing(vec![one])).text();

    assert!(
        said.contains("from       https://example.org/plugin-komga at 8fa05ba718f7 — unreviewed"),
        "{said}"
    );
}

/// Each image an install checked is listed with what it was vouched for, an unproven
/// one with why and never as signed.
#[test]
fn each_image_is_listed_with_what_the_install_made_of_it() {
    let vouch = |service: &str, held| lemonfiber_core::plugin::Vouch {
        service: service.to_owned(),
        image: format!("example.invalid/{service}"),
        digest: "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
            .to_owned(),
        held,
        built_on: None,
    };
    let one = Installed {
        images: vec![
            vouch(
                "komga",
                lemonfiber_core::plugin::Provenance::Signed {
                    by: "komga's catalogue key 1".to_owned(),
                },
            ),
            vouch(
                "komga-sidecar",
                lemonfiber_core::plugin::Provenance::Unproven {
                    why: "the registry offers no signature for it".to_owned(),
                },
            ),
        ],
        ..recorded("komga", Some(household()))
    };
    let said = installs(&listing(vec![one])).text();

    assert!(
        said.contains("image      komga signed by komga's catalogue key 1"),
        "{said}"
    );
    assert!(
        said.contains(
            "image      komga-sidecar unproven — the registry offers no signature for it"
        ),
        "{said}"
    );
}

/// A plugin whose source cannot be fetched is said to be one nobody can update, and one
/// nobody asked about says why; one that answered is not mentioned.
#[test]
fn a_source_that_cannot_be_fetched_is_said_to_leave_the_plugin_unupdatable() {
    let standing = |plugin: &str, standing| lemonfiber_core::plugin::Sourced {
        plugin: plugin.to_owned(),
        from: String::new(),
        standing,
    };
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        installed: vec![
            recorded("komga", None),
            recorded("kuma", None),
            recorded("calibre", None),
        ],
        install: None,
        removal: None,
        update: None,
        substituted: Vec::new(),
        sources: vec![
            standing(
                "komga",
                lemonfiber_core::plugin::Fetchable::Unreachable {
                    why: "fatal: repository not found".to_owned(),
                },
            ),
            standing(
                "kuma",
                lemonfiber_core::plugin::Fetchable::Unasked {
                    why: "fetching from a git source is switched off".to_owned(),
                },
            ),
            standing("calibre", lemonfiber_core::plugin::Fetchable::Reachable),
        ],
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();

    assert!(
        said.contains(
            "source     cannot be fetched, so it cannot be updated: fatal: repository not found"
        ),
        "{said}"
    );
    assert!(
        said.contains("source     not asked: fetching from a git source is switched off"),
        "{said}"
    );
    assert_eq!(said.matches("    source     ").count(), 2, "{said}");
}

#[test]
fn an_answer_kept_against_a_plugin_is_named_with_when_why_and_what_it_stops() {
    let said = installs(&Installs {
        demand: None,
        nonconforming: vec![lemonfiber_core::plugin::Nonconforming {
            plugin: "komga".to_owned(),
            capability: "media.serve".to_owned(),
            operation: "holdings".to_owned(),
            why: "the answer did not read".to_owned(),
            at: Instant::from_seconds(1_792_742_400),
        }],
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![recorded("komga", Some(household()))],
        install: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(
        said.contains(
            "outside    media.serve holdings at 2026-10-23T08:00:00 UTC: the answer did not read"
        ),
        "{said}"
    );
    assert!(said.contains("it fills none of media.serve"), "{said}");
}
