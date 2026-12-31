//! Every outcome renders, and the setup walk says where it is.

use super::*;

/// A setup part-way through, which is what most of these vary from.
fn part_way() -> WizardReport {
    WizardReport {
        rehearsed: false.into(),
        offered: true,
        phase: Phase::InProgress,
        at: Step::DataLocation,
        asks: true,
        house: lemonfiber_core::wizard::House::default(),
        unanswered: vec![Step::DataLocation, Step::Library],
        ready_for_review: false,
        plan: Vec::new(),
        written: Vec::new(),
        setup: lemonfiber_core::model::SetUp::None,
        storage: None,
        proof: None,
        guard: Vec::new(),
    }
}

/// Every state a removal can end in renders, which the one above cannot show:
/// it is `partial`, and the other three carry different paragraphs.
#[test]
fn every_state_a_removal_ends_in_renders() {
    use lemonfiber_core::uninstall::{Removal, Uninstall};

    let one = a_removal();
    for removal in [
        Removal::Surveyed,
        Removal::Confirmed,
        Removal::Complete {
            gone: Vec::new(),
            credentials: Vec::new(),
            not_backed_up: true,
            backups: None,
        },
    ] {
        let rendered = answer(
            &Outcome::Uninstall(Uninstall {
                unseen: None,
                rehearsed: false,
                manifest: one.manifest.clone(),
                removal,
                still_going: Vec::new(),
            }),
            false,
        )
        .text();
        assert!(!rendered.is_empty(), "{rendered}");
    }
}

/// A removal that finds only the backups left says so first, and that nothing else went.
#[test]
fn a_removal_over_only_the_backups_says_they_are_all_there_was() {
    use lemonfiber_core::uninstall::{Backups, Manifest, Marked, Removal, Uninstall};

    let left = Backups {
        at: "/srv/backups".to_owned(),
        archives: 1,
        bytes: 1_000,
        newest: Some("/srv/backups/one.tar.gz".to_owned()),
        puts_back: Some("lemonfiber restore '/srv/backups/one.tar.gz'".to_owned()),
        newest_made: Some(lemonfiber_fixtures::ports::STAMPED),
        marked: vec![Marked {
            name: "one.tar.gz".to_owned(),
            made: Some(lemonfiber_fixtures::ports::STAMPED),
        }],
        alone: true,
        by_hand: "rm -rf /srv/backups".to_owned(),
    };
    let rendered = |gone: Vec<String>| {
        let report = Uninstall {
            unseen: None,
            rehearsed: false,
            manifest: Manifest {
                backups: Some(left.clone()),
                ..a_removal().manifest
            },
            removal: Removal::Complete {
                gone,
                credentials: Vec::new(),
                not_backed_up: false,
                backups: Some(left.clone()),
            },
            still_going: Vec::new(),
        };
        answer(&Outcome::Uninstall(report), false).text()
    };

    let nothing = rendered(Vec::new());
    assert!(
        nothing.starts_with("Only your backups are left of what lemonfiber keeps"),
        "{nothing}"
    );
    assert!(nothing.contains("1 archive,"), "{nothing}");
    assert!(nothing.contains("on a new install: lemonfiber restore '/srv/backups/one.tar.gz'"));
    assert!(nothing.contains("that one is the newest, made 2026-08-17T00:00:00 UTC"));
    assert!(nothing.contains("prunes its own: one.tar.gz, made 2026-08-17T00:00:00 UTC"));
    assert!(nothing.contains("There was nothing else of lemonfiber's to remove."));
    let undated = Backups {
        newest_made: None,
        marked: vec![Marked {
            name: "one.tar.gz".to_owned(),
            made: None,
        }],
        ..left.clone()
    };
    let partial = Uninstall {
        removal: Removal::Partial {
            gone: Vec::new(),
            credentials: Vec::new(),
            not_backed_up: false,
            backups: Some(undated),
            left: Vec::new(),
        },
        ..a_removal()
    };
    let partial = answer(&Outcome::Uninstall(partial), false).text();
    assert!(
        partial.contains("Your backups stay in /srv/backups"),
        "{partial}"
    );
    for said in ["is the newest\n", "prunes its own: one.tar.gz\n"] {
        assert!(partial.contains(said), "{said}: {partial}");
    }
    let something = rendered(vec!["/srv/media".to_owned()]);
    assert!(something.contains("Everything listed as going is gone."));
}

