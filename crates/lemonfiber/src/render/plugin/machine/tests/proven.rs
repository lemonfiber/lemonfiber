//! What each proof and each check came to.

use super::*;
use lemonfiber_core::instant::Instant;

/// A proof whose service the manifest never settled says nothing about one,
/// rather than naming whichever came first.
#[test]
fn a_proof_that_settles_no_service_is_shown_without_one() {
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
            proofs: vec![Proving {
                of: None,
                ..proof()
            }],
            ..install(recorded("komga", Some(household())), false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    })
    .text();
    assert!(said.contains("asks GET /api/v1/libraries"), "{said}");
    assert!(!said.contains(", of "), "{said}");
}

/// A run that asked says what each proof came to and what answered it, so a reader
/// cannot take a verdict reached against a service for one reached against a
/// recording or the other way round.
#[test]
fn an_install_that_asked_says_what_each_proof_came_to_and_what_answered() {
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
            proofs: vec![Proving {
                came_to: Some(Verdict::Passed),
                ..proof()
            }],
            against: Some(Evidence::Service),
            ..install(one, true)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    })
    .text();
    assert!(said.contains("held"), "{said}");
    assert!(
        said.contains("Asked of the service itself, running on this machine."),
        "{said}"
    );
}

/// A proof that did not hold says every way it did not, and one that established
/// nothing says what stopped it. *Could not be run* on its own sends an operator
/// looking for which of a dozen things happened.
#[test]
fn a_proof_that_failed_says_how_and_one_that_established_nothing_says_why() {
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
            proofs: vec![
                Proving {
                    proof: "answers".to_owned(),
                    came_to: Some(Verdict::Failed {
                        faults: vec!["status was 503, not 200".to_owned()],
                    }),
                    ..proof()
                },
                Proving {
                    proof: "listens".to_owned(),
                    came_to: Some(Verdict::Unproven {
                        why: "nothing answered on port 25600".to_owned(),
                    }),
                    ..proof()
                },
                Proving {
                    proof: "owned".to_owned(),
                    came_to: Some(Verdict::FailingAsDeclared {
                        declared: vec![lemonfiber_core::plugin::FailingAsDeclared {
                            fixture: "fixtures/unclaimed.json".to_owned(),
                            constraint: lemonfiber_core::plugin::Constraint::Json,
                            place: Some("/claimed".to_owned()),
                            held: "false".to_owned(),
                            reason: "nobody has claimed it".to_owned(),
                        }],
                    }),
                    ..proof()
                },
                Proving {
                    proof: "claimed".to_owned(),
                    came_to: Some(Verdict::Open {
                        why: "nobody holds Plex, and claiming it takes plex:claim-code".to_owned(),
                    }),
                    ..proof()
                },
            ],
            against: Some(Evidence::Service),
            ..install(one, false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    })
    .text();
    assert!(
        said.contains("did not hold: status was 503, not 200"),
        "{said}"
    );
    assert!(
        said.contains("established nothing: nothing answered on port 25600"),
        "{said}"
    );
    assert!(
        said.contains(
            "did not hold, as its manifest declares: fixtures/unclaimed.json fails json at \
             /claimed, holding false: nobody has claimed it"
        ),
        "{said}"
    );
    assert!(
        said.contains(
            "held, and left open: nobody holds Plex, and claiming it takes plex:claim-code"
        ),
        "{said}"
    );
}

/// A finding under a named check, in the doctor's own shape.
fn found(check: &str, verdict: Checked) -> Finding {
    Finding {
        check: check.to_owned(),
        category: Category::Network,
        title: format!("what {check} establishes"),
        service: None,
        service_name: None,
        caused_by: None,
        said: None,
        onset: None,
        verdict,
        origin: lemonfiber_core::origin::Origin::Bundled,
        disruptive: None,
    }
}

/// A diagnosis with words on it, at either height.
fn wrong(summary: &str) -> lemonfiber_error::Problem {
    lemonfiber_error::Problem::new(
        lemonfiber_error::Code::new("TEST-1"),
        summary,
        "The thing did not happen",
        lemonfiber_error::Remedy::new("Try again"),
    )
}

/// An install the checks were content with says so, because an empty list under a
/// heading reads as the checking having failed rather than as it having found
/// nothing.
#[test]
fn an_install_the_checks_were_content_with_says_so_rather_than_showing_nothing() {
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
            verified: Some(Verification {
                broke: Vec::new(),
                unsettled: Vec::new(),
            }),
            ..install(one, true)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    })
    .text();
    assert!(
        said.contains("What the stack's own checks made of it:"),
        "{said}"
    );
    assert!(
        said.contains("Nothing it broke: every check that held before it holds after it."),
        "{said}"
    );
}

