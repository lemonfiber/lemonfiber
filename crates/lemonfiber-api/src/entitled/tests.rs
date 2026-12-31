use lemonfiber_core::app::{Automating, Command, Diagnosing, Shelf, Whom};

use super::{callable_by_a_key, may, Door, Permitted};
use crate::admission::Caller;
use lemonfiber_core::app::Restarting;

/// The member asking, by the id the media server files them under.
const ASKING: &str = "a7f3";

/// Somebody else in the same household, who the one asking is not.
const SOMEBODY_ELSE: &str = "b2e9";

fn member() -> Caller {
    Caller::Member(ASKING.to_owned())
}

fn named(id: &str) -> Whom {
    Whom::Named(id.to_owned())
}

fn themselves(id: &str) -> Whom {
    Whom::Themselves(id.to_owned())
}

/// Asking for the household's defaults is discarded like a name is: a member is
/// somebody, and is answered with their own row and their own shelf.
#[test]
fn a_member_asking_for_the_defaults_is_given_their_own() {
    assert_eq!(
        may(
            &member(),
            Door::Reading,
            Command::Household {
                member: Some(Whom::Defaults)
            }
        ),
        Permitted::This(Command::Household {
            member: Some(themselves(ASKING))
        })
    );
    assert_eq!(
        may(
            &member(),
            Door::Reading,
            Command::Held(Shelf {
                member: Whom::Defaults,
                most: 25,
            })
        ),
        Permitted::This(Command::Held(Shelf {
            member: named(ASKING),
            most: 25,
        }))
    );
}

/// The operator is answered as the household's defaults where they asked to be,
/// which is how the member's side is seen without reading any member's.
#[test]
fn the_operator_is_answered_as_the_defaults() {
    let defaults = Command::Held(Shelf {
        member: Whom::Defaults,
        most: 25,
    });
    assert_eq!(
        may(&Caller::Operator, Door::Reading, defaults.clone()),
        Permitted::This(defaults)
    );
}

#[test]
fn a_members_household_read_is_narrowed_to_them() {
    assert_eq!(
        may(
            &member(),
            Door::Reading,
            Command::Household { member: None }
        ),
        Permitted::This(Command::Household {
            member: Some(themselves(ASKING))
        })
    );
}

/// The one that matters. A request naming another member is not compared and
/// refused; it is answered with the row belonging to whoever is asking — so
/// there is no command in existence that asks the core for somebody else's row
/// on a member's behalf, which is a stronger thing than refusing to send one.
#[test]
fn a_member_naming_somebody_else_is_still_narrowed_to_themselves() {
    assert_eq!(
        may(
            &member(),
            Door::Reading,
            Command::Household {
                member: Some(named(SOMEBODY_ELSE))
            }
        ),
        Permitted::This(Command::Household {
            member: Some(themselves(ASKING))
        })
    );
}

/// The shelf is narrowed the same way, and the point is the same one: a member's
/// shelf is what their account may watch, so a request naming somebody else is
/// answered with their own rather than compared and turned down.
#[test]
fn a_member_naming_somebody_elses_shelf_is_given_their_own() {
    assert_eq!(
        may(
            &member(),
            Door::Reading,
            Command::Held(Shelf {
                member: named(SOMEBODY_ELSE),
                most: 25,
            })
        ),
        Permitted::This(Command::Held(Shelf {
            member: named(ASKING),
            most: 25,
        }))
    );
}

/// How much of the shelf to answer with is the caller's and survives the
/// narrowing. Whose shelf it is never was theirs to choose, and does not.
#[test]
fn how_much_of_the_shelf_a_member_asked_for_is_carried_through() {
    assert_eq!(
        may(
            &member(),
            Door::Reading,
            Command::Held(Shelf {
                member: named(ASKING),
                most: 7,
            })
        ),
        Permitted::This(Command::Held(Shelf {
            member: named(ASKING),
            most: 7,
        })),
        "the count a member asked for was not carried through"
    );
}

