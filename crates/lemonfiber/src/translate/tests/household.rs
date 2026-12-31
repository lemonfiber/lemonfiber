//! Requests the household makes and the allowances it is given, as commands.

use super::*;
use lemonfiber::cli::{RawCode, RawInvite, RawReissue, RawWhom};
use lemonfiber_core::app::Whom;
use lemonfiber_core::app::{AskedWhere, Inviting, Reissuing};

/// The two flags that narrow a household word, as the command line took them.
fn whom(member: Option<String>, defaults: bool) -> RawWhom {
    RawWhom { member, defaults }
}

/// What a walk was asked for is words joined back into a title, and asking for
/// nothing in particular is a request rather than an omission.
#[test]
fn a_walk_is_asked_for_by_words_or_by_nothing() {
    let said = ["the".to_owned(), "big".to_owned(), "lebowski".to_owned()];
    assert_eq!(
        walked(&said),
        Command::Walkthrough {
            item: Some("the big lebowski".to_owned())
        }
    );
    assert_eq!(walked(&[]), Command::Walkthrough { item: None });
    assert_eq!(
        walked(&["   ".to_owned()]),
        Command::Walkthrough { item: None }
    );
}

/// The two things a single word can move forward go to two commands, because what
/// each answers with does not resemble the other.
#[test]
fn the_two_things_an_update_can_mean_go_to_two_commands() {
    let stack = moving(UpdateCommand::Stack {
        service: Some("sonarr".to_owned()),
        confirm: true,
        wait: true,
        interrupt: false,
        offer: Some("1a2b3c4d".to_owned()),
        approved: vec!["render@jellyfin".to_owned()],
    });
    assert!(
        matches!(stack, Command::Update(asked)
                 if asked.service.as_deref() == Some("sonarr")
                 && asked.confirm
                 && asked.underway == lemonfiber_core::update::run::Underway::Finishes
                 && asked.offer.as_deref() == Some("1a2b3c4d")
                 && asked.approved == ["render@jellyfin"]),
        "the stack's own fields are carried"
    );
    assert_eq!(
        moving(UpdateCommand::Itself { to: None }),
        Command::SelfUpdate { to: None }
    );
}

/// Naming no count takes the one a browser asking the same question is answered
/// with — the served read's own number, read from there rather than restated.
#[test]
fn a_shelf_with_no_count_takes_the_one_both_surfaces_share() {
    assert_eq!(
        super::super::held(whom(Some("Ada".to_owned()), false), counted(None)),
        Ok(Command::Held(lemonfiber_core::app::Shelf {
            member: Whom::Named("Ada".to_owned()),
            most: lemonfiber_api::read::table::A_SHELF,
        }))
    );
}

/// Refused rather than rounded, at both ends. Somebody who asked for a thousand and
/// was shown five hundred has been told that is the shelf.
#[test]
fn a_count_outside_what_one_shelf_shows_is_refused_at_either_end() {
    let ceiling = lemonfiber_api::read::table::MOST_AT_ONCE;
    assert!(super::super::held(whom(Some("Ada".to_owned()), false), counted(Some(0))).is_err());
    assert!(super::super::held(
        whom(Some("Ada".to_owned()), false),
        counted(Some(ceiling + 1))
    )
    .is_err());
    assert!(
        super::super::held(whom(Some("Ada".to_owned()), false), counted(Some(ceiling))).is_ok()
    );
}

/// One choice about what the household may ask for, as the command line took it.
fn allowing(
    member: Option<&str>,
    policy: Option<&str>,
    requests: Option<u32>,
    days: Option<u32>,
) -> Result<Command, u8> {
    household(
        whom(None, false),
        Some(HouseholdCommand::Allow {
            member: member.map(str::to_owned),
            policy: policy.map(str::to_owned),
            requests,
            days,
        }),
    )
}

/// Naming nothing under the word is the reading, narrowed or whole.
#[test]
fn naming_nothing_under_the_word_is_the_reading() {
    assert_eq!(
        household(whom(None, false), None),
        Ok(Command::Household { member: None })
    );
    assert_eq!(
        household(whom(Some("ana".to_owned()), false), None),
        Ok(Command::Household {
            member: Some(Whom::Named("ana".to_owned()))
        })
    );
}

