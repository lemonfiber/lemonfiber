use std::path::PathBuf;

use lemonfiber_core::app::archives::Listing;
use lemonfiber_core::app::restore::{
    Became, Outdated, Preview, Report as Restored, Restoration, SetAside, Stranded,
};
use lemonfiber_core::app::support::Bundle;
use lemonfiber_core::backup::run::Report as Capture;
use lemonfiber_core::backup::{Crossing, Manifest, Member, Relocation, Scope, SCHEMA};
use lemonfiber_core::bundle::{Contents, Piece, Taken, Terms};
use lemonfiber_core::instant::Instant;

use super::{backup, bundle, kept, restoration, would};

fn manifest() -> Manifest {
    Manifest {
        releases: Vec::new(),
        schema: SCHEMA,
        product_version: "0.7.0".to_owned(),
        created_at: Instant::from_seconds(1_785_369_600),
        data_root: "/srv/media".to_owned(),
        scope: Scope::WholeStack,
        sensitive: true,
        members: vec![Member {
            archive_path: "config/sonarr".to_owned(),
            label: "Sonarr's configuration".to_owned(),
        }],
    }
}

fn moved() -> Relocation {
    Relocation {
        was: "/srv/media".to_owned(),
        now: "/mnt/library".to_owned(),
    }
}

/// A capture past the budget explains itself, and one inside it says nothing —
/// the line is for the operator who wonders why a backup took a while, and on
/// every ordinary capture it would be noise.
#[test]
fn a_large_capture_explains_the_wait_and_a_small_one_stays_quiet() {
    let said = |moved: u64| {
        backup(&Capture {
            path: PathBuf::from("/data/lemonfiber/backups/full.tar.gz"),
            scope: Scope::WholeStack,
            sensitive: false,
            missing: Vec::new(),
            left_out: Vec::new(),
            access_lists: lemonfiber_core::backup::run::AccessLists::default(),
            pruned: Vec::new(),
            pace: lemonfiber_core::backup::Pace::of(moved),
            rehearsed: false,
        })
        .text()
    };

    let large = said(lemonfiber_core::backup::BUDGET + 1);
    assert!(large.contains("size of what you keep"), "{large}");
    assert!(
        !said(lemonfiber_core::backup::BUDGET).contains("size of what you keep"),
        "a capture inside the budget says nothing about it"
    );
}

#[test]
fn a_capture_says_where_it_went_and_how_private_it_is() {
    let said = backup(&Capture {
        path: PathBuf::from("/data/lemonfiber/backups/full.tar.gz"),
        scope: Scope::WholeStack,
        sensitive: true,
        missing: Vec::new(),
        left_out: Vec::new(),
        access_lists: lemonfiber_core::backup::run::AccessLists::default(),
        pruned: vec!["older.tar.gz".to_owned()],
        pace: lemonfiber_core::backup::Pace::of(1_024),
        rehearsed: false,
    })
    .text();
    assert!(said.contains("Backed up the whole stack to"), "{said}");
    assert!(said.contains("credentials"), "{said}");
    assert!(said.contains("Pruned 1 older backup(s)"), "{said}");
}

#[test]
fn a_capture_says_what_was_not_there_to_copy() {
    let said = backup(&Capture {
        path: PathBuf::from("/data/lemonfiber/backups/full.tar.gz"),
        scope: Scope::WholeStack,
        sensitive: true,
        missing: vec!["radarr configuration".to_owned()],
        left_out: Vec::new(),
        access_lists: lemonfiber_core::backup::run::AccessLists::default(),
        pruned: Vec::new(),
        pace: lemonfiber_core::backup::Pace::of(1_024),
        rehearsed: false,
    })
    .text();
    assert!(
        said.contains("Not in it, because no file was there to copy: radarr configuration."),
        "{said}"
    );
}

