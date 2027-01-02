//! An update, a removal, and an install put back.

use super::*;
use lemonfiber_core::instant::Instant;

/// Each of the three ways an update can read leads with which version the machine is
/// on, because that is the one thing an operator reading it must not have to work out.
#[test]
fn an_update_says_first_which_version_the_machine_is_on() {
    let held = installs(&moving(true, None, None)).text();
    assert!(
        held.contains("Updated komga from 1.2.0 to 1.3.0:"),
        "{held}"
    );
    assert!(held.contains("Stopped: komga"), "{held}");

    let rehearsed = installs(&moving(false, None, None)).text();
    assert!(
        rehearsed.contains("Would update komga from 1.2.0 to 1.3.0:"),
        "{rehearsed}"
    );
    assert!(rehearsed.contains("Would stop: komga"), "{rehearsed}");
    assert!(
        rehearsed.contains("The version it replaces, 1.2.0:"),
        "{rehearsed}"
    );
    assert!(rehearsed.contains("What would go back:"), "{rehearsed}");
    assert!(
        rehearsed.contains("The version it puts on, 1.3.0:"),
        "{rehearsed}"
    );
    assert!(
        rehearsed.contains("Nothing has been changed."),
        "{rehearsed}"
    );

    let back = Restored {
        version: "1.2.0".to_owned(),
        placed: true,
        running: true,
    };
    let failed = installs(&moving(false, Some(back), None)).text();
    assert!(
        failed.contains("Did not update komga, so 1.2.0 is what this machine is on:"),
        "{failed}"
    );
    assert!(
        failed.contains("komga 1.2.0 is back on the machine and running"),
        "{failed}"
    );
}

/// A version that came back only in part is not called back. A container that would
/// not start, and files that would not land, each say what is missing and what the
/// record still names.
#[test]
fn an_old_version_that_came_back_in_part_is_not_said_to_be_back() {
    let unstarted = installs(&moving(
        false,
        Some(Restored {
            version: "1.2.0".to_owned(),
            placed: true,
            running: false,
        }),
        Some("the container engine refused to start it: no"),
    ))
    .text();
    assert!(
        unstarted.contains("its container would not start"),
        "{unstarted}"
    );
    assert!(
        unstarted
            .contains("It stopped before its proofs could be asked: the container engine refused"),
        "{unstarted}"
    );
    assert!(
        !unstarted.contains("is back on the machine and running"),
        "{unstarted}"
    );

    let unplaced = installs(&moving(
        false,
        Some(Restored {
            version: "1.2.0".to_owned(),
            placed: false,
            running: false,
        }),
        None,
    ))
    .text();
    assert!(
        unplaced.contains("komga 1.2.0 could not be put back"),
        "{unplaced}"
    );
    assert!(
        unplaced.contains("lemonfiber plugin remove komga"),
        "{unplaced}"
    );
}

/// A removal built for the page: one plugin, one thing put back, and whatever it
/// is said to leave.
fn taking(
    removed: bool,
    leaves: Vec<Unfilled>,
    left: Vec<lemonfiber_core::app::putting_back::Left>,
) -> Installs {
    Installs {
        demand: None,
        nonconforming: Vec::new(),
        proof: None,
        rehearsed: false,
        agreement: None,
        installed: Vec::new(),
        install: None,
        removal: Some(Box::new(Removal {
            spared: Vec::new(),
            carried_over: lemonfiber_core::model::CarriedOver::default(),
            plugin: "komga".to_owned(),
            ended: Vec::new(),
            interrupts: vec!["komga".to_owned(), "komga-stats".to_owned()],
            leaves,
            removed,
            went_back: Reversal {
                reversed: vec![Undo {
                    target: "/opt/lemonfiber/stack/compose/plugins/komga.yml".to_owned(),
                    action: Action::Delete {
                        path: "/opt/lemonfiber/stack/compose/plugins/komga.yml".to_owned(),
                    },
                }],
                left,
                noted: Vec::new(),
                update: None,
                rehearsed: !removed,
                ended: Vec::new(),
                given: Vec::new(),
                deletes: Vec::new(),
                offer: None,
                unsettled: Vec::new(),
                watched: None,
            },
        })),
        update: None,
        substituted: Vec::new(),
        sources: Vec::new(),
        unvetted: None,
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
        unproxied: false,
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    }
}