/// A check the install made worse is shown at both readings, because *failing* on
/// its own is what gets a plugin blamed for a machine that was already like that.
#[test]
fn a_check_the_install_made_worse_is_shown_at_both_readings() {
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
            verified: Some(Verification {
                broke: vec![lemonfiber_core::plugin::Changed {
                    now: found(
                        "network.bindings",
                        Checked::Fail(wrong("two services answer on 8096")),
                    ),
                    before: Some(Checked::Pass { note: None }),
                }],
                unsettled: vec![
                    lemonfiber_core::plugin::Changed {
                        now: found(
                            "providers.usenet",
                            Checked::Unverified {
                                reason: "nothing answered".to_owned(),
                                remedy: lemonfiber_error::Remedy::new("Try again"),
                            },
                        ),
                        before: Some(Checked::Pass { note: None }),
                    },
                    lemonfiber_core::plugin::Changed {
                        now: lemonfiber_core::doctor::Finding {
                            service: Some("komga".to_owned()),
                            ..found(
                                "network.firewall",
                                Checked::Warn(wrong("a firewall rule may not apply to its port")),
                            )
                        },
                        before: Some(Checked::Pass { note: None }),
                    },
                ],
            }),
            ..install(one, false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    })
    .text();
    assert!(
        said.contains("network.bindings — what network.bindings establishes"),
        "{said}"
    );
    assert!(said.contains("was  passing"), "{said}");
    assert!(
        said.contains("now  failing: two services answer on 8096"),
        "{said}"
    );
    assert!(
        said.contains("providers.usenet: nothing could be told either way"),
        "{said}"
    );
    assert!(
        said.contains("could not be told: nothing answered"),
        "{said}"
    );
    assert!(
        said.contains(
            "network.firewall on komga, a service it brings: a firewall rule may not apply to \
             its port — reported, and not counted against the install"
        ),
        "{said}"
    );
}

/// Every way a check can read has a sentence, and the one that produced no finding
/// at all is not called *passing* — the two decide alike and are not the same thing
/// to have read.
#[test]
fn every_way_a_check_can_read_has_a_sentence_of_its_own() {
    assert_eq!(stood(None), "nothing was raised");
    assert_eq!(stood(Some(&Checked::Pass { note: None })), "passing");
    assert_eq!(
        stood(Some(&Checked::Skipped {
            reason: "not asked for".to_owned()
        })),
        "not asked: not asked for"
    );
    assert_eq!(
        stood(Some(&Checked::Warn(wrong("it is close")))),
        "a warning: it is close"
    );
    assert_eq!(
        stood(Some(&Checked::Fail(wrong("it broke")))),
        "failing: it broke"
    );
    assert_eq!(
        stood(Some(&Checked::Unverified {
            reason: "nothing answered".to_owned(),
            remedy: lemonfiber_error::Remedy::new("Try again"),
        })),
        "could not be told: nothing answered"
    );
}

/// A rehearsal says nothing about the checks at all, because it took no reading.
#[test]
fn a_rehearsal_says_nothing_about_the_stacks_own_checks() {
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
            verified: None,
            ..install(one, false)
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    })
    .text();
    assert!(!said.contains("the stack's own checks"), "{said}");
}

/// What an install would leave contested is said before it happens, with every
/// claimant and how to settle it — and nothing at all is said where it contests
/// nothing, which is the common case.
#[test]
fn an_install_that_would_contest_an_ask_says_so_and_one_that_would_not_is_silent() {
    let one = recorded("komga", None);
    let quiet = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        installed: Vec::new(),
        install: Some(Box::new(install(one.clone(), false))),
        removal: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    })
    .text();
    assert!(!quiet.contains("until you choose"), "{quiet}");

    let said = installs(&Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        installed: Vec::new(),
        install: Some(Box::new(Install {
            asks: Vec::new(),
            contests: vec![lemonfiber_core::wiring::Contest {
                by: "seerr".to_owned(),
                capability: "identity.source".to_owned(),
                claimants: vec!["jellyfin".to_owned(), "komga (plugin komga)".to_owned()],
                now: Some(candidate("jellyfin", "Jellyfin")),
                goes_on: false,
                stops: false,
                candidates: vec![
                    candidate("jellyfin", "Jellyfin"),
                    candidate("komga", "Komga"),
                ],
            }],
            ..install(one, false)
        })),
        removal: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    })
    .text();
    assert!(
        said.contains("What nothing would do until you choose:"),
        "{said}"
    );
    assert!(
        said.contains("identity.source, asked for by seerr"),
        "{said}"
    );
    assert!(
        said.contains("Jellyfin does this now and would stop"),
        "{said}"
    );
    for service in ["jellyfin", "komga"] {
        assert!(
            said.contains(&format!(
                "lemonfiber wiring fill identity.source {service}\n"
            )),
            "{said}"
        );
    }

    let done = super::super::contesting(
        &[lemonfiber_core::wiring::Contest {
            by: "seerr".to_owned(),
            capability: "identity.source".to_owned(),
            claimants: Vec::new(),
            now: Some(candidate("jellyfin", "Jellyfin")),
            goes_on: false,
            stops: false,
            candidates: Vec::new(),
        }],
        true,
    )
    .text();
    assert!(
        done.contains("What nothing does until you choose:"),
        "{done}"
    );
    assert!(done.contains("Jellyfin did this and has stopped"), "{done}");
}