/// A rehearsal says the same things in the tense that is true of them, and names
/// the archives retention would drop rather than only counting them.
#[test]
fn a_rehearsed_capture_says_where_it_would_go_and_what_it_would_drop() {
    let said = backup(&Capture {
        path: PathBuf::from("/data/lemonfiber/backups/full.tar.gz"),
        scope: Scope::WholeStack,
        sensitive: true,
        missing: Vec::new(),
        left_out: Vec::new(),
        access_lists: lemonfiber_core::backup::run::AccessLists::default(),
        pruned: vec!["older.tar.gz".to_owned()],
        pace: lemonfiber_core::backup::Pace::of(1_024),
        rehearsed: true,
    })
    .text();
    assert!(
        said.contains("Would back up the whole stack to /data/lemonfiber/backups/full.tar.gz"),
        "{said}"
    );
    assert!(
        said.contains("Would prune 1 older backup(s): older.tar.gz"),
        "{said}"
    );
    assert!(said.contains("Nothing has been written."), "{said}");
    assert!(
        !said.contains("Backed up"),
        "a rehearsal that reads as a capture is the defect this exists to stop: {said}"
    );
}

/// A capture taken before a takeover is named for the setup it holds.
///
/// The operator recognises it by the project it was taken from, not by the
/// directories underneath it — those are listed for them elsewhere.
#[test]
fn a_capture_before_a_takeover_names_the_setup_it_was_taken_from() {
    let said = backup(&Capture {
        path: PathBuf::from("/data/lemonfiber/backups/existing-media.tar.gz"),
        scope: Scope::existing("media", &["/srv/their-media".to_owned()]),
        sensitive: true,
        missing: Vec::new(),
        left_out: Vec::new(),
        access_lists: lemonfiber_core::backup::run::AccessLists::default(),
        pruned: Vec::new(),
        pace: lemonfiber_core::backup::Pace::of(1_024),
        rehearsed: false,
    })
    .text();
    assert!(said.contains("the setup media, taken over"), "{said}");
}

#[test]
fn a_capture_of_one_service_names_it_and_says_nothing_it_need_not() {
    let said = backup(&Capture {
        path: PathBuf::from("/data/lemonfiber/backups/sonarr.tar.gz"),
        scope: Scope::Service {
            name: "sonarr".to_owned(),
        },
        sensitive: false,
        missing: Vec::new(),
        left_out: Vec::new(),
        access_lists: lemonfiber_core::backup::run::AccessLists::default(),
        pruned: Vec::new(),
        pace: lemonfiber_core::backup::Pace::of(1_024),
        rehearsed: false,
    })
    .text();
    assert!(said.contains("service sonarr"), "{said}");
    assert!(!said.contains("credentials"), "{said}");
    assert!(!said.contains("Pruned"), "{said}");
}

#[test]
fn a_restore_that_has_touched_nothing_lists_what_it_would_overwrite() {
    let said = restoration(&Restoration {
        rehearsed: false,
        would: Preview {
            crossing: None,
            keeps_first: None,
            unbacked: None,
            returns: Vec::new(),
            household: None,
            manifest: manifest(),
            downgrade: true,
            relocation: Some(moved()),
            agreement: "5c3a1d20".to_owned(),
        },
        data_location: None,
        done: None,
    })
    .text();
    assert!(said.contains("This backup holds the whole stack"), "{said}");
    assert!(said.contains("Sonarr's configuration"), "{said}");
    assert!(said.contains("older major version"), "{said}");
    assert!(said.contains("--repoint"), "{said}");
}