#[test]
fn a_member_is_refused_a_read_that_is_not_theirs() {
    assert_eq!(
        may(&member(), Door::Reading, Command::Version),
        Permitted::Nothing
    );
}

#[test]
fn a_member_is_refused_a_quality_sync_and_a_score_explained_at_either_door() {
    use lemonfiber_core::app::QualityAction;
    for door in [Door::Reading, Door::Acting] {
        for action in [
            QualityAction::Sync,
            QualityAction::Explain {
                kind: lemonfiber_core::ports::media::Kind::Tv,
                release: "Show.S01E01".to_owned(),
            },
        ] {
            assert_eq!(
                may(&member(), door, Command::Quality(action)),
                Permitted::Nothing
            );
        }
    }
}

#[test]
fn a_member_is_refused_something_that_changes_the_machine() {
    let up = Command::Up {
        forms: vec!["library".to_owned()],
        offer: None,
    };
    for command in [Command::AtBoot, up, a_restart(), Command::History] {
        for door in [Door::Reading, Door::Acting] {
            assert_eq!(may(&member(), door, command.clone()), Permitted::Nothing);
        }
    }
}

/// Both of the people this product already answered everything for keep the
/// whole surface, and keep the member they named rather than having one chosen
/// for them — an operator reading one person's requests is the point of the
/// parameter.
#[test]
fn the_machine_and_the_operator_are_asked_nothing_new() {
    for caller in [Caller::Machine, Caller::Operator] {
        assert_eq!(
            may(&caller, Door::Reading, Command::Version),
            Permitted::This(Command::Version)
        );
        assert_eq!(
            may(
                &caller,
                Door::Reading,
                Command::Household {
                    member: Some(named(SOMEBODY_ELSE))
                }
            ),
            Permitted::This(Command::Household {
                member: Some(named(SOMEBODY_ELSE))
            })
        );
    }
}

/// A key with this scope.
fn key(scope: lemonfiber_core::keys::Scope) -> Caller {
    Caller::Key(crate::admission::Keyed {
        name: "home-assistant".to_owned(),
        scope,
    })
}

/// A restart, which a key may call.
fn a_restart() -> Command {
    Command::Restart(Restarting {
        forms: vec!["tv".to_owned()],
        services: Vec::new(),
        offer: None,
    })
}

/// An uninstall, which no key may ever call.
fn an_uninstall() -> Command {
    Command::Uninstall(lemonfiber_core::app::Removing::surveying(
        lemonfiber_core::uninstall::Tier::Media,
    ))
}

#[test]
fn a_read_key_reaches_every_read_and_no_action() {
    use lemonfiber_core::keys::Scope;
    let reading = key(Scope::Read);
    assert_eq!(
        may(&reading, Door::Reading, Command::Version),
        Permitted::This(Command::Version)
    );
    for command in [a_restart(), an_uninstall(), Command::Seed] {
        assert_eq!(
            may(&reading, Door::Acting, command),
            Permitted::NotForAKey("read".to_owned())
        );
    }
}

#[test]
fn an_act_key_calls_exactly_what_a_key_may_call() {
    use lemonfiber_core::keys::Scope;
    let acting = key(Scope::Act);
    assert_eq!(
        may(&acting, Door::Acting, a_restart()),
        Permitted::This(a_restart())
    );
    let downloads = Command::Downloads(lemonfiber_core::app::Downloading {
        asked: lemonfiber_core::bandwidth::Pausing::Pause,
        offer: None,
    });
    assert_eq!(
        may(&acting, Door::Acting, downloads.clone()),
        Permitted::This(downloads)
    );
    for refused in [
        an_uninstall(),
        Command::Seed,
        Command::Reset {
            agreement: Some("00000000-00000000".to_owned()),
        },
        Command::Forget {
            confirm: true,
            unseen: None,
        },
        Command::Doctor(Diagnosing {
            narrowing: lemonfiber_core::doctor::Narrowing::Suite,
            disruptive: true,
            by_hand: true,
            accept: Some("vpn.leak".to_owned()),
        }),
    ] {
        assert_eq!(
            may(&acting, Door::Acting, refused),
            Permitted::NotForAKey("act".to_owned())
        );
    }
}