/// A removal says what it took off and what went back, in the tense it happened in.
#[test]
fn a_removal_says_what_went_back_and_that_nothing_is_left() {
    let said = installs(&taking(true, Vec::new(), Vec::new())).text();
    assert!(said.contains("Removed komga:"), "{said}");
    assert!(
        said.contains("Stopped: komga, komga-stats"),
        "every service it took away is named, not only the plugin: {said}"
    );
    assert!(said.contains("It was put back:"), "{said}");
    assert!(
        said.contains("removed /opt/lemonfiber/stack/compose/plugins/komga.yml"),
        "{said}"
    );
    assert!(
        said.contains("Nothing lemonfiber wrote for it is left on the machine."),
        "{said}"
    );
    assert!(
        said.contains(
            "Nothing on this machine is left asking for something with nothing to fill it."
        ),
        "the empty case is worded, because it is the common one: {said}"
    );
}

/// A container the engine would not take off is not reported as stopped: the page
/// says it was asked to, and names it below as still standing.
#[test]
fn a_container_that_stayed_is_not_said_to_have_stopped() {
    let said = installs(&taking(
        true,
        Vec::new(),
        vec![lemonfiber_core::app::putting_back::Left {
            target: "komga".to_owned(),
            because: "its container could not be taken off the machine".to_owned(),
        }],
    ))
    .text();
    assert!(said.contains("Asked to stop: komga, komga-stats"), "{said}");
    assert!(!said.contains("Stopped:"), "{said}");
}

/// And a rehearsal says the same things in the conditional, because a removal
/// nobody has agreed to yet has not happened.
#[test]
fn rehearsing_a_removal_reads_in_the_tense_it_is_in() {
    let said = installs(&taking(false, Vec::new(), Vec::new())).text();
    assert!(said.contains("Would remove komga:"), "{said}");
    assert!(
        said.contains("Would stop: komga, komga-stats"),
        "what it would take away is said before anybody agrees to it: {said}"
    );
    assert!(said.contains("What would go back:"), "{said}");
    assert!(
        said.contains("Nothing lemonfiber wrote for it would be left on the machine."),
        "{said}"
    );
    assert!(!said.contains("It was put back"), "{said}");

    let cannot = installs(&taking(
        false,
        Vec::new(),
        vec![lemonfiber_core::app::putting_back::Left {
            target: "komga".to_owned(),
            because: "it goes back through the service that made it".to_owned(),
        }],
    ))
    .text();
    assert!(
        cannot.contains("komga would be left — it goes back through the service"),
        "what a rehearsal cannot promise reads as what it is: {cannot}"
    );
    assert!(!cannot.contains("is still there"), "{cannot}");
}

/// What the machine would have nothing filling is named with the thing that is
/// filling it now, because a capability on its own does not say *this is the only
/// thing filling it*.
#[test]
fn a_capability_the_removal_would_leave_unfilled_is_named_with_what_fills_it() {
    let said = installs(&taking(
        false,
        vec![Unfilled {
            capability: "media.serve".to_owned(),
            filled_by: "komga".to_owned(),
        }],
        Vec::new(),
    ))
    .text();
    assert!(
        said.contains("What would have nothing to fill it:"),
        "{said}"
    );
    assert!(
        said.contains("media.serve — komga is the only thing filling it"),
        "{said}"
    );

    let done = installs(&taking(
        true,
        vec![Unfilled {
            capability: "media.serve".to_owned(),
            filled_by: "komga".to_owned(),
        }],
        Vec::new(),
    ))
    .text();
    assert!(
        done.contains("What now has nothing to fill it:"),
        "and a run that happened says it in the tense it happened in: {done}"
    );
}