#[test]
fn a_restore_that_put_something_back_says_so_and_what_is_left_to_do() {
    // The listing is not repeated: the operator was shown it before this
    // happened, and a run that printed the same paragraph twice would read as
    // though it had done the work twice.
    let said = restoration(&Restoration {
        rehearsed: false,
        would: Preview {
            crossing: None,
            keeps_first: None,
            unbacked: None,
            returns: Vec::new(),
            household: None,
            manifest: manifest(),
            downgrade: false,
            relocation: Some(moved()),
            agreement: "5c3a1d20".to_owned(),
        },
        data_location: None,
        done: Some(Restored {
            scope: Scope::WholeStack,
            from_version: "0.6.0".to_owned(),
            relocated: Some(moved()),
            keys_again: Vec::new(),
            claims_revoked: Vec::new(),
            set_aside: vec![SetAside {
                plugin: "komga".to_owned(),
                at: "/data/plugin-earlier/komga.left-1".to_owned(),
            }],
            raised: Vec::new(),
            earlier: Vec::new(),
            undeleted: Vec::new(),
            restarted: vec!["metrics".to_owned()],
            outdated: vec![
                Outdated {
                    name: "watch".to_owned(),
                    command: "lemonfiber hosting install watch".to_owned(),
                    why: Some("it is busy".to_owned()),
                },
                Outdated {
                    name: "ui".to_owned(),
                    command: "lemonfiber ui".to_owned(),
                    why: None,
                },
            ],
            core_keys: Vec::new(),
            stranded: vec![Stranded {
                service: "sonarr".to_owned(),
                uid: 1000,
                gid: 1000,
                directories: vec!["/stack/config/sonarr".to_owned()],
                unread: vec!["/stack/mounts/sonarr".to_owned()],
                commands: Vec::new(),
            }],
            give_back: vec!["sudo chown -hR 1000:1000 /stack/config/sonarr".to_owned()],
            core_keys_unread: None,
            kept_first: None,
            nothing_leads_back: false,
            household: lemonfiber_core::model::HouseholdRestored::default(),
        }),
    })
    .text();
    assert!(
        said.contains("they cannot use them: sonarr. Before you bring the stack up, type:")
            && said.contains("  sudo chown -hR 1000:1000 /stack/config/sonarr"),
        "{said}"
    );
    assert!(
        said.contains("is not known: /stack/mounts/sonarr"),
        "{said}"
    );
    assert!(said.contains("Restored the whole stack"), "{said}");
    assert!(said.contains("Re-pointed the data root"), "{said}");
    assert!(
        said.contains("stop it and run lemonfiber ui again")
            && said.contains("Start it again: lemonfiber hosting install watch"),
        "{said}"
    );
    assert!(
        said.contains("An update of komga was cut off")
            && said.contains("/data/plugin-earlier/komga.left-1: delete that directory"),
        "{said}"
    );
    assert!(said.contains("lemonfiber up <form>"), "{said}");
    assert!(!said.contains("This backup holds"), "{said}");
}

#[test]
fn a_restore_that_moved_nothing_says_nothing_about_moving() {
    let said = restoration(&Restoration {
        rehearsed: false,
        would: Preview {
            crossing: None,
            keeps_first: None,
            unbacked: None,
            returns: Vec::new(),
            household: None,
            manifest: manifest(),
            downgrade: false,
            relocation: None,
            agreement: "5c3a1d20".to_owned(),
        },
        data_location: None,
        done: Some(Restored {
            scope: Scope::WholeStack,
            from_version: "0.7.0".to_owned(),
            relocated: None,
            keys_again: Vec::new(),
            claims_revoked: Vec::new(),
            set_aside: Vec::new(),
            raised: Vec::new(),
            earlier: Vec::new(),
            undeleted: Vec::new(),
            restarted: Vec::new(),
            outdated: Vec::new(),
            core_keys: Vec::new(),
            stranded: Vec::new(),
            give_back: Vec::new(),
            core_keys_unread: None,
            kept_first: None,
            nothing_leads_back: false,
            household: lemonfiber_core::model::HouseholdRestored::default(),
        }),
    })
    .text();
    assert!(!said.contains("Re-pointed"), "{said}");
    assert!(!said.contains("cut off"), "{said}");
}

/// The location a restore leaves the settings naming is said before it and after it, with
/// what to do where it is not there.
#[test]
fn a_restore_says_which_data_location_it_leaves_and_whether_it_is_there() {
    let restored = Restored {
        scope: Scope::WholeStack,
        from_version: "0.7.0".to_owned(),
        relocated: None,
        keys_again: Vec::new(),
        claims_revoked: Vec::new(),
        set_aside: Vec::new(),
        raised: Vec::new(),
        earlier: Vec::new(),
        undeleted: Vec::new(),
        restarted: Vec::new(),
        outdated: Vec::new(),
        core_keys: Vec::new(),
        stranded: Vec::new(),
        give_back: Vec::new(),
        core_keys_unread: None,
        kept_first: None,
        nothing_leads_back: false,
        household: lemonfiber_core::model::HouseholdRestored::default(),
    };
    for done in [None, Some(restored)] {
        for (there, words) in [
            (true, "is /srv/media, which is there."),
            (false, "lemonfiber config set DATA_ROOT <path>"),
        ] {
            let said = restoration(&Restoration {
                rehearsed: false,
                would: Preview {
                    crossing: None,
                    keeps_first: None,
                    unbacked: None,
                    returns: Vec::new(),
                    household: None,
                    manifest: manifest(),
                    downgrade: false,
                    relocation: None,
                    agreement: "5c3a1d20".to_owned(),
                },
                data_location: Some(lemonfiber_core::app::restore::DataLocation {
                    path: "/srv/media".to_owned(),
                    there,
                }),
                done: done.clone(),
            })
            .text();
            assert!(said.contains(words), "{said}");
        }
    }
}