/// The narrowing and a decision are two requests in one line, so the pair is
/// refused rather than one half being dropped.
#[test]
fn the_narrowing_and_a_decision_are_refused_together() {
    assert_eq!(
        household(
            whom(Some("ana".to_owned()), false),
            Some(HouseholdCommand::Approve {
                request: lemonfiber_core::collected::Reference::Filed(7)
            })
        ),
        Err(USAGE)
    );
}

/// A policy and a limit reach the choice as one value, for the house or one person.
#[test]
fn a_policy_and_a_limit_reach_the_choice_as_one_value() {
    assert_eq!(
        allowing(Some("ana"), Some("within-a-limit"), Some(5), Some(7)),
        Ok(Command::Allowing(Chosen {
            member: Some("ana".to_owned()),
            policy: Some(Policy::WithinALimit),
            quota: Some(Quota {
                requests: 5,
                days: 7
            }),
        }))
    );
}

/// Saying nothing about something carries nothing.
///
/// A run that named only a limit is not a run that chose to trust everybody, and a
/// value written here for a word nobody typed would be this surface deciding on the
/// household's behalf.
#[test]
fn saying_nothing_about_something_carries_nothing() {
    assert_eq!(
        allowing(None, None, Some(3), Some(30)),
        Ok(Command::Allowing(Chosen {
            member: None,
            policy: None,
            quota: Some(Quota {
                requests: 3,
                days: 30
            }),
        }))
    );
    assert_eq!(
        allowing(None, Some("trusted"), None, None),
        Ok(Command::Allowing(Chosen {
            member: None,
            policy: Some(Policy::Trusted),
            quota: None,
        }))
    );
}

/// A policy this build does not know is a usage error naming the ones there are.
#[test]
fn a_policy_this_build_does_not_know_is_a_usage_error() {
    assert_eq!(allowing(None, Some("generous"), None, None), Err(USAGE));
}

/// Approving and declining are the same command with different answers, and only
/// one of them carries a reason.
#[test]
fn approving_and_declining_are_one_command_with_two_answers() {
    assert_eq!(
        household(
            whom(None, false),
            Some(HouseholdCommand::Approve {
                request: lemonfiber_core::collected::Reference::Filed(7)
            })
        ),
        Ok(Command::Deciding(Decision {
            request: lemonfiber_core::collected::Reference::Filed(7),
            answer: Answer::LetThrough,
        }))
    );
    assert_eq!(
        household(
            whom(None, false),
            Some(HouseholdCommand::Decline {
                request: lemonfiber_core::collected::Reference::Filed(8),
                reason: "no room".to_owned(),
            })
        ),
        Ok(Command::Deciding(Decision {
            request: lemonfiber_core::collected::Reference::Filed(8),
            answer: Answer::TurnedDown {
                reason: "no room".to_owned()
            },
        }))
    );
}

/// Arranging an expiry, withdrawing it, and running on it are three requests.
///
/// **Naming nothing is the one that acts**, and it is a request rather than an
/// omission: an operator who has already said how long is too long is not saying it
/// again in order to act on it, and there is no period this surface would supply for
/// a run that named none.
#[test]
fn arranging_an_expiry_and_running_on_it_are_different_requests() {
    assert_eq!(
        household(
            whom(None, false),
            Some(HouseholdCommand::Expiring {
                after: Some(30),
                never: false,
            })
        ),
        Ok(Command::Expiring(Arranged::After(30)))
    );
    assert_eq!(
        household(
            whom(None, false),
            Some(HouseholdCommand::Expiring {
                after: None,
                never: true,
            })
        ),
        Ok(Command::Expiring(Arranged::Never))
    );
    assert_eq!(
        household(
            whom(None, false),
            Some(HouseholdCommand::Expiring {
                after: None,
                never: false,
            })
        ),
        Ok(Command::Expiring(Arranged::AsAgreed))
    );
}

