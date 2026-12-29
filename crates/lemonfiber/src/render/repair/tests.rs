use lemonfiber_core::instant::Instant;
use lemonfiber_core::repair::run::{Beyond, Mended, Report};
use lemonfiber_core::repair::{agreement, Outcome, Repair};
use lemonfiber_error::Remedy;

use super::{mended, reversed, Reversal};
use lemonfiber_core::journal::{Action, Undo};
use lemonfiber_core::repair::run::Left;

fn repair() -> Repair {
    Repair {
        check: "vpn.port-forward-client".to_owned(),
        does: "Move the download client onto the forwarded port".to_owned(),
        effects: Vec::new(),
        reversible: true,
    }
}

/// A fault that has outlasted every repair for it, and where to go instead.
fn beyond() -> Beyond {
    Beyond {
        check: "vpn.port-forward-client".to_owned(),
        remedy: Remedy::new("Ask for help with a support bundle")
            .with_detail("lemonfiber support --logs 500"),
    }
}

fn report(acted: bool, outcomes: Vec<Outcome>) -> Report {
    Report {
        rehearsed: false,
        offered: vec![repair()],
        agreement: agreement(&[repair()]),
        beyond: Vec::new(),
        mended: outcomes
            .into_iter()
            .map(|outcome| Mended {
                repair: repair(),
                outcome,
            })
            .collect(),
        acted,
    }
}

/// A stack with nothing lemonfiber can mend says so, rather than printing an empty
/// list that reads as a command that did not work.
#[test]
fn nothing_to_mend_is_said_rather_than_shown_as_nothing() {
    let text = mended(&Report::default()).text();
    assert!(
        text.contains("nothing here lemonfiber can put right"),
        "{text}"
    );
}

/// A run that only looked says what could be done and that it did none of it.
#[test]
fn a_run_that_only_looked_says_so() {
    let text = mended(&report(false, Vec::new())).text();
    assert!(text.contains("could be put right"), "{text}");
    assert!(text.contains("Nothing has been changed"), "{text}");
    assert!(text.contains("--fix"), "{text}");
}

/// The difference between a repair that worked and one that merely ran is the whole
/// point of asking the check again, so the report never blurs the two.
#[test]
fn every_outcome_reads_as_what_it_was() {
    let text = mended(&report(
        true,
        vec![
            Outcome::Fixed,
            Outcome::FixFailed,
            Outcome::Declined,
            Outcome::WouldOverwrite,
            Outcome::Unmanaged,
            Outcome::Stopped {
                leaving: "the client on its old port".to_owned(),
            },
        ],
    ))
    .text();

    assert!(text.contains("fixed —"), "{text}");
    assert!(text.contains("still wrong afterwards"), "{text}");
    assert!(text.contains("left alone"), "{text}");
    assert!(text.contains("would overwrite your own change"), "{text}");
    // And the declaration's own sentence, which must not be the one above: that
    // names a change the operator made, and this names an instruction they gave.
    assert!(text.contains("you declared this unmanaged"), "{text}");
    // The state a stopped repair left behind travels with the verdict: it is the most
    // useful sentence in a failure, and flattening it loses what to do next.
    assert!(
        text.contains("stopped partway — the client on its old port"),
        "{text}"
    );
}

/// The thing an operator has to act on themselves, said first and never left implicit:
/// a repair that quietly stopped being offered leaves them watching a fault nobody
/// mentions any more, which is worse than being told it is past what lemonfiber knows.
#[test]
fn a_fault_past_repairing_is_named_with_somewhere_to_go() {
    let past = Report {
        rehearsed: false,
        offered: Vec::new(),
        agreement: agreement(&[]),
        mended: Vec::new(),
        beyond: vec![beyond()],
        acted: false,
    };
    let text = mended(&past).text();

    assert!(text.contains("has outlasted every repair"), "{text}");
    assert!(text.contains("support bundle"), "{text}");
    assert!(text.contains("lemonfiber support --logs 500"), "{text}");
    // Nothing was offerable, but something was said — so the "nothing to put right"
    // line would be untrue here and is not printed.
    assert!(
        !text.contains("nothing here lemonfiber can put right"),
        "{text}"
    );
}