/// A bundle holding one file, with whatever terms and gaps a test needs.
fn holding(missing: Vec<String>, revealed: Vec<String>) -> Contents {
    Contents {
        pieces: vec![Piece {
            name: "diagnosis.txt".to_owned(),
            body: "all well".to_owned(),
        }],
        missing,
        taken: Taken {
            lemonfiber: "0.7.0".to_owned(),
            stack: "1.0.0".to_owned(),
            at: Instant::from_seconds(1_785_369_600),
        },
        terms: Terms {
            window: "the last 200 lines of each service".to_owned(),
            filenames: lemonfiber_core::bundle::Filenames::Replaced,
            revealed,
            ..Terms::default()
        },
    }
}

#[test]
fn a_bundle_that_does_not_exist_yet_says_what_it_would_hold() {
    let said = bundle(&Bundle {
        rehearsed: false,
        contents: holding(
            vec!["the diagnosis could not run".to_owned()],
            vec!["INDEXER_KEY".to_owned()],
        ),
        bytes: 2048,
        path: None,
        would_go: Some(PathBuf::from(
            "/data/lemonfiber/support/lemonfiber-support-1.tar.gz",
        )),
    })
    .text();
    assert!(said.contains("A support bundle would hold:"), "{said}");
    assert!(said.contains("diagnosis.txt"), "{said}");
    assert!(said.contains("Could not be read:"), "{said}");
    assert!(said.contains("it is, because you asked"), "{said}");
    assert!(
        said.contains(
            "It would be written to /data/lemonfiber/support/lemonfiber-support-1.tar.gz."
        ),
        "a description that does not say where the file would land is half an answer: {said}"
    );
    assert!(said.contains("Nothing has been written."), "{said}");
}

#[test]
fn more_than_one_revealed_setting_reads_as_more_than_one() {
    let said = bundle(&Bundle {
        rehearsed: false,
        contents: holding(
            Vec::new(),
            vec!["INDEXER_KEY".to_owned(), "VPN_KEY".to_owned()],
        ),
        bytes: 1,
        path: None,
        would_go: None,
    })
    .text();
    assert!(said.contains("they are, because you asked"), "{said}");
    assert!(!said.contains("Could not be read:"), "{said}");
}

#[test]
fn a_bundle_that_exists_says_where_it_is_and_that_it_has_gone_nowhere() {
    let said = bundle(&Bundle {
        rehearsed: false,
        contents: holding(Vec::new(), Vec::new()),
        bytes: 4096,
        path: Some(PathBuf::from("/tmp/lemonfiber-support.tar.gz")),
        would_go: None,
    })
    .text();
    assert!(
        said.contains("Written to /tmp/lemonfiber-support.tar.gz"),
        "{said}"
    );
    assert!(said.contains("diagnosis.txt"), "{said}");
    assert!(said.contains("Nothing has left this machine."), "{said}");
}

#[test]
fn the_backups_kept_here_are_listed_with_how_to_put_one_back() {
    let said = kept(&Listing {
        archives: vec![
            "lemonfiber-full-2.tar.gz".to_owned(),
            "lemonfiber-full-1.tar.gz".to_owned(),
        ],
        not_restorable: vec![lemonfiber_core::app::archives::NotRestorable {
            name: "lemonfiber-full-1.tar.gz".to_owned(),
            why: "the archive is format 2".to_owned(),
        }],
    })
    .text();
    assert!(said.contains("lemonfiber-full-2.tar.gz"), "{said}");
    assert!(said.contains("lemonfiber-full-1.tar.gz"), "{said}");
    assert!(
        said.contains("lemonfiber restore <archive>"),
        "a listing says how to use what it listed: {said}"
    );
}