/// What runs inside the network of a guard a second one contests is said to stop, and the
/// guard that stands is not.
#[test]
fn what_runs_behind_a_contested_guard_is_said_to_stop_until_one_is_chosen() {
    let contest = lemonfiber_core::wiring::Contest {
        by: "client".to_owned(),
        capability: "network.egress-guard".to_owned(),
        claimants: Vec::new(),
        now: Some(candidate("tunnel", "The tunnel")),
        goes_on: false,
        stops: true,
        candidates: vec![
            candidate("tunnel", "The tunnel"),
            candidate("other", "Other"),
        ],
    };
    for (recorded, stops) in [(false, "client would stop"), (true, "client stopped")] {
        let said = super::super::contesting(std::slice::from_ref(&contest), recorded).text();
        assert!(
            said.contains(&format!("{stops} until you choose")),
            "{said}"
        );
        assert!(
            said.contains("wiring fill network.egress-guard other"),
            "{said}"
        );
        assert!(!said.contains("The tunnel"), "{said}");
    }
}

/// A guard of the media server's streams a second one contests is not said to stop.
#[test]
fn a_contested_guard_is_said_to_go_on_and_to_take_no_change() {
    let contest = lemonfiber_core::wiring::Contest {
        by: "lemonfiber".to_owned(),
        capability: "stream.guard".to_owned(),
        claimants: Vec::new(),
        now: Some(candidate("door", "The door")),
        goes_on: true,
        stops: false,
        candidates: vec![candidate("door", "The door"), candidate("gate", "Gate")],
    };
    for (recorded, heading) in [
        (false, "What would take no change until you choose:"),
        (true, "What takes no change until you choose:"),
    ] {
        let said = super::super::contesting(std::slice::from_ref(&contest), recorded).text();
        assert!(said.contains(heading), "{said}");
        assert!(
            said.contains("The door goes on as it was last told"),
            "{said}"
        );
        assert!(said.contains("wiring fill stream.guard gate"), "{said}");
        for untrue in ["What nothing", "stop"] {
            assert!(!said.contains(untrue), "{untrue}: {said}");
        }
    }
}

/// `service` as it can be chosen, by what people call it.
fn candidate(service: &str, called: &str) -> lemonfiber_core::wiring::Candidate {
    lemonfiber_core::wiring::Candidate {
        service: service.to_owned(),
        called: called.to_owned(),
    }
}

/// Both sides of what a plugin can do and another goes on doing are said, with the whole
/// command, and that nothing does it only where the other is known not to run.
#[test]
fn what_a_plugin_stands_by_for_names_both_sides_and_the_command_that_chooses_it() {
    let said = |running: Option<bool>| {
        super::super::wired::standing_by(&[lemonfiber_core::wiring::StandingBy {
            capability: "proxy.front".to_owned(),
            candidate: candidate("traefik-adapter", "Traefik"),
            filler: candidate("caddy-adapter", "Caddy"),
            running,
        }])
        .text()
    };

    for running in [None, Some(true)] {
        let text = said(running);
        assert!(
            text.contains("What it can do, and does nothing for until you choose it:"),
            "{text}"
        );
        assert!(
            text.contains("proxy.front, which Caddy goes on doing"),
            "{text}"
        );
        assert!(
            text.contains("lemonfiber wiring fill proxy.front traefik-adapter"),
            "{text}"
        );
        assert!(!text.contains("not running"), "{text}");
    }
    let stopped = said(Some(false));
    assert!(
        stopped.contains(
            "Caddy is not running, so nothing does this until you start Caddy or choose Traefik"
        ),
        "{stopped}"
    );
    assert!(super::super::wired::standing_by(&[]).text().is_empty());
}