/// A removal where every line goes says how many go and nothing about what is
/// kept, because there is nothing kept to say anything about.
#[test]
fn a_removal_that_keeps_none_of_what_it_lists_counts_only_what_goes() {
    use lemonfiber_core::uninstall::{Item, Manifest, Uninstall};

    let one = a_removal();
    let whole = Uninstall {
        unseen: None,
        rehearsed: false,
        manifest: Manifest {
            items: one
                .manifest
                .items
                .iter()
                .map(|item| Item {
                    kept: None,
                    ..item.clone()
                })
                .collect(),
            ..one.manifest.clone()
        },
        removal: one.removal.clone(),
        still_going: Vec::new(),
    };

    let rendered = answer(&Outcome::Uninstall(whole), false).text();
    assert!(rendered.contains("2 to remove —"), "{rendered}");
    assert!(!rendered.contains("left where they are"), "{rendered}");
}

/// A reading that found nothing still says so, rather than printing a heading
/// over an empty list.
#[test]
fn a_removal_that_found_nothing_says_so() {
    use lemonfiber_core::uninstall::{Confidence, Manifest, Removal, Tier, Uninstall};

    let nothing = Uninstall {
        unseen: None,
        rehearsed: false,
        manifest: Manifest {
            unbacked: None,
            tier: Tier::Stop,
            removes: Tier::Stop.removes().to_owned(),
            keeps: Tier::Stop.keeps().to_owned(),
            items: Vec::new(),
            bytes: 0,
            foreign: Vec::new(),
            volume: None,
            coming: Vec::new(),
            coming_unread: Vec::new(),
            outside: Vec::new(),
            backup: None,
            backups: None,
            confidence: Confidence::whole(),
            agreement: "deadbeef".to_owned(),
        },
        removal: Removal::Surveyed,
        still_going: Vec::new(),
    };

    let rendered = answer(&Outcome::Uninstall(nothing), false).text();
    assert!(rendered.contains("Nothing of this was found"), "{rendered}");
}

/// A removal names a download client that did not say what it is downloading, and offers the
/// wait for it alone.
#[test]
fn a_removal_names_a_client_that_did_not_say() {
    let said = |unread: Vec<lemonfiber_core::app::Unread>| {
        let mut removal = super::a_removal();
        removal.manifest.coming = Vec::new();
        removal.manifest.coming_unread = unread;
        answer(&Outcome::Uninstall(removal), false).text()
    };
    let unread = lemonfiber_core::app::Unread {
        service: "qbittorrent".to_owned(),
        protocol: lemonfiber_core::dashboard::Protocol::Torrent,
        because: lemonfiber_core::app::Because::Refused,
    };

    let named = said(vec![unread]);
    let quiet = said(Vec::new());

    assert!(
        named.contains("qbittorrent answered without saying what it is downloading"),
        "{named}"
    );
    assert!(named.contains("Add --wait"), "{named}");
    assert!(!quiet.contains("Add --wait"), "{quiet}");
}