/// Three flags at the command line are one choice in the core.
#[test]
fn an_invitation_carries_what_was_chosen_as_one_allowance() {
    assert_eq!(
        invitation(RawInvite {
            name: "ada".to_owned(),
            allowance: RawAllowance {
                libraries: vec!["Films".to_owned()],
                age_limit: Some(12),
                unrated: Some(RawUnrated::Block),
            },
            code: RawCode { code: true },
        }),
        Command::Invite(Inviting {
            name: "ada".to_owned(),
            allowance: Allowance {
                libraries: vec!["Films".to_owned()],
                age_limit: Some(12),
                unrated: Some(Unrated::HeldBack),
            },
            confirm: true,
            with_code: true,
        })
    );
}

/// Every flag reaches the core as it was written, and none of it is read here.
///
/// A shell that read `50%` would be a second answer to what a share means, and
/// the two would part company on the first change to either — which a
/// household would meet as an evening that went wrong on one surface and not
/// on another.
#[test]
fn what_was_asked_about_the_line_reaches_the_core_unread() {
    assert_eq!(
        sharing(RawBandwidth {
            down: Some("50%".to_owned()),
            up: Some("2MiB".to_owned()),
            active: Some("07:00-23:00".to_owned()),
            line: Some("60MiB/6MiB".to_owned()),
            cap: Some("1TiB".to_owned()),
            when_exceeded: Some("pause".to_owned()),
            unrestricted_for: Some(60),
        }),
        Command::Bandwidth(BandwidthAsked {
            down: Some("50%".to_owned()),
            up: Some("2MiB".to_owned()),
            active: Some("07:00-23:00".to_owned()),
            line: Some("60MiB/6MiB".to_owned()),
            cap: Some("1TiB".to_owned()),
            exceeded: Some("pause".to_owned()),
            unrestricted_for: Some(60),
        })
    );
}

/// Asked nothing, it asks the core for nothing — which is the reading.
#[test]
fn a_line_asked_about_and_not_changed_carries_no_answers() {
    assert_eq!(
        sharing(RawBandwidth {
            down: None,
            up: None,
            active: None,
            line: None,
            cap: None,
            when_exceeded: None,
            unrestricted_for: None,
        }),
        Command::Bandwidth(BandwidthAsked::default())
    );
}

/// Choosing for somebody a restore brought back names them, a yes to all of them names nobody,
/// and each carries the offer answered.
#[test]
fn a_choice_for_somebody_a_restore_brought_back_names_them_and_the_offer() {
    use lemonfiber::cli::ComesBackCommand;
    use lemonfiber_core::model::{Choice, Choosing};

    let name = || "ana".to_owned();
    let offer = || Some("00000000".to_owned());
    let keep_out = ComesBackCommand::KeepOut {
        name: name(),
        offer: offer(),
    };
    let agree = ComesBackCommand::Agree { offer: offer() };
    for (asked, choice, name) in [
        (keep_out, Choice::KeepOut, Some(name())),
        (agree, Choice::Agree, None),
    ] {
        assert_eq!(
            household(whom(None, false), Some(HouseholdCommand::ComesBack(asked))),
            Ok(Command::ComesBack(Choosing {
                choice,
                name: name.clone(),
                agreement: offer(),
            }))
        );
    }
}

/// Handing a device over names the person, and reaches the hand-off with that name.
#[test]
fn a_hand_off_names_whose_device_it_is() {
    assert_eq!(
        household(
            whom(None, false),
            Some(HouseholdCommand::Handoff {
                name: "ana".to_owned(),
            })
        ),
        Ok(Command::Handoff {
            name: "ana".to_owned(),
        })
    );
}

/// The household's defaults are a shelf of their own, and naming neither them nor a
/// member is refused: there is no whole-household shelf to fall back to.
#[test]
fn a_shelf_is_a_members_or_the_defaults() {
    assert_eq!(
        super::super::held(whom(None, true), counted(None)),
        Ok(Command::Held(lemonfiber_core::app::Shelf {
            member: Whom::Defaults,
            most: lemonfiber_api::read::table::A_SHELF,
        }))
    );
    assert_eq!(
        super::super::held(whom(None, false), counted(None)),
        Err(USAGE)
    );
}