#[test]
fn a_machine_that_has_kept_nothing_is_told_how_to_keep_something() {
    // An empty list and a list of one read alike where the answer is a bare
    // heading with nothing under it, which is the shape that reads as broken.
    let said = kept(&Listing {
        archives: Vec::new(),
        not_restorable: Vec::new(),
    })
    .text();
    assert!(said.contains("No backups have been taken"), "{said}");
    assert!(said.contains("lemonfiber backup"), "{said}");
    assert!(
        !said.contains("lemonfiber restore <archive>"),
        "nothing to put back is not an invitation to put one back: {said}"
    );
}

#[test]
fn an_archive_answer_is_said_through_its_own_lines_and_nothing_else_is() {
    use lemonfiber_core::app::Outcome;
    let listing = || Listing {
        archives: Vec::new(),
        not_restorable: Vec::new(),
    };
    assert_eq!(
        super::shown(&Outcome::Archives(listing())).text(),
        kept(&listing()).text()
    );
    assert!(super::shown(&Outcome::Automations(
        lemonfiber_core::model::AutomationsReport::default()
    ))
    .text()
    .is_empty());
}

/// A key lemonfiber made a service, which `became` of a restore.
fn settled(became: Became) -> lemonfiber_core::app::restore::CoreKeySettled {
    lemonfiber_core::app::restore::CoreKeySettled {
        key: lemonfiber_core::credential::CoreKey {
            plugin: Some("sonarr".to_owned()),
            service: "sonarr-adapter".to_owned(),
            opens: lemonfiber_core::credential::Opens::Events,
            renewed: lemonfiber_core::credential::Renewed::Seed,
            revoke: "lemonfiber credentials revoke sonarr core".to_owned(),
        },
        became,
        why: (became == Became::Untold).then(|| "it keeps it itself".to_owned()),
    }
}