/// A reversal that put a change back and still left something behind says so.
/// Neither list can carry it: it did not fail, and saying only that it went back
/// would send somebody looking for their files at an address that no longer names
/// them.
#[test]
fn what_going_back_also_means_is_said_beside_what_went_back() {
    let mut report = taking(true, Vec::new(), Vec::new());
    let _ = report.removal.as_mut().map(|one| {
        one.went_back.noted = vec![lemonfiber_core::app::putting_back::Noted {
            target: ".env".to_owned(),
            because: "DATA_ROOT goes back and the data does not move with it — move the \
                      library yourself if it should follow"
                .into(),
        }];
    });
    let said = installs(&report).text();
    assert!(said.contains("the data does not move with it"), "{said}");
}

/// An install that went back says so in the rollback layer's own two lists: what
/// went back, and what did not with the reason it is still standing.
#[test]
fn an_install_that_went_back_names_what_went_and_what_stayed() {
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
            reversed: Some(Reversal {
                reversed: vec![Undo {
                    target: "/opt/lemonfiber/stack/compose/plugins/komga.yml".to_owned(),
                    action: Action::Delete {
                        path: "/opt/lemonfiber/stack/compose/plugins/komga.yml".to_owned(),
                    },
                }],
                left: Vec::new(),
                noted: Vec::new(),
                update: None,
                rehearsed: false,
                ended: Vec::new(),
                given: Vec::new(),
                deletes: Vec::new(),
                offer: None,
                unsettled: Vec::new(),
                watched: None,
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
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(
        said.contains("Did not install komga"),
        "a run that wrote, started and asked is not one that *would*: {said}"
    );
    assert!(
        said.contains("What it put on this machine:"),
        "and what it put there is said in the tense it put it: {said}"
    );
    assert!(said.contains("It was put back:"), "{said}");
    assert!(
        said.contains("removed /opt/lemonfiber/stack/compose/plugins/komga.yml"),
        "{said}"
    );
    assert!(
        said.contains("Nothing lemonfiber wrote for it is left on the machine."),
        "{said}"
    );
    assert!(
        !said.contains("answering this offer by name"),
        "a reversal is not a reading, and must not be answered as one: {said}"
    );
}

/// And one whose reversal could not finish names what is still there and why,
/// because *some of it worked* is the sentence that sends somebody looking by hand.
#[test]
fn a_reversal_that_could_not_finish_names_what_is_still_standing() {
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
            reversed: Some(Reversal {
                reversed: Vec::new(),
                left: vec![lemonfiber_core::app::putting_back::Left {
                    target: "komga".to_owned(),
                    because: "its container could not be taken off the machine".to_owned(),
                }],
                noted: Vec::new(),
                update: None,
                rehearsed: false,
                ended: Vec::new(),
                given: Vec::new(),
                deletes: Vec::new(),
                offer: None,
                unsettled: Vec::new(),
                watched: None,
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
        carried_over: lemonfiber_core::model::CarriedOver::default(),
    })
    .text();
    assert!(
        said.contains("komga is still there — its container could not be taken off the machine"),
        "{said}"
    );
    assert!(
        !said.contains("Nothing lemonfiber wrote for it is left"),
        "the two sentences are opposites: {said}"
    );
}

/// The two sentences an install cannot reach are written rather than wildcarded,
/// and are put to the renderer directly — because a wildcard is what would let a
/// verdict reached against a recording be shown under the sentence saying the
/// service answered, and a case that never runs is a sentence nobody has read.
#[test]
fn each_kind_of_evidence_has_a_sentence_of_its_own() {
    let said = |against: Option<Evidence>| {
        super::super::proving(
            &[Proving {
                came_to: Some(Verdict::Passed),
                ..proof()
            }],
            against,
            true,
        )
        .text()
    };
    assert!(said(Some(Evidence::Service)).contains("Asked of the service itself"));
    assert!(
        said(Some(Evidence::Recordings))
            .contains("Asked of the recordings this plugin ships, and of no service.")
    );
    assert!(said(None).contains("Nothing was asked"));
}

/// And every shape a reversal can put back has a sentence, though an install only
/// ever writes files. A change of another kind appearing here would otherwise be
/// rendered by whichever arm a wildcard sent it to.
#[test]
fn every_shape_a_reversal_puts_back_says_what_it_did() {
    let undone = |action: Action| {
        super::super::reversal::undone(&Undo {
            target: "komga".to_owned(),
            action,
        })
    };
    assert_eq!(
        undone(Action::Delete {
            path: "/x/komga.yml".to_owned()
        }),
        "removed /x/komga.yml"
    );
    assert_eq!(
        undone(Action::Withdraw {
            path: "/x/Caddyfile".to_owned(),
            key: "config/caddy/Caddyfile".to_owned(),
            owner: "plugin komga".to_owned(),
            written: 0,
        }),
        "took plugin komga's region out of /x/Caddyfile"
    );
    assert_eq!(
        undone(Action::Remove {
            resource: "downloadclient".to_owned(),
            id: "3".to_owned()
        }),
        "downloadclient on komga"
    );
    assert_eq!(
        undone(Action::Restore {
            key: "DOMAIN".to_owned(),
            value: None,
            wrote: "home.local".to_owned()
        }),
        "put DOMAIN back"
    );
    assert_eq!(
        undone(Action::Rewind {
            path: "/stack/compose/plugins/komga.yml".to_owned(),
            previous: String::new(),
            written: 0
        }),
        "wrote /stack/compose/plugins/komga.yml back as it was"
    );
    assert_eq!(
        undone(Action::Reseed {
            path: "/stack/config/komga/application.yml".to_owned(),
            plugin: "komga".to_owned(),
            secret: "upstream-key".to_owned(),
            written: 0
        }),
        "wrote the old value of upstream-key back into /stack/config/komga/application.yml"
    );

    assert_eq!(
        undone(Action::Repin {
            previous: "1.0.0".to_owned(),
            current: "1.1.0".to_owned()
        }),
        "komga back to 1.0.0"
    );
    assert_eq!(
        undone(Action::Reconfigure {
            resource: "downloadclient".to_owned(),
            id: "3".to_owned(),
            field: "category".to_owned(),
            value: None
        }),
        "put category back on komga"
    );
    assert_eq!(
        undone(Action::Revoke {
            name: "ha".to_owned()
        }),
        "revoked the key ha"
    );
    assert_eq!(
        undone(Action::Reinstate {
            name: "ha".to_owned()
        }),
        "made the key ha good again"
    );
    assert_eq!(
        undone(Action::Resettle {
            name: "komga:mode".to_owned(),
            value: None,
            recorded: Some("fast".to_owned()),
            filed: None,
        }),
        "put the setting komga:mode back"
    );
    assert_eq!(
        undone(Action::Rehold {
            name: "komga:token".to_owned(),
            earlier: None,
            kept: Some("~1".to_owned()),
            filed: None
        }),
        "put the secret komga:token back"
    );
}

#[test]
fn a_device_key_put_back_is_said_by_its_name() {
    let undone = |action: Action| {
        super::super::reversal::undone(&Undo {
            target: "pixel".to_owned(),
            action,
        })
    };
    assert_eq!(
        undone(Action::RevokeDevice {
            name: "pixel".to_owned()
        }),
        "revoked the device key pixel"
    );
    assert_eq!(
        undone(Action::ReinstateDevice {
            name: "pixel".to_owned()
        }),
        "made the device key pixel good again"
    );
    assert_eq!(
        undone(Action::PushEndpoint {
            name: "pixel".to_owned()
        }),
        "left the push endpoint pixel as it stands"
    );
    assert_eq!(
        undone(Action::LetIn {
            member: "Ada".to_owned()
        }),
        "left the device Ada let in as it stands"
    );
    assert_eq!(
        undone(Action::KeepMetadata { serial: 3 }),
        "left the authenticator metadata numbered 3 as it stands"
    );
    assert_eq!(
        undone(Action::Leave {
            path: "/cfg/overlay.yml".to_owned()
        }),
        "left the overlay /cfg/overlay.yml as it is"
    );
    assert_eq!(
        undone(Action::Unreplaced {
            service: "jellyfin".to_owned()
        }),
        "left the internal certificate of jellyfin as it is"
    );
    assert_eq!(
        undone(Action::Unrepinned),
        "left the certificate paired phones pin as it is"
    );
    assert_eq!(
        undone(Action::Unmoved {
            service: "decline".to_owned()
        }),
        "left decline on its plugin"
    );
    assert_eq!(
        undone(Action::Unsynced {
            curator: "Sonarr".to_owned()
        }),
        "left Sonarr as the quality sync left it"
    );
    assert_eq!(
        undone(Action::Unrouted {
            service: "seerr".to_owned()
        }),
        "left seerr's way out of the machine as the apply handed it"
    );
    assert_eq!(
        undone(Action::Regrab {
            kind: lemonfiber_core::ports::media::TitleKind::Tv,
            title: lemonfiber_core::ports::service::CuratorId::from(9),
            release: "9f86d081".to_owned(),
        }),
        "grabbed the dropped release of tv title 9 again"
    );
    assert_eq!(
        undone(Action::Unask {
            unit: lemonfiber_core::collected::Unit::Music(
                lemonfiber_core::ports::service::MusicUnit::Album
            ),
            reference: "mbid-kind-of-blue".to_owned(),
            kept: "music-1".to_owned(),
            whole: true,
        }),
        "asked the curator to remove the album mbid-kind-of-blue and to delete every file held for it"
    );
    for (running, said) in [
        (true, "started prowlarr again"),
        (false, "stopped prowlarr again"),
    ] {
        assert_eq!(
            undone(Action::Run {
                service: "prowlarr".to_owned(),
                running,
            }),
            said
        );
    }
}

/// State moved back out of a mount tree, and a volume's copy kept, say what was done.
#[test]
fn a_move_put_back_and_a_copy_kept_say_what_was_done() {
    let undone = |action: Action| {
        super::super::reversal::undone(&Undo {
            target: "komga".to_owned(),
            action,
        })
    };
    assert_eq!(
        undone(Action::MoveBack {
            from: "/stack/config/komga/cache".to_owned(),
            to: "/stack/mounts/komga/cache".to_owned(),
        }),
        "moved /stack/config/komga/cache back"
    );
    assert_eq!(
        undone(Action::KeepCopy {
            volume: "lemonfiber_komga_cache".to_owned(),
            to: "/stack/mounts/komga/cache".to_owned(),
        }),
        "kept /stack/mounts/komga/cache"
    );
    assert_eq!(
        undone(Action::RenameBack {
            from: "JELLYFIN_MODE".to_owned(),
            to: "MEDIA_SERVER_MODE".to_owned(),
        }),
        "moved MEDIA_SERVER_MODE back to JELLYFIN_MODE"
    );
}

/// A grant given back and a grant ended each say which credential and which plugin.
#[test]
fn a_grant_put_back_is_said_by_its_credential_and_plugin() {
    let undone = |give: bool| {
        super::super::reversal::undone(&Undo {
            target: "SONARR_API_KEY".to_owned(),
            action: Action::Regrant {
                plugin: "komga".to_owned(),
                grant: lemonfiber_core::plugin::Grant {
                    credential: "SONARR_API_KEY".to_owned(),
                    owner: lemonfiber_core::plugin::Owner::Service("sonarr".to_owned()),
                    serves: "media.serve".to_owned(),
                    asks: None,
                    at: Some(Instant::from_seconds(1)),
                },
                give,
            },
        })
    };
    assert_eq!(undone(true), "granted SONARR_API_KEY to komga again");
    assert_eq!(
        undone(false),
        "ended komga's grant of SONARR_API_KEY; komga may still hold it, and lemonfiber \
         credentials --rotate SONARR_API_KEY takes the copy back"
    );
}

#[test]
fn a_file_cleaned_out_is_said_left_as_it_is() {
    assert_eq!(
        super::super::reversal::undone(&Undo {
            target: "radarr".to_owned(),
            action: Action::LeaveCleaned {
                path: "/data/film.mkv".to_owned(),
            },
        }),
        "left /data/film.mkv cleaned out of the library"
    );
}

/// What a removal would stop is what its downloads are read in before it is agreed to, and
/// one already carried out stops nothing more.
#[test]
fn a_removal_only_read_names_what_it_would_stop() {
    let stopped = |removed| {
        crate::engine::stopped_by(&lemonfiber_core::app::Outcome::Plugins(taking(
            removed,
            Vec::new(),
            Vec::new(),
        )))
    };

    assert_eq!(stopped(false), ["komga", "komga-stats"]);
    assert!(stopped(true).is_empty());
}