#[test]
fn a_member_key_is_exactly_that_members_session_at_either_door() {
    use lemonfiber_core::keys::Scope;
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for door in [Door::Reading, Door::Acting] {
        assert_eq!(
            may(
                &theirs,
                door,
                Command::Household {
                    member: Some(named(SOMEBODY_ELSE))
                }
            ),
            may(
                &member(),
                door,
                Command::Household {
                    member: Some(named(SOMEBODY_ELSE))
                }
            )
        );
        assert_eq!(may(&theirs, door, Command::Version), Permitted::Nothing);
        assert_eq!(may(&theirs, door, a_restart()), Permitted::Nothing);
    }
}

#[test]
fn nothing_that_cannot_be_undone_or_widens_trust_is_callable_by_a_key() {
    let never = [
        an_uninstall(),
        Command::Reset {
            agreement: Some("00000000-00000000".to_owned()),
        },
        Command::Seed,
        Command::Credentials(lemonfiber_core::app::Asking::Read),
        Command::Plugins(lemonfiber_core::app::plugins::Asked::Installed),
    ];
    for command in never {
        assert!(!callable_by_a_key(&command), "{command:?}");
    }
}

#[test]
fn a_run_of_a_scheduled_service_is_the_operators_alone() {
    use lemonfiber_core::keys::Scope;
    let run = || Command::Run {
        service: "configarr".to_owned(),
        now: true,
    };
    assert_eq!(
        may(&Caller::Operator, Door::Acting, run()),
        Permitted::This(run())
    );
    assert_eq!(may(&member(), Door::Acting, run()), Permitted::Nothing);
    assert_eq!(
        may(&key(Scope::Act), Door::Acting, run()),
        Permitted::NotForAKey(Scope::Act.written())
    );
    assert_eq!(
        may(&key(Scope::Read), Door::Acting, run()),
        Permitted::NotForAKey(Scope::Read.written())
    );
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    assert_eq!(may(&theirs, Door::Acting, run()), Permitted::Nothing);
}

/// **What is playing is narrowed as the shelf is.** A member naming somebody else, or
/// nobody, is answered with their own sessions — never with another member's and never
/// with the whole house, which is the operator's reading.
#[test]
fn a_member_asking_what_is_playing_is_given_their_own_whatever_they_named() {
    for named in [
        None,
        Some(SOMEBODY_ELSE.to_owned()),
        Some(ASKING.to_owned()),
    ] {
        assert_eq!(
            may(&member(), Door::Reading, Command::Playing { member: named }),
            Permitted::This(Command::Playing {
                member: Some(ASKING.to_owned())
            })
        );
    }
}

/// A key scoped to a member reads what is playing as that member does.
#[test]
fn a_member_key_reads_what_is_playing_as_that_member() {
    use lemonfiber_core::keys::Scope;
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    assert_eq!(
        may(&theirs, Door::Reading, Command::Playing { member: None }),
        Permitted::This(Command::Playing {
            member: Some(ASKING.to_owned())
        })
    );
}

/// The operator, and a key that is not a member's, read the whole house or whoever
/// they named, as asked.
#[test]
fn the_operator_and_a_read_key_read_what_is_playing_as_asked() {
    use lemonfiber_core::keys::Scope;
    for caller in [Caller::Operator, key(Scope::Read), key(Scope::Act)] {
        for named in [None, Some(SOMEBODY_ELSE.to_owned())] {
            let asked = Command::Playing { member: named };
            assert_eq!(
                may(&caller, Door::Reading, asked.clone()),
                Permitted::This(asked)
            );
        }
    }
}

/// A search for `member`.
fn a_search(member: &str) -> Command {
    Command::Wish(lemonfiber_core::app::Wishing::Find {
        member: member.to_owned(),
        term: "harbour".to_owned(),
        after: Some("next-place".to_owned()),
        unit: None,
    })
}

