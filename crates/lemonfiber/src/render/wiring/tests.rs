use super::{substituted, wired};
use lemonfiber_core::model::{SubstitutionReport, WiringReport};
use lemonfiber_core::origin::Origin;
use lemonfiber_core::wiring::{Reaches, Settled, Substitution, Unfilled, Whose, Wired};

/// A link asking for a capability, settled as given, reaching the stack's own.
fn asking(by: &str, capability: &str, services: &[&str], settled: Settled) -> Wired {
    Wired {
        by: by.to_owned(),
        origin: lemonfiber_core::origin::Origin::Bundled,
        reaches: Reaches::Asked {
            native: None,
            files: None,
            capability: capability.to_owned(),
            services: services.iter().map(|one| (*one).to_owned()).collect(),
            settled,
            origins: services
                .iter()
                .map(|one| ((*one).to_owned(), Origin::Bundled))
                .collect(),
            media_types: Vec::new(),
        },
    }
}

/// The rendered listing, as one string.
fn shown(report: &WiringReport) -> String {
    wired(report).text()
}

/// An ask reads as an ask: what asked, what for, and what answers.
#[test]
fn an_ask_names_the_capability_rather_than_the_service_it_reaches() {
    let said = shown(&WiringReport {
        wired: vec![asking(
            "seerr",
            "identity.source",
            &["jellyfin"],
            Settled::Outright,
        )],
        unfilled: Vec::new(),
    });
    assert!(said.contains("seerr asks for identity.source"), "{said}");
    assert!(said.contains("reaches  jellyfin (bundled)"), "{said}");
}

#[test]
fn an_ask_in_an_upstreams_own_api_names_the_api_after_the_capability() {
    let mut link = asking(
        "finder",
        "library.curate",
        &["series-upstream"],
        Settled::Outright,
    );
    if let Reaches::Asked { native, .. } = &mut link.reaches {
        *native = Some(lemonfiber_core::wiring::Apis::one("servarr"));
    }
    let said = shown(&WiringReport {
        wired: vec![link],
        unfilled: Vec::new(),
    });
    assert!(
        said.contains("finder asks for library.curate in servarr"),
        "{said}"
    );
}

#[test]
fn a_plugins_ask_names_the_plugin_beside_the_service_that_asks() {
    let said = shown(&WiringReport {
        wired: vec![Wired {
            origin: lemonfiber_core::origin::Origin::Plugin {
                named: "subfinder".to_owned(),
            },
            ..asking("subs", "library.curate", &["sonarr"], Settled::Each)
        }],
        unfilled: Vec::new(),
    });
    assert!(
        said.contains("subs (plugin subfinder) asks for library.curate"),
        "{said}"
    );
}

/// A service a plugin brought is named as the plugin's beside the name, and one the
/// answer gives no origin for says so rather than reading as this build's own.
#[test]
fn what_an_ask_reaches_says_where_each_service_came_from() {
    let link = Wired {
        by: "seerr".to_owned(),
        origin: lemonfiber_core::origin::Origin::Bundled,
        reaches: Reaches::Asked {
            native: None,
            files: None,
            capability: "media.serve".to_owned(),
            services: vec!["kavita".to_owned(), "stray".to_owned()],
            settled: Settled::Each,
            origins: std::iter::once((
                "kavita".to_owned(),
                Origin::Plugin {
                    named: "kavita".to_owned(),
                },
            ))
            .collect(),
            media_types: Vec::new(),
        },
    };
    let said = shown(&WiringReport {
        wired: vec![link],
        unfilled: Vec::new(),
    });
    assert!(
        said.contains("reaches  kavita (plugin kavita), stray (unknown)"),
        "{said}"
    );
}