/// Every kind of reversal reads in the words of the thing it acted on, because "undone"
/// on its own does not tell an operator what their stack now holds.
#[test]
fn what_was_put_back_is_said_in_the_terms_of_what_it_changed() {
    let undos = vec![
        Undo {
            target: "sonarr".to_owned(),
            action: Action::Restore {
                key: "PORT".to_owned(),
                value: Some("8080".to_owned()),
                wrote: "6881".to_owned(),
            },
        },
        Undo {
            target: "sonarr".to_owned(),
            action: Action::Restore {
                key: "PROXY".to_owned(),
                value: None,
                wrote: "on".to_owned(),
            },
        },
        Undo {
            target: "sonarr".to_owned(),
            action: Action::Remove {
                resource: "downloadclient".to_owned(),
                id: "3".to_owned(),
            },
        },
        Undo {
            target: "disk".to_owned(),
            action: Action::Delete {
                path: "/tmp/lemonfiber-scratch".to_owned(),
            },
        },
        Undo {
            target: "proxy".to_owned(),
            action: Action::Withdraw {
                path: "/stack/config/caddy/Caddyfile".to_owned(),
                key: "config/caddy/Caddyfile".to_owned(),
                owner: "plugin komga".to_owned(),
                written: 0,
            },
        },
        Undo {
            target: "sonarr".to_owned(),
            action: Action::Repin {
                previous: "4.0.14".to_owned(),
                current: "4.0.15".to_owned(),
            },
        },
        Undo {
            target: "sonarr".to_owned(),
            action: Action::Reconfigure {
                resource: "downloadclient".to_owned(),
                id: "7".to_owned(),
                field: "tvCategory".to_owned(),
                value: Some("old-sonarr".to_owned()),
            },
        },
        Undo {
            target: "sonarr".to_owned(),
            action: Action::Reconfigure {
                resource: "downloadclient".to_owned(),
                id: "8".to_owned(),
                field: "movieCategory".to_owned(),
                value: None,
            },
        },
        Undo {
            target: "ha".to_owned(),
            action: Action::Revoke {
                name: "ha".to_owned(),
            },
        },
        Undo {
            target: "ha".to_owned(),
            action: Action::Reinstate {
                name: "ha".to_owned(),
            },
        },
    ];

    let said = reversed(&putting_back(undos, Vec::new())).text();

    assert!(said.contains("PORT back to 8080"), "{said}");
    assert!(said.contains("PROXY removed, as it was"), "{said}");
    assert!(said.contains("downloadclient 3 removed"), "{said}");
    assert!(said.contains("/tmp/lemonfiber-scratch removed"), "{said}");
    assert!(
        said.contains("plugin komga's region taken out of /stack/config/caddy/Caddyfile"),
        "{said}"
    );
    assert!(said.contains("the version pinned back to 4.0.14"), "{said}");
    assert!(
        said.contains("downloadclient's tvCategory back to old-sonarr"),
        "{said}"
    );
    assert!(
        said.contains("downloadclient's movieCategory cleared, as it was"),
        "{said}"
    );
    assert!(said.contains("the key ha revoked"), "{said}");
    assert!(said.contains("the key ha good again"), "{said}");
}

#[test]
fn a_move_put_back_and_a_copy_kept_are_said_as_what_became_of_each() {
    let undos = vec![
        Undo {
            target: "jellyfin".to_owned(),
            action: Action::MoveBack {
                from: "/stack/config/jellyfin/cache".to_owned(),
                to: "/stack/mounts/jellyfin/cache".to_owned(),
            },
        },
        Undo {
            target: "caddy".to_owned(),
            action: Action::KeepCopy {
                volume: "lemonfiber_caddy_data".to_owned(),
                to: "/stack/mounts/caddy/data".to_owned(),
            },
        },
        Undo {
            target: "MEDIA_SERVER_MODE".to_owned(),
            action: Action::RenameBack {
                from: "JELLYFIN_MODE".to_owned(),
                to: "MEDIA_SERVER_MODE".to_owned(),
            },
        },
    ];

    let said = reversed(&putting_back(undos, Vec::new())).text();

    assert!(
        said.contains("/stack/config/jellyfin/cache moved back"),
        "{said}"
    );
    assert!(
        said.contains("/stack/mounts/caddy/data kept; the volume it came from is as it was"),
        "{said}"
    );
    assert!(
        said.contains("MEDIA_SERVER_MODE moved back to JELLYFIN_MODE"),
        "{said}"
    );
}