#[test]
fn a_capture_names_each_file_it_does_not_hold_or_not_wholly() {
    use lemonfiber_core::backup::run::{AccessLists, Named};
    let named = |path: &str| {
        vec![Named {
            service: "sonarr".to_owned(),
            paths: vec![PathBuf::from(path)],
        }]
    };
    let said = backup(&Capture {
        path: PathBuf::from("/data/lemonfiber/backups/full.tar.gz"),
        scope: Scope::WholeStack,
        sensitive: true,
        missing: Vec::new(),
        left_out: named("services/sonarr/current"),
        access_lists: AccessLists {
            looked: true,
            found: named("services/sonarr/shared.db"),
            unseen: vec!["seerr".to_owned()],
        },
        pruned: Vec::new(),
        pace: lemonfiber_core::backup::Pace::of(1_024),
        rehearsed: false,
    })
    .text();
    for part in [
        "a restore uses for its own: services/sonarr/current.",
        "more rights than now: services/sonarr/shared.db.",
        "look into a directory of seerr",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn a_restore_says_which_keys_work_again_and_what_waits_for_a_seed() {
    let said = restoration(&Restoration {
        rehearsed: false,
        would: Preview {
            crossing: None,
            keeps_first: None,
            unbacked: None,
            returns: Vec::new(),
            household: None,
            manifest: manifest(),
            downgrade: false,
            relocation: None,
            agreement: "5c3a1d20".to_owned(),
        },
        data_location: None,
        done: Some(Restored {
            scope: Scope::WholeStack,
            from_version: "0.7.0".to_owned(),
            relocated: None,
            keys_again: vec![lemonfiber_core::app::restore::Again {
                name: "ha".to_owned(),
                revoke: "lemonfiber key revoke ha".to_owned(),
            }],
            claims_revoked: vec!["mcp".to_owned()],
            set_aside: Vec::new(),
            raised: Vec::new(),
            earlier: Vec::new(),
            undeleted: Vec::new(),
            restarted: Vec::new(),
            outdated: Vec::new(),
            core_keys: [Became::Dropped, Became::Replaced, Became::Untold]
                .into_iter()
                .map(settled)
                .collect(),
            stranded: Vec::new(),
            give_back: Vec::new(),
            core_keys_unread: Some("a file of keys is damaged".to_owned()),
            kept_first: None,
            nothing_leads_back: false,
            household: lemonfiber_core::model::HouseholdRestored::default(),
        }),
    })
    .text();
    for words in [
        "The old key of sonarr-adapter opens nothing any more",
        "sonarr-adapter came back without the key lemonfiber answers to",
        "may have been replaced since the backup, and then opens nothing: it keeps it itself",
        "cannot all be told: a file of keys is damaged",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
    assert_eq!(
        said.matches("lemonfiber seed gives it a new one").count(),
        3
    );
    assert!(
        said.contains("ha; lemonfiber key revoke ha revokes it"),
        "{said}"
    );
    assert!(
        said.contains("been collected after it: mcp. Mint a new claim"),
        "{said}"
    );
}

#[test]
fn a_restore_names_what_it_did_not_give_back_and_what_it_left_beside() {
    use lemonfiber_core::app::restore::Earlier;
    use lemonfiber_core::backup::run::Named;
    let earlier = |at: &str, bytes| Earlier {
        at: PathBuf::from(at),
        bytes,
    };
    let said = restoration(&Restoration {
        rehearsed: false,
        would: Preview {
            crossing: None,
            keeps_first: None,
            unbacked: None,
            returns: Vec::new(),
            household: None,
            manifest: manifest(),
            downgrade: false,
            relocation: None,
            agreement: "5c3a1d20".to_owned(),
        },
        data_location: None,
        done: Some(Restored {
            scope: Scope::WholeStack,
            from_version: "0.20.0".to_owned(),
            relocated: None,
            keys_again: Vec::new(),
            claims_revoked: Vec::new(),
            restarted: Vec::new(),
            outdated: Vec::new(),
            core_keys: Vec::new(),
            stranded: Vec::new(),
            give_back: Vec::new(),
            core_keys_unread: None,
            kept_first: None,
            nothing_leads_back: false,
            household: lemonfiber_core::model::HouseholdRestored::default(),
            set_aside: Vec::new(),
            raised: vec![Named {
                service: "sonarr".to_owned(),
                paths: vec![PathBuf::from("services/sonarr/helper")],
            }],
            earlier: vec![
                earlier("/s/config/sonarr.kept-7", Some(2_048)),
                earlier("/s/config/radarr.kept-7", None),
            ],
            undeleted: vec![PathBuf::from("/s/config/sonarr.discarded-9")],
        }),
    })
    .text();
    for part in [
        "no backup gives back: services/sonarr/helper.",
        "is kept in /s/config/sonarr.kept-7. It takes",
        "is kept in /s/config/radarr.kept-7. Delete it",
        "tries again: /s/config/sonarr.discarded-9.",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn a_dropped_key_is_never_said_to_have_a_newer_one() {
    let dropped = crate::render::credentials::reaching::settled(&settled(Became::Dropped)).text();
    assert!(!dropped.contains("made after the backup"), "{dropped}");
    let replaced = crate::render::credentials::reaching::settled(&settled(Became::Replaced)).text();
    let line = replaced.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(line.contains("made after the backup"), "{replaced}");
}

/// The listing of one service says which release its files are of, or that nobody knows.
#[test]
fn a_listing_says_which_release_the_files_are_of() {
    let listed = |was: Option<&str>, is_older| {
        would(&Preview {
            manifest: manifest(),
            downgrade: false,
            relocation: None,
            keeps_first: None,
            unbacked: None,
            returns: Vec::new(),
            household: None,
            crossing: Some(Crossing {
                was: was.map(str::to_owned),
                now: Some("12.4".to_owned()),
                is_older,
            }),
            agreement: "5c3a1d20".to_owned(),
        })
        .text()
    };

    let earlier = listed(Some("10.11.11"), true);
    assert!(
        earlier.contains("release 10.11.11, and 12.4 is to read them: it may convert them"),
        "{earlier}"
    );
    let another = listed(Some("10.11.11"), false);
    assert!(another.contains("the later is not known"), "{another}");
    let unknown = listed(None, false);
    assert!(
        unknown.contains("is of is not known") || unknown.contains("are of is not known"),
        "{unknown}"
    );
}

#[test]
fn what_can_stay_in_a_bundle_is_said_before_it_is_written_and_once_it_is() {
    for path in [None, Some(PathBuf::from("/tmp/lemonfiber-support.tar.gz"))] {
        let said = bundle(&Bundle {
            rehearsed: false,
            contents: holding(Vec::new(), Vec::new()),
            bytes: 4096,
            path,
            would_go: None,
        })
        .text();
        assert!(said.contains(lemonfiber_core::bundle::UNREPLACED), "{said}");
    }
}