/// A by-name link is shown as one, with the reason it is the exception.
#[test]
fn a_by_name_link_says_it_is_by_name_and_why() {
    let said = shown(&WiringReport {
        wired: vec![Wired {
            by: "qbittorrent".to_owned(),
            origin: lemonfiber_core::origin::Origin::Bundled,
            reaches: Reaches::ByName {
                service: "gluetun".to_owned(),
                why: "It has no network namespace of its own.".to_owned(),
            },
        }],
        unfilled: Vec::new(),
    });
    assert!(said.contains("wired to gluetun by name"), "{said}");
    assert!(said.contains("no network namespace"), "{said}");
    assert!(said.contains("1 link, 1 of them by name."), "{said}");
}

/// An ask for every filler says so, because "reaches four services" and "reaches
/// the one this settled on" are different facts about a stack.
#[test]
fn an_ask_for_every_filler_says_it_reaches_all_of_them() {
    let said = shown(&WiringReport {
        wired: vec![asking(
            "bazarr",
            "library.curate",
            &["sonarr", "radarr"],
            Settled::Each,
        )],
        unfilled: Vec::new(),
    });
    assert!(
        said.contains("reaches  sonarr (bundled), radarr (bundled)"),
        "{said}"
    );
    assert!(
        said.contains("reaching  every service that fills it"),
        "{said}"
    );
}

/// A contest names every claimant and says how to settle it, because an operator
/// told only that there is a conflict has been given a problem and no list.
#[test]
fn a_contest_names_each_claimant_and_says_how_to_choose() {
    let said = shown(&WiringReport {
        wired: vec![asking(
            "bindery",
            "indexer.search",
            &[],
            Settled::Contested {
                claimants: vec!["prowlarr".to_owned(), "nzbhydra2".to_owned()],
            },
        )],
        unfilled: Vec::new(),
    });
    assert!(said.contains("prowlarr, nzbhydra2"), "{said}");
    assert!(said.contains("lemonfiber wiring fill"), "{said}");
    assert!(said.contains("reaches  nothing"), "{said}");
}

/// A choice says whose it is and what it was made over, so it reads as a choice
/// rather than as a rule somebody encoded.
#[test]
fn a_choice_says_whose_it_is_and_what_it_was_made_over() {
    let said = shown(&WiringReport {
        wired: vec![asking(
            "bindery",
            "indexer.search",
            &["prowlarr"],
            Settled::Chosen {
                whose: Whose::Stack,
                why: Some("It is the one that can be pulled from.".to_owned()),
                over: vec!["nzbhydra2".to_owned()],
            },
        )],
        unfilled: Vec::new(),
    });
    assert!(
        said.contains("the stack's choice, over nzbhydra2"),
        "{said}"
    );
    assert!(said.contains("pulled from"), "{said}");
}

/// The operator's own choice is said to be theirs.
#[test]
fn a_choice_the_operator_made_says_so() {
    let said = shown(&WiringReport {
        wired: vec![asking(
            "bindery",
            "indexer.search",
            &["nzbhydra2"],
            Settled::Chosen {
                whose: Whose::Operator,
                why: None,
                over: vec!["prowlarr".to_owned()],
            },
        )],
        unfilled: Vec::new(),
    });
    assert!(said.contains("your choice, over prowlarr"), "{said}");
}

/// An ask nothing fills is repeated at the bottom, naming what asked for it.
#[test]
fn what_nothing_fills_is_listed_again_naming_what_asked() {
    let said = shown(&WiringReport {
        wired: vec![asking("seerr", "identity.source", &[], Settled::Unfilled)],
        unfilled: vec![Unfilled {
            native: None,
            files: None,
            by: "seerr".to_owned(),
            capability: "identity.source".to_owned(),
            media_types: Vec::new(),
        }],
    });
    assert!(said.contains("Asked for, and nothing fills it:"), "{said}");
    assert!(
        said.contains("identity.source — asked for by seerr"),
        "{said}"
    );
}