/// The reading narrowed to the household's defaults is what somebody invited with
/// them would be told, and like a member's narrowing it is no part of a decision.
#[test]
fn the_reading_narrowed_to_the_defaults_is_no_part_of_a_decision() {
    assert_eq!(
        household(whom(None, true), None),
        Ok(Command::Household {
            member: Some(Whom::Defaults)
        })
    );
    assert_eq!(
        household(
            whom(None, true),
            Some(HouseholdCommand::Approve {
                request: lemonfiber_core::collected::Reference::Filed(7)
            })
        ),
        Err(USAGE)
    );
}

/// A shelf read asked for nothing but how much of it.
fn counted(most: Option<u32>) -> lemonfiber::cli::RawShelf {
    lemonfiber::cli::RawShelf {
        most,
        title: None,
        part_way: false,
    }
}

/// One title, or what was part-way through, is its own read on the same shelf.
#[test]
fn a_title_or_what_was_part_way_through_is_read_off_the_same_shelf() {
    use lemonfiber_core::app::Viewing;
    let asked = |title: Option<&str>, part_way: bool| lemonfiber::cli::RawShelf {
        most: None,
        title: title.map(str::to_owned),
        part_way,
    };
    assert_eq!(
        super::super::held(
            whom(Some("Ada".to_owned()), false),
            asked(Some("f1"), false)
        ),
        Ok(Command::Viewing(Viewing::Title {
            member: Whom::Named("Ada".to_owned()),
            id: "f1".to_owned(),
        }))
    );
    assert_eq!(
        super::super::held(whom(Some("Ada".to_owned()), false), asked(None, true)),
        Ok(Command::Viewing(Viewing::PartWay {
            member: Whom::Named("Ada".to_owned()),
            most: lemonfiber_core::screening::A_FEW,
        }))
    );
}

/// A grant and a player's progress are a member's, named the way they sign in.
#[test]
fn a_grant_and_progress_are_addressed_to_somebody() {
    use lemonfiber::cli::HouseholdCommand;
    use lemonfiber_core::app::Viewing;
    use lemonfiber_core::ports::service::HowFar;
    assert_eq!(
        super::super::household(
            whom(None, false),
            Some(HouseholdCommand::Grant {
                name: "ana".to_owned(),
                device: "a-phone-0123".to_owned(),
            })
        ),
        Ok(Command::Viewing(Viewing::Grant {
            member: "ana".to_owned(),
            device: "a-phone-0123".to_owned(),
        }))
    );
    assert_eq!(
        super::super::household(
            whom(None, false),
            Some(HouseholdCommand::Watched {
                name: "ana".to_owned(),
                id: "f1".to_owned(),
                at: 90,
                ended: true,
            })
        ),
        Ok(Command::Viewing(Viewing::Watched {
            member: "ana".to_owned(),
            id: "f1".to_owned(),
            how_far: HowFar {
                position: 90,
                ended: true,
            },
        }))
    );
    assert_eq!(
        super::super::household(
            whom(None, false),
            Some(HouseholdCommand::SubtitleFlag {
                name: "ana".to_owned(),
                id: "f1".to_owned(),
                language: "nl".to_owned(),
            })
        ),
        Ok(Command::Viewing(Viewing::FlagSubtitle {
            member: "ana".to_owned(),
            id: "f1".to_owned(),
            language: "nl".to_owned(),
        }))
    );
}