/// An ask for `member`.
fn an_ask(member: &str) -> Command {
    Command::Wish(lemonfiber_core::app::Wishing::Ask {
        member: member.to_owned(),
        wish: lemonfiber_core::ports::service::Wish {
            id: "1399".to_owned(),
            kind: lemonfiber_core::ports::media::Kind::Tv,
            seasons: vec![2],
        },
        found: None,
    })
}

/// An ask for an album for `member`.
fn a_collection(member: &str) -> Command {
    Command::Wish(lemonfiber_core::app::Wishing::Collect {
        member: member.to_owned(),
        unit: lemonfiber_core::collected::Unit::Music(
            lemonfiber_core::ports::service::MusicUnit::Album,
        ),
        reference: "mbid-1".to_owned(),
        found: None,
    })
}

#[test]
fn a_member_searches_and_asks_as_themselves_whoever_they_named() {
    use lemonfiber_core::keys::Scope;
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for asking in [member(), theirs] {
        assert_eq!(
            may(&asking, Door::Reading, a_search(SOMEBODY_ELSE)),
            Permitted::This(a_search(ASKING))
        );
        assert_eq!(
            may(&asking, Door::Acting, an_ask(SOMEBODY_ELSE)),
            Permitted::This(an_ask(ASKING))
        );
        assert_eq!(
            may(&asking, Door::Acting, a_collection(SOMEBODY_ELSE)),
            Permitted::This(a_collection(ASKING))
        );
    }
}

#[test]
fn the_operator_searches_and_asks_for_whoever_they_name_and_a_key_does_neither() {
    use lemonfiber_core::keys::Scope;
    assert_eq!(
        may(&Caller::Operator, Door::Reading, a_search(SOMEBODY_ELSE)),
        Permitted::This(a_search(SOMEBODY_ELSE))
    );
    assert_eq!(
        may(&Caller::Operator, Door::Acting, an_ask(SOMEBODY_ELSE)),
        Permitted::This(an_ask(SOMEBODY_ELSE))
    );
    for scope in [Scope::Read, Scope::Act] {
        let keyed = key(scope);
        assert_eq!(
            may(&keyed, Door::Reading, a_search(ASKING)),
            Permitted::Nothing
        );
        assert!(matches!(
            may(&keyed, Door::Acting, an_ask(ASKING)),
            Permitted::NotForAKey(_)
        ));
        assert_eq!(
            may(&keyed, Door::Reading, Command::Version),
            Permitted::This(Command::Version)
        );
    }
}

/// How the stack runs, what setup settled and where its alerts are delivered are the
/// operator's alone: a
/// member, a key scoped to one, and a `read` or an `act` key are refused them, and the
/// operator is given them.
#[test]
fn only_the_operator_reads_how_the_stack_runs_what_setup_settled_and_where_its_alerts_go() {
    use lemonfiber_core::keys::Scope;
    use lemonfiber_core::notify::configuring::Asked;
    for command in [
        Command::Stack,
        Command::Settled,
        Command::Notify(Asked::List),
    ] {
        for caller in [Caller::Machine, Caller::Operator] {
            assert_eq!(
                may(&caller, Door::Reading, command.clone()),
                Permitted::This(command.clone())
            );
        }
        let member_key = key(Scope::Member {
            id: ASKING.to_owned(),
            name: "ana".to_owned(),
        });
        for caller in [member(), member_key, key(Scope::Read), key(Scope::Act)] {
            assert_eq!(
                may(&caller, Door::Reading, command.clone()),
                Permitted::Nothing,
                "{caller:?}"
            );
        }
    }
}