#[test]
fn a_declined_ask_says_nothing_fills_it_by_choice_and_what_it_passed_over() {
    let said = shown(&WiringReport {
        wired: vec![asking(
            "torrent-client",
            "network.egress-guard",
            &[],
            Settled::Declined {
                over: vec!["tunnel".to_owned()],
            },
        )],
        unfilled: Vec::new(),
    });
    assert!(
        said.contains("declined  your choice, nothing fills it"),
        "{said}"
    );
    assert!(said.contains("over tunnel"), "{said}");
    assert!(!said.contains("Asked for, and nothing fills it:"), "{said}");
}

#[test]
fn a_declined_ask_nothing_claims_names_no_service_it_passed_over() {
    let said = shown(&WiringReport {
        wired: vec![asking(
            "torrent-client",
            "network.egress-guard",
            &[],
            Settled::Declined { over: Vec::new() },
        )],
        unfilled: Vec::new(),
    });
    assert!(said.contains("nothing fills it"), "{said}");
    assert!(!said.contains(" over "), "{said}");
}

#[test]
fn a_stack_that_declares_no_wiring_says_so_rather_than_showing_an_empty_list() {
    let said = shown(&WiringReport {
        wired: Vec::new(),
        unfilled: Vec::new(),
    });
    assert!(said.contains("declares no wiring"), "{said}");
}

/// One substitution, and what it left behind.
fn substituting(applied: bool, leaves: Vec<Unfilled>) -> SubstitutionReport {
    SubstitutionReport {
        rehearsed: false,
        ended: Vec::new(),
        unvetted: None,
        noted: Vec::new(),
        created_again: Vec::new(),
        restarts: Vec::new(),
        unran: Vec::new(),
        substitution: Substitution {
            capability: "indexer.search".to_owned(),
            was: Some("prowlarr".to_owned()),
            now: "nzbhydra2".to_owned(),
            asked_by: vec!["bindery".to_owned()],
            along: Vec::new(),
            leaves_unfilled: leaves,
            leaves_behind: Vec::new(),
            stops: Vec::new(),
            starts: Vec::new(),
            stops_called: Vec::new(),
            starts_called: Vec::new(),
            setting: "indexer.search=nzbhydra2".to_owned(),
            why: None,
        },
        applied,
        agreement: OFFER.to_owned(),
        guards: Vec::new(),
        signing_in: None,
        unsettled: Vec::new(),
        watched: None,
    }
}

/// The name a reading of the substitution goes by.
const OFFER: &str = "1a2b3c4d-5e6f7a8b-9c0d1e2f";

#[test]
fn a_substitution_that_landed_says_what_now_fills_it_and_what_did() {
    let said = substituted(&substituting(true, Vec::new())).text();
    assert!(
        said.contains("nzbhydra2 now fills indexer.search."),
        "{said}"
    );
    assert!(said.contains("was      prowlarr"), "{said}");
    assert!(said.contains("asked by bindery"), "{said}");
}

/// A reading says what it would do, that it changed nothing, and the name to answer
/// with, under what the change would cost.
#[test]
fn a_reading_says_it_changed_nothing_and_how_to_answer_it() {
    let said = substituted(&substituting(false, Vec::new())).text();
    assert!(said.contains("would fill"), "{said}");
    assert!(said.contains("Nothing has been changed."), "{said}");
    assert!(
        said.contains(&format!(
            "lemonfiber wiring fill indexer.search nzbhydra2 --offer {OFFER}"
        )),
        "{said}"
    );
}

/// Where the household signs in differently after it, the operator reads that beside it.
#[test]
fn a_substitution_says_where_the_household_signs_in_after_it() {
    let signing_in = "The household signs in there with an account of its own.";
    let said = substituted(&SubstitutionReport {
        signing_in: Some(signing_in.to_owned()),
        ..substituting(false, Vec::new())
    });
    assert!(said.text().contains(signing_in), "{}", said.text());
}