/// A search is made as somebody, its words joined back into the title they said, and an
/// ask names the title, its kind and the seasons of it.
#[test]
fn a_search_and_an_ask_are_made_as_somebody_in_the_house() {
    use lemonfiber::cli::{HouseholdCommand, Wished};
    use lemonfiber_core::app::Wishing;
    use lemonfiber_core::ports::media::Kind;
    use lemonfiber_core::ports::service::Wish;
    assert_eq!(
        super::super::household(
            whom(None, false),
            Some(HouseholdCommand::Search {
                name: "ana".to_owned(),
                term: vec!["harbour".to_owned(), "lights".to_owned()],
                after: Some("next-place".to_owned()),
                kind: None,
                unit: None,
            })
        ),
        Ok(Command::Wish(Wishing::Find {
            member: "ana".to_owned(),
            term: "harbour lights".to_owned(),
            after: Some("next-place".to_owned()),
            unit: None,
        }))
    );
    for (wished, kind) in [(Wished::Tv, Kind::Tv), (Wished::Movies, Kind::Movies)] {
        assert_eq!(
            super::super::household(
                whom(None, false),
                Some(HouseholdCommand::Ask {
                    name: "ana".to_owned(),
                    id: "1399".to_owned(),
                    kind: wished,
                    unit: None,
                    seasons: vec![2, 3],
                    found: None,
                })
            ),
            Ok(Command::Wish(Wishing::Ask {
                member: "ana".to_owned(),
                wish: Wish {
                    id: "1399".to_owned(),
                    kind,
                    seasons: vec![2, 3],
                },
                found: None,
            }))
        );
    }
}

#[test]
fn music_and_books_are_searched_and_asked_for_by_unit_their_medium_s_first_by_default() {
    use lemonfiber::cli::{Collected, HouseholdCommand, Wished, Within};
    use lemonfiber_core::app::Wishing;
    use lemonfiber_core::collected::Unit;
    use lemonfiber_core::ports::service::{BookUnit, MusicUnit};
    let search = |kind, unit| {
        super::super::household(
            whom(None, false),
            Some(HouseholdCommand::Search {
                name: "ana".to_owned(),
                term: vec!["blue".to_owned()],
                after: None,
                kind,
                unit,
            }),
        )
    };
    let found = |unit| {
        Ok(Command::Wish(Wishing::Find {
            member: "ana".to_owned(),
            term: "blue".to_owned(),
            after: None,
            unit,
        }))
    };
    assert_eq!(
        search(Some(Collected::Music), None),
        found(Some(Unit::Music(MusicUnit::Album)))
    );
    assert_eq!(
        search(None, Some(Within::Series)),
        found(Some(Unit::Books(BookUnit::Series)))
    );
    assert_eq!(
        search(Some(Collected::Books), Some(Within::Author)),
        found(Some(Unit::Books(BookUnit::Author)))
    );
    assert_eq!(
        search(None, Some(Within::Album)),
        found(Some(Unit::Music(MusicUnit::Album)))
    );
    assert_eq!(
        search(Some(Collected::Music), Some(Within::Book)),
        Err(USAGE)
    );

    let ask = |kind, unit, seasons| {
        super::super::household(
            whom(None, false),
            Some(HouseholdCommand::Ask {
                name: "ana".to_owned(),
                id: "mbid-1".to_owned(),
                kind,
                unit,
                seasons,
                found: None,
            }),
        )
    };
    assert_eq!(
        ask(Wished::Books, None, Vec::new()),
        Ok(Command::Wish(Wishing::Collect {
            member: "ana".to_owned(),
            unit: Unit::Books(BookUnit::Book),
            reference: "mbid-1".to_owned(),
            found: None,
        }))
    );
    assert_eq!(
        ask(Wished::Music, Some(Within::Artist), Vec::new()),
        Ok(Command::Wish(Wishing::Collect {
            member: "ana".to_owned(),
            unit: Unit::Music(MusicUnit::Artist),
            reference: "mbid-1".to_owned(),
            found: None,
        }))
    );
    assert_eq!(ask(Wished::Music, None, vec![1]), Err(USAGE));
    assert_eq!(ask(Wished::Tv, Some(Within::Album), Vec::new()), Err(USAGE));
    assert_eq!(
        ask(Wished::Music, Some(Within::Book), Vec::new()),
        Err(USAGE)
    );
    assert_eq!(
        super::super::household(
            whom(None, false),
            Some(HouseholdCommand::Kinds {
                name: "ana".to_owned()
            }),
        ),
        Ok(Command::Wish(Wishing::Kinds {
            member: "ana".to_owned()
        }))
    );
}