#[test]
fn a_setting_or_a_secret_put_back_is_said_by_its_name() {
    let undos = vec![
        Undo {
            target: "komga:mode".to_owned(),
            action: Action::Resettle {
                name: "komga:mode".to_owned(),
                value: Some("slow".to_owned()),
                recorded: Some("fast".to_owned()),
                filed: None,
            },
        },
        Undo {
            target: "komga:speed".to_owned(),
            action: Action::Resettle {
                name: "komga:speed".to_owned(),
                value: None,
                recorded: Some("fast".to_owned()),
                filed: None,
            },
        },
        Undo {
            target: "komga:token".to_owned(),
            action: Action::Rehold {
                name: "komga:token".to_owned(),
                earlier: Some("~1".to_owned()),
                kept: Some("~2".to_owned()),
                filed: None,
            },
        },
        Undo {
            target: "komga:key".to_owned(),
            action: Action::Rehold {
                name: "komga:key".to_owned(),
                earlier: None,
                kept: Some("~2".to_owned()),
                filed: None,
            },
        },
    ];

    let said = reversed(&putting_back(undos, Vec::new())).text();

    assert!(said.contains("komga:mode back to slow"), "{said}");
    assert!(said.contains("komga:speed cleared, as it was"), "{said}");
    assert!(
        said.contains("the secret komga:token back to what it held"),
        "{said}"
    );
    assert!(
        said.contains("the secret komga:key forgotten, as it was"),
        "{said}"
    );
}

#[test]
fn a_grant_put_back_is_said_by_its_credential_and_plugin() {
    let regrant = |give: bool| Undo {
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
    };

    let said = reversed(&putting_back(
        vec![regrant(true), regrant(false)],
        Vec::new(),
    ))
    .text();

    assert!(
        said.contains("SONARR_API_KEY granted to komga again"),
        "{said}"
    );
    assert!(
        said.contains("komga's grant of SONARR_API_KEY ended, as it was"),
        "{said}"
    );
    assert!(
        said.contains(
            "komga may still hold it, and lemonfiber credentials --rotate SONARR_API_KEY"
        ),
        "{said}"
    );
}

/// A reversal that was carried out, over these two lists.
fn putting_back(reversed: Vec<Undo>, left: Vec<Left>) -> Reversal {
    Reversal {
        reversed,
        left,
        noted: Vec::new(),
        update: None,
        rehearsed: false,
        ended: Vec::new(),
        given: Vec::new(),
        unsettled: Vec::new(),
    }
}

/// What going back also means is said beside what went back. Neither list can
/// carry it: it did not fail, so it is not what was left, and saying only that it
/// went back would send somebody looking for their files at an address that no
/// longer names them.
#[test]
fn what_going_back_also_means_is_said_beside_it() {
    let said = reversed(&Reversal {
        noted: vec![lemonfiber_core::app::putting_back::Noted {
            target: ".env".to_owned(),
            because: "DATA_ROOT goes back and the data does not move with it — move the \
                      library yourself if it should follow"
                .to_owned(),
        }],
        ..putting_back(
            vec![Undo {
                target: ".env".to_owned(),
                action: Action::Restore {
                    key: "DATA_ROOT".to_owned(),
                    value: Some("/srv/old".to_owned()),
                    wrote: "/srv/new".to_owned(),
                },
            }],
            Vec::new(),
        )
    })
    .text();

    assert!(said.contains("Worth knowing:"), "{said}");
    assert!(said.contains("the data does not move with it"), "{said}");
    assert!(
        said.contains("move the library yourself if it should follow"),
        "and what to do about it: {said}"
    );
}

