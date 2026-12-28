//! What is installed, and what an install and its rehearsal say.

use super::*;
use lemonfiber_core::instant::Instant;

/// A listing of `installed`, with nothing else on the page.
pub(super) fn listing(installed: Vec<Installed>) -> Installs {
    Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed,
        install: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    }
}

/// One declared override, as the report states it.
fn override_of() -> Overriding {
    Overriding {
        setting: "seerr.settings".to_owned(),
        why: "a request for a comic has to reach the library that holds comics".to_owned(),
    }
}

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

#[test]
fn an_install_leads_with_what_it_recorded_and_says_what_it_joined() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![one.clone()],
        install: Some(Box::new(install(one, true))),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    })
    .text();
    assert!(said.starts_with("Installed komga 1.2.0:"), "{said}");
    assert!(said.contains("One plugin is installed:"), "{said}");
    assert!(!said.contains("Nothing was written"), "{said}");
}

/// The container is shown with the install, and it is the one the core writes.
///
/// Asserted against the core's own answer rather than against a copy of the text,
/// so this holds the renderer to showing what is generated rather than to a
/// second rendering of it that could drift. What is checked here is the framing —
/// that each line arrives indented under the install, under a heading saying what
/// it is — because that is this renderer's share of the answer and the rest is
/// the generator's.
#[test]
fn the_install_shows_the_container_that_is_written_for_it() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![one.clone()],
        install: Some(Box::new(install(one.clone(), true))),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    })
    .text();
    assert!(
        said.contains("The container lemonfiber writes for it"),
        "{said}"
    );
    for line in one.preview().lines() {
        assert!(said.contains(&format!("      {line}")), "{line} in {said}");
    }
    assert!(said.contains("      services:"), "{said}");
}

/// A rehearsal is shown the same container the real run is.
///
/// What installing decides is what a rehearsal settles, so a rehearsal that
/// showed less of it would be a rehearsal of something else — and the one an
/// operator most wants the container for is the one before anything is written.
#[test]
fn a_rehearsal_is_shown_the_same_container_the_install_is() {
    let one = recorded("komga", Some(household()));
    let shown = |recorded: bool| {
        installs(&Installs {
            demand: None,
            nonconforming: Vec::new(),
            proof: None,
            rehearsed: false,
            agreement: None,
            removal: None,
            installed: Vec::new(),
            install: Some(Box::new(install(one.clone(), recorded))),
            update: None,
            substituted: Vec::new(),
            sources: Vec::new(),
            unvetted: None,
            guards: Vec::new(),
            unproxied: false,
        })
        .text()
    };
    let written = one.preview();
    for line in written.lines() {
        let indented = format!("      {line}");
        assert!(shown(false).contains(&indented), "{line}");
        assert!(shown(true).contains(&indented), "{line}");
    }
}

/// The three accounts a rehearsal owes: where every change lands, what has to
/// hold, and what of the stack's it would change. Each in the tense of a run that
/// has not happened.
#[test]
fn a_rehearsal_states_every_change_every_proof_and_every_override() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(Install {
            changes: writes(),
            proofs: vec![proof()],
            overrides: vec![override_of()],
            ..install(one, false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    })
    .text();
    assert!(
        said.contains("What it would put on this machine:"),
        "{said}"
    );
    assert!(
        said.contains("a directory  /opt/lemonfiber/stack/config/komga"),
        "{said}"
    );
    assert!(
        said.contains("a document   /opt/lemonfiber/stack/compose/plugins/komga.yml"),
        "{said}"
    );
    assert!(said.contains("What would have to hold for it:"), "{said}");
    assert!(said.contains("answers — the library API answers"), "{said}");
    assert!(
        said.contains("asks GET /api/v1/libraries, of komga"),
        "{said}"
    );
    assert!(
        said.contains("What of the stack's it would change, which is all it may:"),
        "{said}"
    );
    assert!(said.contains("seerr.settings"), "{said}");
}