/// A rehearsal says it was one, and still gives the name to answer with.
#[test]
fn a_rehearsal_says_it_wrote_nothing() {
    let report = SubstitutionReport {
        rehearsed: true,
        ended: Vec::new(),
        ..substituting(false, Vec::new())
    };
    let said = substituted(&report).text();
    assert!(said.contains("because this was a rehearsal"), "{said}");
    assert!(said.contains(&format!("--offer {OFFER}")), "{said}");
}

/// The reason is said beside the choice, and handed back on the line that answers
/// the offer, quoted so a shell takes it as one argument.
#[test]
fn a_reason_is_said_and_handed_back_quoted() {
    let mut report = substituting(false, Vec::new());
    report.substitution.why = Some(r#"it's "faster" at $5 \ `month`"#.to_owned());
    let said = substituted(&report).text();
    assert!(said.contains(r#"because  it's "faster""#), "{said}");
    assert!(
        said.contains(&format!(
            "--reason {} --offer",
            super::quoted(r#"it's "faster" at $5 \ `month`"#)
        )),
        "{said}"
    );
}

/// A choice made says nothing about answering an offer.
#[test]
fn a_choice_made_gives_no_name_to_answer_with() {
    let said = substituted(&substituting(true, Vec::new())).text();
    assert!(!said.contains("--offer"), "{said}");
}

/// The one thing an operator cannot find out afterwards is said before they
/// agree to it, and in the conditional.
#[test]
fn what_a_substitution_would_leave_unfilled_is_said_in_the_conditional() {
    let leaves = vec![Unfilled {
        native: None,
        files: None,
        by: "seerr".to_owned(),
        capability: "identity.source".to_owned(),
        media_types: Vec::new(),
    }];
    let said = substituted(&substituting(false, leaves.clone())).text();
    assert!(said.contains("This would leave nothing filling:"), "{said}");
    assert!(
        said.contains("identity.source — asked for by seerr"),
        "{said}"
    );

    let done = substituted(&substituting(true, leaves)).text();
    assert!(done.contains("This left nothing filling:"), "{done}");
}

/// A choice merged under the operator's overlay names it as unvetted, with every service
/// it changes.
#[test]
fn a_choice_under_an_overlay_names_it_as_unvetted() {
    let report = SubstitutionReport {
        unvetted: Some(lemonfiber_core::model::Unvetted {
            overlay: "/srv/lemonfiber/overlay.yml".to_owned(),
            services: vec!["jellyfin".to_owned()],
        }),
        ..substituting(false, Vec::new())
    };
    let said = substituted(&report).text();
    assert!(
        said.contains("Unvetted: your overlay /srv/lemonfiber/overlay.yml"),
        "{said}"
    );
    assert!(!substituted(&substituting(false, Vec::new()))
        .text()
        .contains("Unvetted"));
}

#[test]
fn a_reading_says_which_parts_it_stops_and_starts_and_a_change_which_did_not() {
    let with_parts = |applied: bool| {
        let mut report = substituting(applied, Vec::new());
        report.substitution.stops = vec!["prowlarr-adapter".to_owned(), "prowlarr".to_owned()];
        report.substitution.starts = vec!["jackett".to_owned()];
        report.substitution.stops_called = vec!["Prowlarr".to_owned()];
        report.substitution.starts_called = vec!["Jackett".to_owned()];
        report.restarts = vec!["gluetun".to_owned()];
        report
    };
    let read = substituted(&with_parts(false)).text();
    assert!(
        read.contains("stops    Prowlarr, its configuration and data kept"),
        "{read}"
    );
    assert!(read.contains("starts   Jackett"), "{read}");
    assert!(
        read.contains("again    gluetun is stopped and started again"),
        "{read}"
    );
    assert!(!read.contains("prowlarr-adapter"), "{read}");
    assert!(!read.contains("did not stop or start"), "{read}");

    let mut made = with_parts(true);
    made.unran = vec![lemonfiber_core::model::Unran {
        service: "prowlarr".to_owned(),
        because: "the container engine refused: busy".into(),
    }];
    let said = substituted(&made).text();
    assert!(said.contains("stopped  Prowlarr"), "{said}");
    assert!(said.contains("started  Jackett"), "{said}");
    assert!(
        said.contains("again    gluetun was stopped and started again"),
        "{said}"
    );
    assert!(
        said.contains("prowlarr — the container engine refused: busy"),
        "{said}"
    );
}

/// What the stopped part holds and its replacement is not carried is named on a reading
/// and after it landed, and nothing is said where nothing stays behind.
#[test]
fn what_stays_with_the_stopped_part_is_named() {
    let mut reading = substituting(false, Vec::new());
    reading.substitution.leaves_behind = vec![lemonfiber_core::wiring::LeftBehind {
        capability: "indexer.search".to_owned(),
        kind: "search-history".to_owned(),
        said: "Search history".to_owned(),
    }];
    let said = substituted(&reading).text();
    assert!(
        said.contains("Stays with prowlarr and would not carry over to nzbhydra2:"),
        "{said}"
    );
    assert!(said.contains("  Search history (indexer.search)"), "{said}");

    reading.applied = true;
    let landed = substituted(&reading).text();
    assert!(
        landed.contains("Stays with prowlarr and did not carry over to nzbhydra2:"),
        "{landed}"
    );

    let nothing = substituted(&substituting(false, Vec::new())).text();
    assert!(!nothing.contains("Stays with"), "{nothing}");
}

#[test]
fn an_ask_narrowed_to_a_medium_names_the_medium_after_the_capability() {
    let mut link = asking("reader", "library.curate", &["sonarr"], Settled::Outright);
    if let Reaches::Asked { files, .. } = &mut link.reaches {
        *files = Some("tv".to_owned());
    }
    let said = shown(&WiringReport {
        wired: vec![link],
        unfilled: Vec::new(),
    });
    assert!(
        said.contains("reader asks for library.curate filing tv"),
        "{said}"
    );
}

#[test]
fn a_substitution_of_what_nothing_filled_names_no_service_it_was() {
    let mut report = substituting(true, Vec::new());
    report.substitution.was = None;
    let said = substituted(&report).text();
    assert!(
        said.contains("nzbhydra2 now fills indexer.search."),
        "{said}"
    );
    assert!(!said.contains("was "), "{said}");
}

/// What the service chosen is without until something else is run is said with the choice.
#[test]
fn a_choice_says_what_the_service_chosen_waits_on() {
    let report = SubstitutionReport {
        noted: vec!["its charts stay blank until then".to_owned()],
        ..substituting(true, Vec::new())
    };
    let said = substituted(&report).text();
    assert!(said.contains("its charts stay blank until then."), "{said}");
}

#[test]
fn what_wired_nothing_shows_nothing() {
    let other =
        lemonfiber_core::app::Outcome::Password(lemonfiber_core::app::password::PasswordReport {
            device_keys_revoked: false,
        });
    assert_eq!(super::shown(&other).text(), "");
}

/// What goes along is said, and of a household left between two servers one sentence is.
#[test]
fn signing_in_that_goes_along_and_two_servers_left_apart_are_said_once() {
    let sentence = "With this choice the household watches from Emby and signs in there with an \
                    account made in Emby itself, so nobody can be invited from lemonfiber.";
    for (applied, moves) in [(false, "moves"), (true, "moved")] {
        let mut report = substituting(applied, Vec::new());
        report.substitution.along = vec![lemonfiber_core::wiring::Along {
            capability: "identity.source".to_owned(),
            was: Some("jellyfin-adapter".to_owned()),
            called: "Emby".to_owned(),
        }];
        report.signing_in = Some(sentence.to_owned());

        let said = substituted(&report).text();

        assert!(
            said.contains(&format!(
                "signing in {moves} to Emby as well (identity.source)"
            )),
            "{said}"
        );
        assert_eq!(said.matches("household").count(), 1, "{said}");
        assert!(said.contains("watches from Emby"), "{said}");
    }
}