/// An update of a plugin put back says of each service whether its data goes back, and to
/// which moment.
#[test]
fn an_update_put_back_says_what_becomes_of_the_data_of_each_service() {
    let at = lemonfiber_core::instant::Instant::from_seconds(1_709_287_200);
    let service = |service: &str, goes_back_to, accounts| lemonfiber_core::model::UndoneService {
        service: service.to_owned(),
        goes_back_to,
        accounts,
    };
    let said = reversed(&Reversal {
        update: Some(lemonfiber_core::model::UndoneUpdate {
            plugin: "jellyfin".to_owned(),
            from: "1.3.0".to_owned(),
            to: "1.2.0".to_owned(),
            services: vec![
                service("jellyfin", Some(at), true),
                service("komga", Some(at), false),
                service("jellyfin-adapter", None, false),
            ],
            watching: Some("jellyfin".to_owned()),
        }),
        ..putting_back(
            vec![Undo {
                target: "jellyfin".to_owned(),
                action: Action::Repin {
                    previous: "1.2.0".to_owned(),
                    current: "1.3.0".to_owned(),
                },
            }],
            Vec::new(),
        )
    })
    .text();

    let moment = at.said();
    for line in [
        format!("jellyfin: its data goes back to {moment}, just before the update"),
        "accounts, passwords and limits changed in it since go back too".to_owned(),
        format!("komga: its data goes back to {moment}"),
        "jellyfin-adapter: its data stays as it is".to_owned(),
    ] {
        assert!(said.contains(&line), "{said}");
    }
    assert_eq!(said.matches("accounts").count(), 1, "{said}");
    assert!(!said.contains("Nobody can watch"), "{said}");
}

/// Undoing an update of what the household watches on says before it is done that nobody can
/// watch meanwhile.
#[test]
fn an_undo_that_stops_watching_says_so_before_it_is_done() {
    let update = lemonfiber_core::model::UndoneUpdate {
        plugin: "jellyfin".to_owned(),
        from: "1.3.0".to_owned(),
        to: "1.2.0".to_owned(),
        services: Vec::new(),
        watching: Some("jellyfin".to_owned()),
    };
    let said = reversed(&Reversal {
        update: Some(update),
        rehearsed: true,
        ..putting_back(
            vec![Undo {
                target: "jellyfin".to_owned(),
                action: Action::Repin {
                    previous: "1.2.0".to_owned(),
                    current: "1.3.0".to_owned(),
                },
            }],
            Vec::new(),
        )
    })
    .text();

    assert!(
        said.contains("Nobody can watch while jellyfin is stopped"),
        "{said}"
    );
}

/// A run with nothing to put back says so, rather than showing an empty list that
/// reads as a command that did not work.
#[test]
fn nothing_to_put_back_is_said_plainly() {
    assert!(reversed(&putting_back(Vec::new(), Vec::new()))
        .text()
        .contains("no repair"));
}

/// What did not go back is said beside what did, and named one at a time.
///
/// The half an operator cannot find out any other way. Five changes asked back and
/// three carried out is a machine in a state nobody has been told about, and a
/// report that showed only the three would read as a reversal that worked.
#[test]
fn what_was_left_standing_is_said_beside_what_went_back() {
    let undos = vec![Undo {
        target: ".env".to_owned(),
        action: Action::Restore {
            key: "PORT".to_owned(),
            value: Some("8080".to_owned()),
            wrote: "6881".to_owned(),
        },
    }];
    let left = vec![Left {
        target: "downloadclient in sonarr".to_owned(),
        because: "the service that made it did not answer".to_owned(),
    }];

    let said = reversed(&putting_back(undos, left)).text();

    assert!(said.contains("PORT back to 8080"), "{said}");
    assert!(said.contains("Still as it was:"), "{said}");
    assert!(said.contains("downloadclient in sonarr"), "{said}");
    assert!(said.contains("did not answer"), "{said}");
}