/// Where each service on this machine keeps its configuration and its library is the
/// operator's alone: a member, a key scoped to one, and a `read` or an `act` key are
/// refused the migration survey, and the operator is given it.
#[test]
fn only_the_operator_reads_where_the_services_on_this_machine_keep_their_files() {
    use lemonfiber_core::app::MigrateAction;
    use lemonfiber_core::keys::Scope;
    let command = Command::Migrate(MigrateAction::Survey);
    for caller in [Caller::Machine, Caller::Operator] {
        assert_eq!(
            may(&caller, Door::Reading, command.clone()),
            Permitted::This(command.clone())
        );
    }
    let member_key = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for caller in [member(), member_key, key(Scope::Read), key(Scope::Act)] {
        assert_eq!(
            may(&caller, Door::Reading, command.clone()),
            Permitted::Nothing,
            "{caller:?}"
        );
    }
}

/// The settings are the operator's alone: a member, a key scoped to one, and a `read` or
/// an `act` key are refused the read, both changes and a secret entered, and the operator
/// is given them.
#[test]
fn only_the_operator_reads_or_changes_the_settings() {
    use lemonfiber_core::app::{Entered, Settling};
    use lemonfiber_core::keys::Scope;
    let set = Settling::Set {
        values: [("gluetun:countries".to_owned(), "Netherlands".to_owned())].into(),
        agreement: None,
    };
    let clear = Settling::Clear {
        settings: vec!["gluetun:countries".to_owned()],
        agreement: None,
    };
    let secret = Settling::Secret {
        secret: "wireguard:private-key".to_owned(),
        value: Entered::new("a-key".to_owned()),
    };
    for caller in [Caller::Machine, Caller::Operator] {
        for door in [Door::Reading, Door::Acting] {
            for settling in [Settling::Read, set.clone(), clear.clone(), secret.clone()] {
                let command = Command::Settings(settling);
                assert_eq!(
                    may(&caller, door, command.clone()),
                    Permitted::This(command)
                );
            }
        }
    }
    let member_key = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for caller in [member(), member_key, key(Scope::Read), key(Scope::Act)] {
        assert_eq!(
            may(&caller, Door::Reading, Command::Settings(Settling::Read)),
            Permitted::Nothing,
            "{caller:?}"
        );
        for settling in [set.clone(), clear.clone(), secret.clone()] {
            assert_ne!(
                may(&caller, Door::Acting, Command::Settings(settling.clone())),
                Permitted::This(Command::Settings(settling)),
                "{caller:?}"
            );
        }
    }
}

/// What the plugin catalogue offers is the operator's alone, as installing is: a member,
/// a key scoped to one, and a `read` or an `act` key are refused it.
#[test]
fn only_the_operator_browses_the_plugin_catalogue() {
    use lemonfiber_core::keys::Scope;
    for caller in [Caller::Machine, Caller::Operator] {
        assert_eq!(
            may(&caller, Door::Reading, Command::PluginCatalogue),
            Permitted::This(Command::PluginCatalogue)
        );
    }
    let member_key = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for caller in [member(), member_key, key(Scope::Read), key(Scope::Act)] {
        assert_eq!(
            may(&caller, Door::Reading, Command::PluginCatalogue),
            Permitted::Nothing,
            "{caller:?}"
        );
    }
}

/// What a member is told on, their choice of it and their phone's word that a wake
/// arrived are theirs whatever the request named, and a key reaches none of them.
#[test]
fn a_member_chooses_and_confirms_only_for_themselves_and_a_key_does_neither() {
    use lemonfiber_core::keys::Scope;
    use lemonfiber_core::notify::configuring::Asked as Notifying;
    use lemonfiber_core::push::run::Asked as Pushing;
    let choose = Command::Notify(Notifying::Choose {
        member: "somebody-else".to_owned(),
        backends: vec!["phones".to_owned()],
    });
    let woken = Command::PushEndpoints(Pushing::Woken {
        name: "pixel".to_owned(),
        id: "w1".to_owned(),
        owner: None,
    });
    let mine = Command::Notify(Notifying::Mine {
        member: "somebody-else".to_owned(),
    });

    assert_eq!(
        may(&member(), Door::Acting, choose.clone()),
        Permitted::This(Command::Notify(Notifying::Choose {
            member: ASKING.to_owned(),
            backends: vec!["phones".to_owned()],
        }))
    );
    assert_eq!(
        may(&member(), Door::Acting, woken.clone()),
        Permitted::This(Command::PushEndpoints(Pushing::Woken {
            name: "pixel".to_owned(),
            id: "w1".to_owned(),
            owner: Some(ASKING.to_owned()),
        }))
    );
    assert_eq!(
        may(&member(), Door::Reading, mine.clone()),
        Permitted::This(Command::Notify(Notifying::Mine {
            member: ASKING.to_owned(),
        }))
    );
    assert_eq!(
        may(&Caller::Operator, Door::Acting, woken.clone()),
        Permitted::This(woken.clone())
    );
    for scope in [Scope::Read, Scope::Act] {
        for (door, command) in [
            (Door::Acting, choose.clone()),
            (Door::Acting, woken.clone()),
            (Door::Reading, mine.clone()),
        ] {
            assert_eq!(may(&key(scope.clone()), door, command), Permitted::Nothing);
        }
    }
}