/// One ask a plugin's service makes, settled as given and reaching `services`.
fn asked(
    settled: lemonfiber_core::wiring::Settled,
    services: &[&str],
) -> lemonfiber_core::wiring::Wired {
    lemonfiber_core::wiring::Wired {
        by: "subfinder".to_owned(),
        origin: lemonfiber_core::origin::Origin::Plugin {
            named: "komga".to_owned(),
        },
        reaches: lemonfiber_core::wiring::Reaches::Asked {
            native: None,
            files: None,
            capability: "library.curate".to_owned(),
            services: services.iter().map(|one| (*one).to_owned()).collect(),
            settled,
            origins: services
                .iter()
                .map(|one| ((*one).to_owned(), lemonfiber_core::origin::Origin::Bundled))
                .collect(),
            media_types: Vec::new(),
        },
    }
}

#[test]
fn an_install_says_what_its_services_would_ask_for_and_one_asking_nothing_is_silent() {
    let one = recorded("komga", None);
    let reading = |asks| {
        installs(&Installs {
            demand: None,
            nonconforming: Vec::new(),
            proof: None,
            rehearsed: false,
            agreement: None,
            installed: Vec::new(),
            install: Some(Box::new(Install {
                asks,
                ..install(one.clone(), false)
            })),
            removal: None,
            update: None,
            substituted: Vec::new(),
            sources: Vec::new(),
            unvetted: None,
            guards: Vec::new(),
            unsettled: Vec::new(),
            watched: None,
            unproxied: false,
        })
        .text()
    };
    let quiet = reading(Vec::new());
    assert!(!quiet.contains("would ask"), "{quiet}");

    let said = reading(vec![asked(
        lemonfiber_core::wiring::Settled::Each,
        &["sonarr", "radarr"],
    )]);
    assert!(said.contains("What it would ask for:"), "{said}");
    assert!(
        said.contains(
            "subfinder asks for library.curate, reaching sonarr (bundled), radarr (bundled)"
        ),
        "{said}"
    );
    assert!(said.contains("every service that fills it"), "{said}");

    let done = super::super::asking(
        &[asked(lemonfiber_core::wiring::Settled::Unfilled, &[])],
        true,
    )
    .text();
    assert!(done.contains("What it asks for:"), "{done}");
    assert!(done.contains("reaching nothing"), "{done}");

    let named = super::super::asking(
        &[lemonfiber_core::wiring::Wired {
            reaches: lemonfiber_core::wiring::Reaches::ByName {
                service: "sonarr".to_owned(),
                why: String::new(),
            },
            ..asked(lemonfiber_core::wiring::Settled::Outright, &[])
        }],
        false,
    )
    .text();
    assert!(
        named.contains("subfinder is wired to sonarr by name"),
        "{named}"
    );
}

/// Proving `komga` again, asked or only read, with one answer kept against it.
fn proved_again(asked: bool, cleared: bool) -> Installs {
    Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: Some(lemonfiber_core::plugin::Reproof {
            plugin: "komga".to_owned(),
            proofs: vec![proof()],
            kept: vec![lemonfiber_core::plugin::Nonconforming {
                plugin: "komga".to_owned(),
                capability: "media.serve".to_owned(),
                operation: "holdings".to_owned(),
                why: "the answer did not read".to_owned(),
                at: Instant::from_seconds(1_791_576_000),
            }],
            asked,
            cleared,
        }),
        rehearsed: false,
        agreement: Some("a-reading".to_owned()),
        removal: None,
        installed: Vec::new(),
        install: None,
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
    }
}

#[test]
fn proving_again_says_what_it_would_ask_and_what_it_came_to() {
    for (asked, cleared, opening, closing) in [
        (
            false,
            false,
            "Would prove komga:",
            "A pass clears every answer kept",
        ),
        (
            true,
            true,
            "Proved komga:",
            "Every answer kept against it is cleared",
        ),
        (
            true,
            false,
            "Did not prove komga:",
            "What is kept against it stays",
        ),
    ] {
        let said = installs(&proved_again(asked, cleared)).text();
        for expected in [
            opening,
            closing,
            "kept       media.serve holdings at 2026-10-09T20:00:00 UTC: the answer did not read",
            "answers — the library API answers",
        ] {
            assert!(
                said.contains(expected),
                "{expected:?} missing from:\n{said}"
            );
        }
        assert_eq!(said.contains("--offer a-reading"), !asked, "{said}");
    }
}