/// A reversal that put nothing back still says what stopped it, rather than reading
/// as a run with no repair to reverse.
#[test]
fn a_reversal_that_carried_nothing_still_names_what_stopped_it() {
    let left = vec![Left {
        target: ".env".to_owned(),
        because: "it holds something chosen since".to_owned(),
    }];

    let said = reversed(&putting_back(Vec::new(), left)).text();

    assert!(!said.contains("no repair"), "{said}");
    assert!(said.contains("chosen since"), "{said}");
}

/// A rehearsal says the same two lists in the tense that is true of them, and says
/// plainly that nothing happened — the line that stops a report being read as a run.
#[test]
fn a_rehearsed_reversal_says_what_would_go_back_rather_than_what_did() {
    let said = reversed(&Reversal {
        reversed: vec![Undo {
            target: ".env".to_owned(),
            action: Action::Restore {
                key: "PORT".to_owned(),
                value: Some("8080".to_owned()),
                wrote: "6881".to_owned(),
            },
        }],
        left: vec![Left {
            target: "downloadclient in sonarr".to_owned(),
            because: "it goes back through the service that made it".to_owned(),
        }],
        noted: Vec::new(),
        update: None,
        rehearsed: true,
        ended: Vec::new(),
        given: Vec::new(),
        unsettled: Vec::new(),
    })
    .text();

    assert!(said.contains("Would put back:"), "{said}");
    assert!(said.contains("PORT back to 8080"), "{said}");
    assert!(said.contains("Would depend on something else:"), "{said}");
    assert!(said.contains("Nothing has been put back."), "{said}");
    assert!(
        !said.contains("Still as it was:"),
        "a rehearsal has nothing that stayed as it was: {said}"
    );
}

/// A file a choice of filler wrote over reads as written back, naming the file.
#[test]
fn a_file_written_over_is_said_as_written_back() {
    let undos = vec![Undo {
        target: "komga".to_owned(),
        action: Action::Rewind {
            path: "/stack/compose/plugins/komga.yml".to_owned(),
            previous: String::new(),
            written: 0,
        },
    }];

    let said = reversed(&putting_back(undos, Vec::new())).text();

    assert!(
        said.contains("/stack/compose/plugins/komga.yml written back as it was"),
        "{said}"
    );
}

/// A starting file a replacement wrote reads as given the old value back, naming the
/// secret and the file and never the value.
#[test]
fn a_seeded_file_put_back_is_said_by_its_secret_and_its_file() {
    let undos = vec![Undo {
        target: "/stack/config/komga/application.yml".to_owned(),
        action: Action::Reseed {
            path: "/stack/config/komga/application.yml".to_owned(),
            plugin: "komga".to_owned(),
            secret: "upstream-key".to_owned(),
            written: 0,
        },
    }];

    let said = reversed(&putting_back(undos, Vec::new())).text();

    assert!(
        said.contains(
            "the old value of upstream-key written back into /stack/config/komga/application.yml"
        ),
        "{said}"
    );
}

#[test]
fn a_device_key_put_back_is_said_by_its_name() {
    let undos = vec![
        Undo {
            target: "pixel".to_owned(),
            action: Action::RevokeDevice {
                name: "pixel".to_owned(),
            },
        },
        Undo {
            target: "pixel".to_owned(),
            action: Action::ReinstateDevice {
                name: "pixel".to_owned(),
            },
        },
        Undo {
            target: "tablet".to_owned(),
            action: Action::PushEndpoint {
                name: "tablet".to_owned(),
            },
        },
        Undo {
            target: "a7f3".to_owned(),
            action: Action::LetIn {
                member: "Ada".to_owned(),
            },
        },
        Undo {
            target: "authenticator-metadata".to_owned(),
            action: Action::KeepMetadata { serial: 3 },
        },
        Undo {
            target: "radarr".to_owned(),
            action: Action::LeaveCleaned {
                path: "/data/film.mkv".to_owned(),
            },
        },
    ];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(said.contains("the device key pixel revoked"), "{said}");
    assert!(said.contains("the device key pixel good again"), "{said}");
    assert!(
        said.contains("the push endpoint tablet left as it stands"),
        "{said}"
    );
    assert!(
        said.contains("the device Ada let in left as it stands"),
        "{said}"
    );
    assert!(
        said.contains("/data/film.mkv left cleaned out of the library"),
        "{said}"
    );
    assert!(
        said.contains("the authenticator metadata numbered 3 left as it stands"),
        "{said}"
    );
}