#[test]
fn every_outcome_renders_and_every_outcome_renders_as_json() {
    // Every arm of the dispatch renders something, and every one of them also
    // renders as an envelope a script can parse.
    let outcomes = every_outcome();
    // *Every* outcome, so the list has to be one: a fixture that came back empty
    // would satisfy both claims below without rendering anything.
    assert!(!outcomes.is_empty(), "no outcome was gathered to render");
    for outcome in outcomes {
        assert!(!answer(&outcome, false).text().is_empty());
        let json = answer(&outcome, true).text();
        assert!(json.contains(r#""api_version""#), "{json}");
    }
}

#[test]
fn every_outcome_said_as_a_reading_says_it_is_no_rehearsal() {
    for outcome in every_outcome() {
        let read = outcome.said_as_a_rehearsal().said_as_a_reading();
        let json = answer(&read, true).text();
        let said: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
        assert_ne!(
            said.pointer("/data/rehearsed"),
            Some(&serde_json::Value::Bool(true)),
            "{json}"
        );
    }
}

#[test]
fn the_json_fallback_is_a_value_rather_than_an_unreachable_branch() {
    // Nothing can actually fail to serialise; the fallback exists so the line is
    // one a test can reach, and this is that test.
    assert!(machine_readable(&Outcome::Version(a_version()))
        .text()
        .contains(r#""kind":"version""#));
    assert!(!super::super::UNRENDERABLE.is_empty());
}

#[test]
fn a_name_from_somewhere_else_cannot_take_over_the_terminal() {
    // Most of what is shown here came from an indexer or a service, and a
    // terminal reads a control character in the middle of one as an
    // instruction. Caught at the one place every line goes through, so a
    // renderer added later cannot forget it.
    let mut lines = Lines::default();
    lines.put("Some\u{1b}[2JRelease");
    lines.spaced("and\rthis");
    lines.block("a\u{7f}b");
    assert_eq!(lines.text(), "Some[2JRelease\n\nandthis\nab");
}

#[test]
fn a_setup_part_way_through_names_where_it_is_and_what_is_left() {
    // Through the dispatcher's own renderer, so the arm that reaches these
    // words is the one a run takes rather than one only a test does.
    let said = answer(&Outcome::Wizard(part_way()), false).text();
    assert!(
        said.contains("Where downloads and the library are kept"),
        "{said}"
    );
    assert!(said.contains("How the library is served"), "{said}");
    assert!(
        !said.contains("What applying will write"),
        "a partial plan read as the whole of it: {said}"
    );
}

#[test]
fn a_finished_machine_is_pointed_elsewhere_rather_than_asked_again() {
    let said = standing(&WizardReport {
        offered: false,
        ..part_way()
    })
    .text();
    assert!(said.contains("already set up"), "{said}");
    assert!(!said.contains("still to answer"), "{said}");
}

#[test]
fn an_apply_that_stopped_part_way_is_said_before_anything_else() {
    let said = standing(&WizardReport {
        phase: Phase::Applying,
        ..part_way()
    })
    .text();
    assert!(
        said.starts_with("An earlier apply stopped part-way"),
        "{said}"
    );
}

#[test]
fn an_apply_that_stopped_part_way_names_what_it_had_already_written() {
    // A recovery is chosen about the partial state, so the partial state is
    // what a read of where setup stands has to say.
    let said = standing(&WizardReport {
        phase: Phase::Applying,
        written: vec!["the setting DATA_ROOT".to_owned()],
        ..part_way()
    })
    .text();
    assert!(
        said.contains("it had written: the setting DATA_ROOT"),
        "{said}"
    );
}

#[test]
fn a_complete_set_of_answers_shows_what_applying_would_write() {
    let said = standing(&WizardReport {
        at: Step::Review,
        asks: false,
        house: lemonfiber_core::wizard::House::default(),
        unanswered: Vec::new(),
        ready_for_review: true,
        plan: vec![SettingReport {
            key: "INDEXER_APIKEY".to_owned(),
            value: "(set, not shown)".to_owned(),
            secret: true,
            origin: Origin::Operator,
        }],
        ..part_way()
    })
    .text();
    assert!(said.contains("Every question is answered."), "{said}");
    assert!(said.contains("INDEXER_APIKEY=(set, not shown)"), "{said}");
}

/// A certificate presented, signed by itself or by a root.
fn presented(self_signed: bool) -> lemonfiber_core::certificate::described::Described {
    lemonfiber_core::certificate::described::Described {
        fingerprint: "abcd".to_owned(),
        subject: "CN=lemonfiber.home".to_owned(),
        subject_cut: false,
        issuer: if self_signed {
            "CN=lemonfiber.home"
        } else {
            "CN=Example Root"
        }
        .to_owned(),
        issuer_cut: false,
        self_signed,
        names: vec!["lemonfiber.home".to_owned()],
        names_more: 0,
        valid_from: lemonfiber_core::instant::Instant::from_seconds(1_767_225_600),
        valid_until: lemonfiber_core::instant::Instant::from_seconds(1_798_761_600),
    }
}

/// Each answer a dispatched read of the command line comes back as renders to what it
/// says, rather than to nothing.
#[test]
fn each_dispatched_read_renders_what_it_says() {
    use lemonfiber_core::app::password::PasswordReport;
    use lemonfiber_core::app::{InFlightReport, LogsReport, Unfinished};
    use lemonfiber_core::companion::served::ServedReport;
    use lemonfiber_core::dashboard::Protocol;
    use lemonfiber_core::walkthrough::Why;

    let said = |outcome: Outcome| answer(&outcome, false).text();
    let coming = Unfinished {
        protocol: Protocol::Usenet,
        name: "Sintel".to_owned(),
        progress: 40,
    };
    let cases = [
        (
            Outcome::Password(PasswordReport {
                device_keys_revoked: true,
            }),
            "A password is now set",
        ),
        (
            Outcome::WalkthroughOffer(Why::of(false, false)),
            "A walkthrough would prove",
        ),
        (Outcome::WalkthroughOffer(Why::of(true, false)), "  → "),
        (Outcome::Logs(LogsReport { lines: 0 }), "no output"),
        (Outcome::Logs(LogsReport { lines: 2 }), "2 lines read"),
        (
            Outcome::InFlight(InFlightReport::default()),
            "Nothing is coming down.",
        ),
        (
            Outcome::InFlight(InFlightReport {
                downloads: vec![coming],
                unread: Vec::new(),
            }),
            "Sintel",
        ),
        (
            Outcome::Served(ServedReport::default()),
            "Served under no name.",
        ),
        (
            Outcome::Served(ServedReport {
                named: Some("lemonfiber.home".to_owned()),
                certificate: Some(presented(true)),
                ..ServedReport::default()
            }),
            "Certificate fingerprint: abcd",
        ),
        (
            Outcome::Served(ServedReport {
                certificate: Some(presented(true)),
                ..ServedReport::default()
            }),
            "Signed by itself.",
        ),
        (
            Outcome::Served(ServedReport {
                certificate: Some(presented(false)),
                ..ServedReport::default()
            }),
            "Signed by CN=Example Root.",
        ),
        (
            Outcome::Served(ServedReport {
                certificate: Some(lemonfiber_core::certificate::described::Described {
                    subject_cut: true,
                    names_more: 3,
                    ..presented(true)
                }),
                ..ServedReport::default()
            }),
            "Made out to CN=lemonfiber.home…, for lemonfiber.home and 3 more.",
        ),
        (
            Outcome::Served(ServedReport {
                certificate: Some(presented(false)),
                ..ServedReport::default()
            }),
            "Valid from 2026-01-01T00:00:00 UTC until 2027-01-01T00:00:00 UTC.",
        ),
    ];
    for (outcome, expected) in cases {
        let rendered = said(outcome);
        assert!(rendered.contains(expected), "{rendered}");
    }
}

#[test]
fn bytes_are_shown_as_they_are_and_an_export_says_where_it_went() {
    use lemonfiber_core::app::surfacing::Answer;
    let octets = Outcome::Surfaced(Answer::Octets(lemonfiber_core::model::Octets {
        media_type: "application/json",
        bytes: b"{\"a\": 1}".to_vec(),
    }));
    assert_eq!(super::super::shaped(&octets).text(), "{\"a\": 1}");
    let queried = Outcome::Surfaced(Answer::Queried(lemonfiber_core::app::surfacing::Queried {
        status: 200,
        octets: lemonfiber_core::model::Octets {
            media_type: "application/json",
            bytes: b"{\"status\": \"success\"}".to_vec(),
        },
    }));
    assert_eq!(
        super::super::shaped(&queried).text(),
        "{\"status\": \"success\"}"
    );
    let exported = Outcome::Surfaced(Answer::Exported(
        lemonfiber_core::app::exporting::Exported {
            path: "lemonfiber-logs-1-1.txt".to_owned(),
            rehearsed: false,
            unreplaced: lemonfiber_core::app::exporting::UNREPLACED.to_owned(),
        },
    ));
    assert_eq!(
        super::super::shaped(&exported).text(),
        format!(
            "written to lemonfiber-logs-1-1.txt. {}",
            lemonfiber_core::app::exporting::UNREPLACED
        )
    );
}

#[test]
fn a_gathered_dashboard_prints_each_panel_under_its_title() {
    use lemonfiber_core::app::surfacing::Answer;
    let snapshot = crate::dashboard::tests::a_snapshot();
    let gathered = Outcome::Surfaced(Answer::Dashboard(Box::new(snapshot)));

    let printed = super::super::shaped(&gathered).text();

    assert!(printed.contains("VPN"), "{printed}");
}

/// A job is read as one where it is named on its own, among what went and what did not.
#[test]
fn a_removal_says_which_of_what_went_was_a_job() {
    use lemonfiber_core::uninstall::{Item, Left, Manifest, Removal, Sort, Uninstall};

    let job = |name: &str| Item {
        name: name.to_owned(),
        sort: Sort::Job,
        what: "a job this machine keeps running".to_owned(),
        bytes: None,
        kept: None,
        secret: false,
    };
    let report = Uninstall {
        unseen: None,
        rehearsed: false,
        manifest: Manifest {
            items: vec![job("boot"), job("watch")],
            ..a_removal().manifest
        },
        removal: Removal::Partial {
            gone: vec!["watch".to_owned(), "/srv/config".to_owned()],
            credentials: Vec::new(),
            not_backed_up: false,
            backups: None,
            left: vec![Left {
                name: "boot".to_owned(),
                why: "it is still running".to_owned(),
                by_hand: "lemonfiber hosting remove boot".to_owned(),
            }],
        },
        still_going: Vec::new(),
    };
    let said = answer(&Outcome::Uninstall(report), false).text();
    assert!(said.contains("  the job watch\n  /srv/config\n"), "{said}");
    assert!(said.contains("  the job boot\n"), "{said}");
    assert!(
        said.contains("to finish: lemonfiber hosting remove boot"),
        "{said}"
    );
}

/// Containers a removal could not see, with a file left in the place of a directory.
fn unseen(in_place: &[&str]) -> lemonfiber_core::uninstall::Unseen {
    lemonfiber_core::uninstall::Unseen {
        said: "Docker does not answer.".to_owned(),
        clean_up: "docker rm -f these".to_owned(),
        in_place: in_place.iter().map(|at| (*at).to_owned()).collect(),
    }
}

/// Before the yes: what is lost, what removes the containers, and the answer that goes on
/// without a backup, by the name of the listing.
#[test]
fn a_removal_that_can_make_no_backup_says_what_is_lost_and_how_to_go_on() {
    use lemonfiber_core::uninstall::Removal;

    let mut report = a_removal();
    report.removal = Removal::Surveyed;
    report.manifest.unbacked = Some(lemonfiber_core::uninstall::Unbacked {
        services: Vec::new(),
        said: "Gone for good: sonarr.".to_owned(),
        unseen: unseen(&[]),
    });

    let said = answer(&Outcome::Uninstall(report.clone()), false).text();

    assert!(said.contains("Gone for good: sonarr."), "{said}");
    assert!(said.contains("docker rm -f these"), "{said}");
    let way = format!("--without-backup {}", report.manifest.agreement);
    assert!(said.contains(&way), "{said}");
    assert!(!said.contains("these files stay"), "{said}");
}

/// After it: that no backup was made and why, what removes the containers, and each file left.
#[test]
fn a_removal_without_a_backup_says_so_and_names_what_it_left() {
    use lemonfiber_core::uninstall::Removal;

    let mut report = a_removal();
    report.removal = Removal::Partial {
        gone: Vec::new(),
        credentials: Vec::new(),
        not_backed_up: true,
        backups: None,
        left: Vec::new(),
    };
    report.unseen = Some(unseen(&["/stack/config/sonarr"]));

    let said = answer(&Outcome::Uninstall(report), false).text();

    assert!(said.contains("you agreed to go on without one"), "{said}");
    assert!(said.contains("docker rm -f these"), "{said}");
    assert!(said.contains("  /stack/config/sonarr"), "{said}");
    assert!(
        !said.contains("Everything listed as going is gone"),
        "{said}"
    );
}