/// Each word about watching reaches the core as the one request it names: what is
/// playing, a member's channels, a channel opened, a stream kept or closed, and a title
/// in a browser from a new session or a pass; two at once, or neither, is a usage error.
#[test]
fn each_word_about_watching_reaches_the_core_as_the_one_request_it_names() {
    use super::super::watching;
    use lemonfiber::cli::{RawPlay, RawTune, Watching};
    use lemonfiber_core::app::{Live, PlayFrom, Viewing};

    let ada = || Some("ada".to_owned());
    assert!(matches!(
        watching(Watching::Playing { member: ada() }),
        Ok(Command::Playing { member }) if member == ada()
    ));
    assert!(matches!(
        watching(Watching::Channels { member: None }),
        Ok(Command::Viewing(Viewing::Channels { member })) if member.is_empty()
    ));
    assert!(matches!(
        watching(Watching::Guide { member: ada() }),
        Ok(Command::Viewing(Viewing::Guide { member })) if Some(member.clone()) == ada()
    ));
    assert!(matches!(
        watching(Watching::Guide { member: None }),
        Ok(Command::Viewing(Viewing::Guide { member })) if member.is_empty()
    ));

    let tuned = |channel: Option<&str>, stream: Option<&str>, stop: bool, device: Option<&str>| {
        watching(Watching::Tune(RawTune {
            channel: channel.map(str::to_owned),
            member: ada(),
            stream: stream.map(str::to_owned),
            stop,
            device: device.map(str::to_owned),
        }))
    };
    let tune = |channel, stream, stop| tuned(channel, stream, stop, None);
    for (asked, live) in [
        (tune(Some("c1"), None, false), Live::Open("c1".to_owned())),
        (
            tuned(Some("c1"), None, false, Some("a-browser-01")),
            Live::OpenInBrowser {
                channel: "c1".to_owned(),
                device: "a-browser-01".to_owned(),
            },
        ),
        (
            tune(None, Some("ls1"), false),
            Live::Renew("ls1".to_owned()),
        ),
        (tune(None, Some("ls1"), true), Live::Stop("ls1".to_owned())),
    ] {
        assert!(
            matches!(&asked, Ok(Command::Viewing(Viewing::Tune { member, live: asked, .. }))
                     if member == "ada" && *asked == live),
            "{live:?}"
        );
    }
    assert_eq!(tune(Some("c1"), Some("ls1"), false).err(), Some(USAGE));
    assert_eq!(tune(None, None, false).err(), Some(USAGE));
    assert_eq!(
        tuned(None, Some("ls1"), false, Some("a-browser-01")).err(),
        Some(USAGE)
    );
    assert_eq!(
        tuned(None, Some("ls1"), true, Some("a-browser-01")).err(),
        Some(USAGE)
    );

    let play = |device: Option<&str>, pass: Option<&str>| {
        watching(Watching::Play(RawPlay {
            item: "f1".to_owned(),
            member: None,
            device: device.map(str::to_owned),
            pass: pass.map(str::to_owned),
        }))
    };
    for (asked, from) in [
        (
            play(Some("a-phone-0123"), None),
            PlayFrom::Device("a-phone-0123".to_owned()),
        ),
        (
            play(None, Some("a-pass")),
            PlayFrom::Pass("a-pass".to_owned()),
        ),
    ] {
        assert!(
            matches!(&asked, Ok(Command::Viewing(Viewing::Play { id, from: asked, member, .. }))
                     if id == "f1" && *asked == from && member.is_empty()),
            "a play from a device or a pass"
        );
    }
    assert_eq!(
        play(Some("a-phone-0123"), Some("a-pass")).err(),
        Some(USAGE)
    );
    assert_eq!(play(None, None).err(), Some(USAGE));
}

/// Whose reset it is, a code, a lost device and the yes to it each reach the core as they were
/// typed, asked at the command line.
#[test]
fn a_reset_carries_each_word_it_was_given() {
    for (code, lost, confirm) in [
        (false, false, false),
        (true, false, false),
        (false, true, false),
        (false, true, true),
    ] {
        assert_eq!(
            reissued(RawReissue {
                name: "ada".to_owned(),
                code: RawCode { code },
                lost,
                confirm,
            }),
            Command::Reissue(Reissuing {
                name: "ada".to_owned(),
                with_code: code,
                lost,
                confirm,
                asked: AskedWhere::Terminal,
            })
        );
    }
}