/// An adapter service's key is named by the file it lands in, and the line ends at
/// the path: a rehearsal has no key to show, and an install shows none.
#[test]
fn a_rehearsal_names_an_adapter_services_key_file_and_nothing_of_the_key() {
    let mut one = recorded("komga", Some(household()));
    for service in &mut one.services {
        service.speaks = vec!["library.curate@1".to_owned()];
        service.listens = Some(25600);
    }
    let key = "/opt/lemonfiber/stack/config/komga/lemonfiber.key";
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(Install {
            changes: vec![
                Changing {
                    path: key.to_owned(),
                    puts: Puts::Key,
                    placeholders: Vec::new(),
                },
                Changing {
                    path: "/home/op/.config/lemonfiber/env/komga.env".to_owned(),
                    puts: Puts::Secrets,
                    placeholders: Vec::new(),
                },
                Changing {
                    path: "/opt/lemonfiber/stack/config/komga/application.yml".to_owned(),
                    puts: Puts::Starting,
                    placeholders: Vec::new(),
                },
                Changing {
                    path: "/opt/lemonfiber/stack/config/komga-adapter/upstream.json".to_owned(),
                    puts: Puts::Upstream,
                    placeholders: Vec::new(),
                },
            ],
            ..install(one, false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    })
    .text();
    let keyed = said
        .lines()
        .filter(|line| line.contains("lemonfiber.key"))
        .map(str::trim)
        .collect::<Vec<&str>>();
    assert_eq!(keyed, [format!("a key        {key}")], "{said}");
    assert!(
        said.contains("secrets file /home/op/.config/lemonfiber/env/komga.env"),
        "{said}"
    );
    assert!(
        said.contains("a file       /opt/lemonfiber/stack/config/komga/application.yml"),
        "{said}"
    );
    assert!(
        said.contains("credentials  /opt/lemonfiber/stack/config/komga-adapter/upstream.json"),
        "{said}"
    );
}

/// The same three, in the tense of a run that happened. A rehearsal that said
/// more or less than the install would be a rehearsal of something else.
#[test]
fn an_install_states_the_same_three_in_the_past_tense() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: vec![one.clone()],
        install: Some(Box::new(Install {
            changes: writes(),
            proofs: vec![proof()],
            overrides: vec![override_of()],
            ..install(one, true)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    })
    .text();
    assert!(said.contains("What it put on this machine:"), "{said}");
    assert!(said.contains("What had to hold for it:"), "{said}");
    assert!(
        said.contains("What of the stack's it changed, which is all it may:"),
        "{said}"
    );
}

/// A plugin that proves nothing and changes nothing of the stack's says both,
/// rather than heading two lists with nothing under them. The second of those is
/// the common case and the one an operator most wants stated.
#[test]
fn a_plugin_that_proves_nothing_and_overrides_nothing_says_so() {
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(Install {
            changes: writes(),
            ..install(recorded("komga", Some(household())), false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    })
    .text();
    assert!(
        said.contains("It declares no proof, so nothing about it was established."),
        "{said}"
    );
    assert!(
        said.contains("It changes nothing the stack ships, and may not."),
        "{said}"
    );
    assert!(!said.contains("would have to hold"), "{said}");
    assert!(
        !said.contains("would change, which is all it may"),
        "{said}"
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
        unproxied: false,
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

/// A secret only the operator holds that the plugin's adapter runs without is named with
/// what it is for and what gives it, by the install and by the plugin's own page alike;
/// one nothing is handed is only said to be held.
#[test]
fn what_an_adapter_runs_without_is_named_with_why_and_the_command_that_gives_it() {
    let mut would = recorded("komga", None);
    let secret = |id: &str| lemonfiber_core::plugin::Secret {
        serves: None,
        id: id.to_owned(),
        of: "komga".to_owned(),
        why: "Announce to your trackers".to_owned(),
        minted: false,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        needed_to_start: false,
        lapses_s: None,
        captured: false,
    };
    would.declared.secrets = vec![secret("tracker-keys"), secret("unhanded")];
    for placed in &mut would.services {
        placed
            .upstream
            .insert("tracker_keys".to_owned(), "tracker-keys".to_owned());
    }
    let service = would
        .services
        .first()
        .map(|placed| placed.service.clone())
        .unwrap_or_default();
    let said = super::super::answering::offered(&would).text();
    assert!(
        said.contains("What only you hold, which it runs without until you give it:"),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "tracker-keys, for {service} — Announce to your trackers"
        )),
        "{said}"
    );
    assert!(
        said.contains("lemonfiber settings secret komga:tracker-keys"),
        "{said}"
    );
    assert!(!said.contains("unhanded"), "{said}");
    let listed = installs(&listing(vec![would])).text();
    assert!(
        listed.contains(
            "runs without tracker-keys until you give it, with lemonfiber settings secret \
             komga:tracker-keys"
        ),
        "{listed}"
    );
    assert!(!listed.contains("runs without unhanded"), "{listed}");
    assert!(super::super::answering::offered(&recorded("bare", None))
        .text()
        .is_empty());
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
        unproxied: false,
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

/// A rehearsal says it was not written in the same breath as what it settled.
/// An operator who reads only the first half must not read it as done.
#[test]
fn a_rehearsed_install_says_it_would_and_says_nothing_was_written() {
    let one = recorded("komga", Some(household()));
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: true,
        agreement: None,
        removal: None,
        installed: vec![one.clone()],
        install: Some(Box::new(install(one, false))),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    })
    .text();
    assert!(said.starts_with("Would install komga 1.2.0:"), "{said}");
    assert!(
        said.contains("Nothing was written, because this was a rehearsal."),
        "{said}"
    );
}

/// A plugin nobody reviewed is said to be one by the install itself, in every tense,
/// rather than only by the listing a rehearsal leaves it out of.
#[test]
fn an_install_says_where_the_plugin_came_from_and_that_nobody_vouched_for_it() {
    let one = Installed {
        from: "/home/ana/komga".to_owned(),
        ..recorded("komga", Some(household()))
    };
    for recorded in [false, true] {
        let said = installs(&Installs {
            demand: None,
            nonconforming: Vec::new(),
            proof: None,
            rehearsed: false,
            agreement: None,
            removal: None,
            installed: Vec::new(),
            install: Some(Box::new(install(one.clone(), recorded))),
            update: None,
            substituted: Vec::new(),
            sources: Vec::new(),
            unvetted: None,
            guards: Vec::new(),
            unproxied: false,
        })
        .text();
        let header = said.lines().nth(1).unwrap_or_default();
        assert_eq!(
            header, "    from /home/ana/komga — unreviewed: nobody vouched for it",
            "{said}"
        );
    }
}

/// A rehearsal on a machine with nothing on it says so, rather than heading a
/// list of none — and never counts the plugin it did not install.
#[test]
fn a_rehearsed_install_on_an_empty_machine_still_says_none_are_installed() {
    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: true,
        agreement: None,
        removal: None,
        installed: Vec::new(),
        install: Some(Box::new(install(
            recorded("komga", Some(household())),
            false,
        ))),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unproxied: false,
    })
    .text();
    assert!(
        said.contains("Nothing was written, because this was a rehearsal."),
        "{said}"
    );
    assert!(said.contains("No plugins are installed."), "{said}");
    assert!(!said.contains("is installed:"), "{said}");
}

/// Through the dispatcher rather than by calling this module, because what the
/// terminal draws is what the printer chose for the outcome.
#[test]
fn the_printer_reaches_this_renderer_for_this_outcome() {
    let drawn = crate::render::shaped(&lemonfiber_core::app::Outcome::Plugins(Installs {
        demand: None,
        nonconforming: Vec::new(),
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
        unproxied: false,
    }))
    .text();
    assert!(drawn.contains("komga 1.2.0"), "{drawn}");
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
        unproxied: false,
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
        unproxied: false,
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