#[test]
fn the_overlay_is_said_to_be_left_as_it_is() {
    let undos = vec![Undo {
        target: "/cfg/overlay.yml".to_owned(),
        action: Action::Leave {
            path: "/cfg/overlay.yml".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("the overlay /cfg/overlay.yml left as it is"),
        "{said}"
    );
}

#[test]
fn a_replaced_certificate_is_said_to_be_left_as_it_is() {
    let undos = vec![Undo {
        target: "jellyfin".to_owned(),
        action: Action::Unreplaced {
            service: "jellyfin".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("the internal certificate of jellyfin left as it is"),
        "{said}"
    );
}

#[test]
fn a_replaced_pinned_certificate_is_said_to_be_left_as_it_is() {
    let undos = vec![Undo {
        target: "companion".to_owned(),
        action: Action::Unrepinned,
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("the certificate paired phones pin left as it is"),
        "{said}"
    );
}

#[test]
fn a_guard_moved_in_place_is_said_to_be_left_on_its_plugin() {
    let undos = vec![Undo {
        target: "decline".to_owned(),
        action: Action::Unmoved {
            service: "decline".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(said.contains("decline left on its plugin"), "{said}");
}

#[test]
fn a_quality_sync_is_said_to_be_left_as_it_left_the_curator() {
    let undos = vec![Undo {
        target: "Sonarr".to_owned(),
        action: Action::Unsynced {
            curator: "Sonarr".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("Sonarr left as the quality sync left it"),
        "{said}"
    );
}

#[test]
fn a_route_out_is_said_to_be_left_as_the_apply_handed_it() {
    let undos = vec![Undo {
        target: "seerr".to_owned(),
        action: Action::Unrouted {
            service: "seerr".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("seerr's way out of the machine left as the apply handed it"),
        "{said}"
    );
}

#[test]
fn a_dropped_stuck_download_is_said_to_be_grabbed_again_by_its_title() {
    let undos = vec![Undo {
        target: "sonarr".to_owned(),
        action: Action::Regrab {
            kind: lemonfiber_core::ports::media::TitleKind::Tv,
            title: lemonfiber_core::ports::service::CuratorId::from(9),
            release: "9f86d081".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("the dropped release of tv title 9 grabbed again"),
        "{said}"
    );
}

#[test]
fn an_ask_taken_back_is_said_to_be_removed_from_the_curator() {
    let undos = vec![Undo {
        target: "lidarr".to_owned(),
        action: Action::Unask {
            unit: lemonfiber_core::collected::Unit::Music(
                lemonfiber_core::ports::service::MusicUnit::Album,
            ),
            reference: "mbid-kind-of-blue".to_owned(),
            kept: "music-1".to_owned(),
            whole: true,
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("the album mbid-kind-of-blue removed from the curator"),
        "{said}"
    );
}

#[test]
fn a_part_started_or_stopped_again_is_said_by_its_service() {
    let undos = [true, false]
        .into_iter()
        .map(|running| Undo {
            target: "prowlarr".to_owned(),
            action: Action::Run {
                service: "prowlarr".to_owned(),
                running,
            },
        })
        .collect();
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(said.contains("prowlarr started again"), "{said}");
    assert!(said.contains("prowlarr stopped again"), "{said}");
}

#[test]
fn nothing_but_a_repair_or_an_undo_is_said_as_one() {
    assert!(super::repaired(&lemonfiber_core::app::Outcome::Automations(
        lemonfiber_core::model::AutomationsReport::default()
    ))
    .text()
    .is_empty());
}