#[test]
fn a_member_reads_the_front_door_as_the_household_from_where_they_asked() {
    let from = "203.0.113.7".parse().ok();
    let asked = Command::FrontDoor(lemonfiber_core::app::Doorway {
        from,
        household: false,
    });
    let theirs = Permitted::This(Command::FrontDoor(lemonfiber_core::app::Doorway {
        from,
        household: true,
    }));

    assert_eq!(may(&member(), Door::Reading, asked.clone()), theirs);
    assert_eq!(
        may(
            &key(lemonfiber_core::keys::Scope::Member {
                id: ASKING.to_owned(),
                name: "ana".to_owned(),
            }),
            Door::Reading,
            asked.clone()
        ),
        theirs
    );
    assert_eq!(
        may(&Caller::Operator, Door::Reading, asked.clone()),
        Permitted::This(asked)
    );
}

/// What a stop would interrupt and how the surface is served are answered to the operator
/// and to a key whose scope reaches reads, and refused to a member and to a key scoped to
/// one; neither is an action a key may call.
#[test]
fn what_a_stop_would_interrupt_and_how_the_surface_is_served_are_read_by_the_operator_and_read_keys(
) {
    use lemonfiber_core::keys::Scope;
    for command in [
        Command::InFlight {
            forms: vec!["tv".to_owned()],
            services: vec!["qbittorrent".to_owned()],
        },
        Command::Serving,
    ] {
        for caller in [
            Caller::Machine,
            Caller::Operator,
            key(Scope::Read),
            key(Scope::Act),
        ] {
            assert_eq!(
                may(&caller, Door::Reading, command.clone()),
                Permitted::This(command.clone()),
                "{caller:?}"
            );
        }
        let member_key = key(Scope::Member {
            id: ASKING.to_owned(),
            name: "ana".to_owned(),
        });
        for caller in [member(), member_key] {
            assert_eq!(
                may(&caller, Door::Reading, command.clone()),
                Permitted::Nothing,
                "{caller:?}"
            );
        }
        assert!(!callable_by_a_key(&command));
    }
}

/// The automations are the operator's: answered to them and to a key whose scope reaches
/// reads, refused to a member and to a key scoped to a member.
#[test]
fn the_automations_are_read_by_the_operator_and_a_reading_key_alone() {
    use lemonfiber_core::keys::Scope;
    for caller in [Caller::Operator, key(Scope::Read), key(Scope::Act)] {
        assert_eq!(
            may(
                &caller,
                Door::Reading,
                Command::Automations(Automating::List)
            ),
            Permitted::This(Command::Automations(Automating::List))
        );
    }
    let theirs = key(Scope::Member {
        id: ASKING.to_owned(),
        name: "ana".to_owned(),
    });
    for caller in [member(), theirs] {
        assert_eq!(
            may(
                &caller,
                Door::Reading,
                Command::Automations(Automating::List)
            ),
            Permitted::Nothing
        );
    }
}

mod automations;
mod companion;
mod extending;
mod subtitles;
mod surfacing;
mod undoing;
