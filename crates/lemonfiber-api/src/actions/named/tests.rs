use lemonfiber_core::app::Command;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::update::run::Interrupting;

use super::{carried, KEY_CALLABLE, OFFERED};
use crate::actions::{Arguments, Handed, TAKES_AGREEMENT};
use crate::entitled::callable_by_a_key;

/// A carrier holding something for every argument any action reads, agreed to or not.
///
/// Full on purpose, and only for the one question below: whether an action's command
/// changes with `confirm`. An action reading an argument it was not handed would come
/// to the same command either way and say nothing, so every argument is handed.
fn everything(confirm: bool) -> Arguments {
    Arguments {
        address: Some("http://192.168.1.20:8096".to_owned()),
        household_address: Some("https://films.example.org".to_owned()),
        certificate: Some("ab".repeat(32)),
        folder_there: Some("/media".to_owned()),
        server_password: Some(Handed("a password".to_owned())),
        names: vec!["ana".to_owned()],
        forget: Some(true),
        signers: Vec::new(),
        declined: vec!["SONARR_API_KEY@komga".to_owned()],
        forms: vec!["tv".to_owned()],
        services: vec!["sonarr".to_owned()],
        wait: true.into(),
        interrupt: Interrupting::Never,
        service: Some("sonarr".to_owned()),
        name: Some("ana".to_owned()),
        device: Some("a-phone-0123".to_owned()),
        id: Some("0123456789abcdef0123456789abcdef".to_owned()),
        position: Some(1),
        ended: Some(true),
        stream: Some("0123456789abcdef0123456789abcdef".to_owned()),
        stop: Some(true),
        pass: Some(Handed("a-pass".to_owned())),
        item_id: Some(lemonfiber_core::ports::service::CuratorId::from(7)),
        language: Some("nl".to_owned()),
        code: Some(Handed("482913".to_owned())),
        password: Some(Handed("a password".to_owned())),
        tail: Some(20),
        severity: Some("warn".to_owned()),
        text: Some("disk".to_owned()),
        kind: Some("movies".to_owned()),
        unit: None,
        seasons: Vec::new(),
        libraries: vec!["Films".to_owned()],
        age_limit: Some(12),
        unrated: Some("allow".to_owned()),
        key: Some("DATA_ROOT".to_owned()),
        secret: Some("vpn:private-key".to_owned()),
        value: Some(Handed("/srv".to_owned())),
        values: [("gluetun:countries".to_owned(), "Belgium".to_owned())].into(),
        settings: vec!["gluetun:countries".to_owned()],
        credential: Some("SONARR_API_KEY".to_owned()),
        preset: Some("balanced".to_owned()),
        media_type: Some("tv".to_owned()),
        archive: Some("lemonfiber-full-1700000000.tar.gz".to_owned()),
        at: Some(Instant::from_seconds(1_700_000_000)),
        repoint: true,
        write: true,
        logs: Some(12),
        filenames: true.into(),
        reveal: vec!["INDEXER_KEY".to_owned()],
        only: Some(crate::actions::Only::One("vpn.killswitch".to_owned())),
        check: Some("vpn.unprotected".to_owned()),
        disruptive: true.into(),
        offer: Some("0f0f0f0f".to_owned()),
        agreed: vec!["vpn.unprotected".to_owned()],
        confirm,
        now: true.into(),
        item: Some("Sintel".to_owned()),
        term: Some("The Expanse".to_owned()),
        season: Some(2),
        download: Some("A.Show.S01E01.1080p".to_owned()),
        policy: Some("within-a-limit".to_owned()),
        requests: Some(5),
        days: Some(30),
        request: Some("7".to_owned()),
        reason: Some("there is no room this month".to_owned()),
        capability: Some("indexer.search".to_owned()),
        plugin: Some("komga".to_owned()),
        recipe: Some("rescan".to_owned()),
        source: Some("./plugins/komga".to_owned()),
        approved: vec!["token@metadata.example.org".to_owned()],
        tier: Some("services".to_owned()),
        kept: Some("watch".to_owned()),
        down: Some("37%".to_owned()),
        up: Some("37%".to_owned()),
        active: Some("06:30-22:45".to_owned()),
        line: Some("60MiB/6MiB".to_owned()),
        tracker: Some("IPTorrents".to_owned()),
        filter: Some("films".to_owned()),
        hidden: Some(true),
        cap: Some("1TiB".to_owned()),
        exceeded: Some("pause".to_owned()),
        unrestricted_for: Some(37),
        dry_run: true.into(),
        inputs: Vec::new(),
        backends: Vec::new(),
        found: None,
    }
}

/// An action whose command changes with `confirm` reads it, and one the table does not
/// list as taking it is refused before it gets to — which is how every migration was
/// refusing the yes it carried out on. So every action that reads it is listed.
#[test]
fn every_action_that_reads_the_agreement_is_listed_as_taking_it() {
    let mut reading: Vec<&str> = Vec::new();
    let mut unanswered: Vec<&str> = Vec::new();
    for action in OFFERED {
        let without = carried(action, everything(false));
        let with = carried(action, everything(true));
        if without.is_err() && with.is_err() {
            unanswered.push(action);
        }
        if without != with {
            reading.push(action);
        }
    }
    // An action refusing a full carrier agreed to or not tells this nothing about
    // itself, so none may. One refused only without the yes has said it reads it.
    assert_eq!(
        unanswered,
        Vec::<&str>::new(),
        "refused a full carrier either way"
    );
    let unlisted: Vec<&&str> = reading
        .iter()
        .filter(|action| !TAKES_AGREEMENT.contains(action))
        .collect();
    assert_eq!(
        unlisted,
        Vec::<&&str>::new(),
        "these read confirm, and the table refuses it before they can"
    );
    assert!(
        reading.contains(&"migrate-adopt") && reading.contains(&"forget"),
        "and the sweep sees the reads it exists to find: {reading:?}"
    );
}

/// The published list and the rule that decides are the same list.
///
/// Every action is reached from nothing, from a full carrier and from a full carrier
/// agreed to, and is callable by a key if any of those reaches a command the rule lets
/// a key call. A name published that no key could call would send a program to a
/// refusal; an action a key can call that is not published is one an operator was
/// never told about.
#[test]
fn what_a_key_may_call_is_exactly_what_is_published() {
    let callable: Vec<&str> = OFFERED
        .iter()
        .copied()
        .filter(|action| {
            [Arguments::default(), everything(false), everything(true)]
                .into_iter()
                .filter_map(|given| carried(action, given).ok())
                .any(|command| callable_by_a_key(&command))
        })
        .collect();
    let mut published: Vec<&str> = KEY_CALLABLE.iter().map(|by| by.action).collect();
    let mut reached = callable.clone();
    published.sort_unstable();
    reached.sort_unstable();
    assert_eq!(reached, published);
}

/// Everything about the operator's own media server is asked by the operator signed in, and so
/// is the setting one of its actions records.
#[test]
fn no_key_acts_on_the_operators_own_media_server() {
    for action in [
        "media-server-connect",
        "media-server-address",
        "media-server-let-in",
        "media-server-folder",
        "media-server-disconnect",
        "settings-set",
        "settings-clear",
    ] {
        let command = carried(action, everything(true));
        assert!(
            command.is_ok_and(|command| !callable_by_a_key(&command)),
            "{action}"
        );
    }
}

/// A key may not accept a disturbing check's offer: only the operator says yes to
/// taking the system down, even where diagnosing it is a key's to ask.
#[test]
fn a_key_may_diagnose_but_not_accept_what_a_diagnosis_offers() {
    let accepting = carried("accept", everything(true));
    assert!(accepting.is_ok_and(|command| !callable_by_a_key(&command)));
    let widened = Arguments {
        disruptive: true.into(),
        ..Arguments::default()
    };
    let diagnosing = carried("diagnose", widened);
    assert!(diagnosing.is_ok_and(|command| callable_by_a_key(&command)));
}

/// A restart and a pause or a resume leave the stack where one call left it, however
/// often they are asked, while an update and a disturbing diagnosis can each leave it
/// somewhere a first call did not, so only the first three are published as safe to
/// repeat.
#[test]
fn only_what_a_second_call_leaves_where_the_first_did_is_published_as_idempotent() {
    let repeatable: Vec<&str> = KEY_CALLABLE
        .iter()
        .filter(|by| by.idempotent)
        .map(|by| by.action)
        .collect();
    assert_eq!(
        repeatable,
        ["restart", "downloads-pause", "downloads-resume"]
    );
}

/// Only an action that can be rehearsed has an offer to answer, and every key-callable
/// one that can be rehearsed answers one.
#[test]
fn a_key_callable_action_answers_an_offer_exactly_where_it_can_be_rehearsed() {
    for callable in crate::contract::Contract::describe().key_callable {
        assert_eq!(
            callable.moved.is_some(),
            callable.rehearsal,
            "{}",
            callable.action
        );
        if let Some(code) = callable.moved {
            assert!(
                lemonfiber_core::agreement::MOVED
                    .iter()
                    .any(|moved| moved.as_str() == code),
                "{code} is not a published moved offer"
            );
        }
    }
}

/// `space` narrows to what is carried with its offer, and refuses a list naming nothing and
/// a narrowing with no offer; a diagnosis takes a bare name and refuses a list.
#[test]
fn only_is_a_list_on_space_and_one_name_on_a_diagnosis() {
    use crate::actions::{Only, Refused};

    let spacing = |offer: Option<&str>, only: Only| {
        carried(
            "space",
            Arguments {
                offer: offer.map(ToOwned::to_owned),
                only: Some(only),
                ..Arguments::default()
            },
        )
    };
    let listed = || Only::Several(vec!["orphaned".to_owned()]);
    assert!(matches!(
        spacing(Some("the-offer"), listed()),
        Ok(Command::Space(lemonfiber_core::app::Reclaiming { agreement: Some(offer), only }))
            if offer == "the-offer" && only == ["orphaned"]
    ));
    assert_eq!(
        spacing(None, listed()).err(),
        Some(Refused::Missing {
            action: "space".to_owned(),
            argument: "offer".to_owned(),
        })
    );
    assert!(matches!(
        spacing(Some("the-offer"), Only::One("orphaned".to_owned())),
        Ok(Command::Space(lemonfiber_core::app::Reclaiming { only, .. })) if only == ["orphaned"]
    ));
    assert!(matches!(
        spacing(Some("the-offer"), Only::Several(Vec::new())),
        Err(Refused::Unrecognised { argument, .. }) if argument == "only"
    ));
    assert!(matches!(
        carried(
            "diagnose",
            Arguments {
                only: Some(listed()),
                disruptive: crate::actions::Disturbing::Included,
                ..Arguments::default()
            },
        ),
        Err(Refused::Unrecognised { argument, .. }) if argument == "only"
    ));
}

/// A start answering an install and a start of named services are different requests, so
/// the pair is refused; alone, a start and a switch each carry the offer to their command.
#[test]
fn a_start_carries_its_offer_and_refuses_it_alongside_named_services() {
    let answering = |forms: &[&str], services: &[&str]| Arguments {
        forms: forms.iter().map(ToString::to_string).collect(),
        services: services.iter().map(ToString::to_string).collect(),
        offer: Some("the-offer".to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        crate::actions::named("up", answering(&[], &["sonarr"])).err(),
        Some(crate::actions::Refused::Together {
            action: "up".to_owned(),
            argument: "offer".to_owned(),
            alongside: "services".to_owned(),
        })
    );
    assert!(matches!(
        carried("up", answering(&[], &[])),
        Ok(Command::Up { offer: Some(agreed), .. }) if agreed.offer == "the-offer"
    ));
    assert!(matches!(
        carried("switch", answering(&["tv"], &[])),
        Ok(Command::Switch { offer: Some(agreed), .. }) if agreed.offer == "the-offer"
    ));
}

/// A start's approvals stand beside its offer and reach its command with it; approvals
/// with no offer are refused for the offer they lack.
#[test]
fn a_start_carries_its_approvals_beside_its_offer_and_refuses_them_without_one() {
    let approving = |offer: Option<&str>| Arguments {
        forms: vec!["tv".to_owned()],
        offer: offer.map(str::to_owned),
        approved: vec!["render@jellyfin".to_owned()],
        ..Arguments::default()
    };
    assert!(matches!(
        carried("up", approving(Some("the-offer"))),
        Ok(Command::Up { offer: Some(agreed), .. }) if agreed.approved == ["render@jellyfin"]
    ));
    assert!(matches!(
        carried("switch", approving(Some("the-offer"))),
        Ok(Command::Switch { offer: Some(agreed), .. }) if agreed.approved == ["render@jellyfin"]
    ));
    assert_eq!(
        crate::actions::named("switch", approving(None)).err(),
        Some(crate::actions::Refused::Missing {
            action: "switch".to_owned(),
            argument: "offer".to_owned(),
        })
    );
}

/// Progress without how far in is refused by the argument it lacks, and a grant
/// without a device likewise.
#[test]
fn progress_without_a_position_and_a_grant_without_a_device_are_refused_by_name() {
    let missing = |action: &str, argument: &str| crate::actions::Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    };
    let watched = Arguments {
        id: Some("0123456789abcdef0123456789abcdef".to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        super::viewing::asked_for("watched", watched).err(),
        Some(missing("watched", "position"))
    );
    assert_eq!(
        super::viewing::asked_for("grant", Arguments::default()).err(),
        Some(missing("grant", "device"))
    );
}

/// Ending a grant without the plugin that holds it, or without the credential it is of,
/// is refused by the argument it lacks.
#[test]
fn a_revoke_without_its_plugin_or_its_credential_is_refused_by_name() {
    let missing = |argument: &str| crate::actions::Refused::Missing {
        action: "credentials-revoke".to_owned(),
        argument: argument.to_owned(),
    };
    let held = Arguments {
        plugin: Some("reader".to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        super::extending::asked_for("credentials-revoke", Arguments::default()).err(),
        Some(missing("plugin"))
    );
    assert_eq!(
        super::extending::asked_for("credentials-revoke", held).err(),
        Some(missing("credential"))
    );
}

/// Granting a credential without the plugin that waits for it, or without the credential,
/// is refused by the argument it lacks, and one naming both asks the core for that grant.
#[test]
fn a_grant_is_asked_by_its_plugin_and_its_credential() {
    use lemonfiber_core::app::Asking;
    let missing = |argument: &str| crate::actions::Refused::Missing {
        action: "credentials-grant".to_owned(),
        argument: argument.to_owned(),
    };
    let held = Arguments {
        plugin: Some("reader".to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        super::extending::asked_for("credentials-grant", Arguments::default()).err(),
        Some(missing("plugin"))
    );
    assert_eq!(
        super::extending::asked_for("credentials-grant", held.clone()).err(),
        Some(missing("credential"))
    );
    let named = Arguments {
        credential: Some("LIBRARY_CURATE_TV_API_KEY".to_owned()),
        ..held
    };
    assert!(matches!(
        super::extending::asked_for("credentials-grant", named),
        Ok(Command::Credentials(Asking::Grant { plugin, credential, agreement: None }))
            if plugin == "reader" && credential == "LIBRARY_CURATE_TV_API_KEY"
    ));
}

/// What an install or an update is told to decline reaches the core's consent beside what
/// it is told to approve.
#[test]
fn a_decline_reaches_the_consent_of_an_install_and_an_update() {
    use lemonfiber_core::app::plugins::Asked;
    let asking = Arguments {
        plugin: Some("reader".to_owned()),
        source: Some("./plugins/reader".to_owned()),
        approved: vec!["a@b".to_owned()],
        declined: vec!["LIBRARY_CURATE_TV_API_KEY@reader".to_owned()],
        ..Arguments::default()
    };
    for action in ["plugin-install", "plugin-update"] {
        let consent = match super::extending::asked_for(action, asking.clone()) {
            Ok(Command::Plugins(
                Asked::Install { consent, .. } | Asked::Update { consent, .. },
            )) => Some(consent),
            _ => None,
        };
        assert!(
            consent.is_some_and(|consent| consent.approved == ["a@b"]
                && consent.declined == ["LIBRARY_CURATE_TV_API_KEY@reader"]),
            "{action}"
        );
    }
}

/// An ask without the title or its kind is refused by the argument it lacks, a kind that
/// is neither is refused naming both, and an ask naming nobody is the core's to refuse.
#[test]
fn an_ask_is_refused_by_what_it_lacks_and_a_kind_that_is_neither() {
    use lemonfiber_core::app::{Command, Wishing};
    use lemonfiber_core::ports::media::Kind;
    let missing = |argument: &str| crate::actions::Refused::Missing {
        action: "ask".to_owned(),
        argument: argument.to_owned(),
    };
    let titled = |kind: Option<&str>| Arguments {
        id: Some("603".to_owned()),
        kind: kind.map(str::to_owned),
        unit: None,
        ..Arguments::default()
    };
    assert_eq!(
        super::wishing::asked_for(Arguments::default()).err(),
        Some(missing("id"))
    );
    assert_eq!(
        super::wishing::asked_for(titled(None)).err(),
        Some(missing("kind"))
    );
    assert_eq!(
        super::wishing::asked_for(titled(Some("film"))).err(),
        Some(crate::actions::Refused::Unrecognised {
            argument: "kind".to_owned(),
            offered: "film is none of movies, tv, music and books".to_owned(),
        })
    );
    assert!(matches!(
        super::wishing::asked_for(titled(Some("movies"))),
        Ok(Command::Wish(Wishing::Ask { member, wish, found: None }))
            if member.is_empty() && wish.kind == Kind::Movies && wish.seasons.is_empty()
    ));
}

/// Music and books are asked for by unit, their medium's first where none is named; a
/// unit of the other medium, a unit for a film and seasons for music are refused.
#[test]
fn music_and_books_are_asked_for_by_unit() {
    use lemonfiber_core::app::{Command, Wishing};
    use lemonfiber_core::collected::Unit;
    use lemonfiber_core::ports::service::{BookUnit, MusicUnit};
    let asked = |kind: &str, unit: Option<&str>, seasons: Vec<u32>| {
        super::wishing::asked_for(Arguments {
            id: Some("mbid-1".to_owned()),
            kind: Some(kind.to_owned()),
            unit: unit.map(str::to_owned),
            seasons,
            ..Arguments::default()
        })
    };
    assert!(matches!(
        asked("music", None, Vec::new()),
        Ok(Command::Wish(Wishing::Collect { unit: Unit::Music(MusicUnit::Album), reference, .. }))
            if reference == "mbid-1"
    ));
    assert!(matches!(
        asked("books", Some("author"), Vec::new()),
        Ok(Command::Wish(Wishing::Collect {
            unit: Unit::Books(BookUnit::Author),
            ..
        }))
    ));
    assert!(matches!(
        asked("music", Some("series"), Vec::new()),
        Err(crate::actions::Refused::Unrecognised { argument, .. }) if argument == "unit"
    ));
    assert!(matches!(
        asked("movies", Some("album"), Vec::new()),
        Err(crate::actions::Refused::Unwanted { argument, .. }) if argument == "unit"
    ));
    assert!(matches!(
        asked("books", None, vec![1]),
        Err(crate::actions::Refused::Unwanted { argument, .. }) if argument == "seasons"
    ));
}

/// A phone's word that a wake arrived is refused by the argument it lacks.
#[test]
fn a_wake_confirmed_without_its_endpoint_or_its_id_is_refused_by_what_it_lacks() {
    let missing = |argument: &str| crate::actions::Refused::Missing {
        action: "push-woken".to_owned(),
        argument: argument.to_owned(),
    };
    let named = Arguments {
        name: Some("pixel".to_owned()),
        ..Arguments::default()
    };
    assert_eq!(
        super::notifying::asked_for("push-woken", Arguments::default()).err(),
        Some(missing("name"))
    );
    assert_eq!(
        super::notifying::asked_for("push-woken", named).err(),
        Some(missing("id"))
    );
}

/// A channel beside a stream or a stop, a browser's device beside a stream, and a device
/// beside a pass, each name two requests, so the pair is refused before either command is
/// looked for.
#[test]
fn a_live_or_browser_request_naming_two_at_once_is_refused() {
    let id = || Some("0123456789abcdef0123456789abcdef".to_owned());
    for (action, given, argument, alongside) in [
        (
            "tune",
            Arguments {
                id: id(),
                stream: id(),
                ..Arguments::default()
            },
            "id",
            "stream",
        ),
        (
            "tune",
            Arguments {
                id: id(),
                stop: Some(true),
                ..Arguments::default()
            },
            "id",
            "stop",
        ),
        (
            "tune",
            Arguments {
                device: Some("a-browser-01".to_owned()),
                stream: id(),
                ..Arguments::default()
            },
            "device",
            "stream",
        ),
        (
            "play",
            Arguments {
                id: id(),
                device: Some("a-phone-0123".to_owned()),
                pass: Some(Handed("a-pass".to_owned())),
                ..Arguments::default()
            },
            "device",
            "pass",
        ),
    ] {
        assert_eq!(
            crate::actions::named(action, given).err(),
            Some(crate::actions::Refused::Together {
                action: action.to_owned(),
                argument: argument.to_owned(),
                alongside: alongside.to_owned(),
            })
        );
    }
}

/// A stream names one to renew, a stream with a stop one to close, a channel with a
/// browser's device one opened for that browser, and neither with no channel is refused
/// by the id it lacks; a pass alone plays from that pass, and neither a
/// device nor a pass is refused by the device it lacks.
#[test]
fn a_live_or_browser_request_comes_to_the_one_thing_it_names() {
    use lemonfiber_core::app::{Live, PlayFrom, Viewing};
    let stream = || Some("0123456789abcdef0123456789abcdef".to_owned());
    let live = |given: Arguments| match super::viewing::asked_for("tune", given) {
        Ok(Command::Viewing(Viewing::Tune { live, .. })) => Ok(live),
        other => Err(other.err()),
    };
    assert_eq!(
        live(Arguments {
            stream: stream(),
            ..Arguments::default()
        }),
        Ok(Live::Renew("0123456789abcdef0123456789abcdef".to_owned()))
    );
    assert_eq!(
        live(Arguments {
            stream: stream(),
            stop: Some(true),
            ..Arguments::default()
        }),
        Ok(Live::Stop("0123456789abcdef0123456789abcdef".to_owned()))
    );
    let missing = |action: &str, argument: &str| crate::actions::Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    };
    assert_eq!(live(Arguments::default()), Err(Some(missing("tune", "id"))));
    assert_eq!(
        live(Arguments {
            id: Some("c1".to_owned()),
            ..Arguments::default()
        }),
        Ok(Live::Open("c1".to_owned()))
    );
    assert_eq!(
        live(Arguments {
            id: Some("c1".to_owned()),
            device: Some("a-browser-01".to_owned()),
            ..Arguments::default()
        }),
        Ok(Live::OpenInBrowser {
            channel: "c1".to_owned(),
            device: "a-browser-01".to_owned(),
        })
    );

    let from = |given: Arguments| match super::viewing::asked_for("play", given) {
        Ok(Command::Viewing(Viewing::Play { from, .. })) => Ok(from),
        other => Err(other.err()),
    };
    assert_eq!(
        from(Arguments {
            id: stream(),
            pass: Some(Handed("a-pass".to_owned())),
            ..Arguments::default()
        }),
        Ok(PlayFrom::Pass("a-pass".to_owned()))
    );
    assert_eq!(
        from(Arguments {
            id: stream(),
            ..Arguments::default()
        }),
        Err(Some(missing("play", "device")))
    );
}

/// A pass handed in is never shown where the arguments are debugged.
#[test]
fn a_handed_pass_is_withheld_where_it_is_debugged() {
    assert_eq!(
        format!("{:?}", Handed("a-sealed-pass".to_owned())),
        lemonfiber_core::model::WITHHELD
    );
}

/// A recipe's input is never shown where the arguments are debugged, since what follows
/// its `=` may be a secret.
#[test]
fn an_input_is_withheld_where_the_arguments_are_debugged() {
    let given = Arguments {
        inputs: vec![Handed("password=a-sealed-input".to_owned())],
        ..Arguments::default()
    };

    assert!(!format!("{given:?}").contains("a-sealed-input"));
}

/// A subtitle fetch names its one item by its media type and the curator's id together,
/// refusing either alone by the one it lacks and a media type that is neither `tv` nor
/// `movies`; neither asks for every item.
#[test]
fn a_subtitle_fetch_names_its_item_whole_or_not_at_all() {
    let asked = |media_type: Option<&str>, item_id: Option<i64>| {
        let given = Arguments {
            media_type: media_type.map(str::to_owned),
            item_id: item_id.map(lemonfiber_core::ports::service::CuratorId::from),
            ..Arguments::default()
        };
        super::choosing::asked_for("subtitles-fetch", &given)
    };
    let missing = |argument: &str| crate::actions::Refused::Missing {
        action: "subtitles-fetch".to_owned(),
        argument: argument.to_owned(),
    };
    let fetching = |item| Command::Subtitles(lemonfiber_core::app::SubtitlesAction::Fetch { item });

    assert_eq!(asked(None, None).ok(), Some(fetching(None)));
    assert_eq!(
        asked(Some("movies"), Some(7)).ok(),
        Some(fetching(Some(
            lemonfiber_core::ports::service::SubtitledItem {
                which: lemonfiber_core::ports::media::Kind::Movies,
                id: lemonfiber_ports::service::CuratorId::from(7),
                episode: None,
            }
        )))
    );
    assert_eq!(asked(Some("tv"), None).err(), Some(missing("item_id")));
    assert_eq!(asked(None, Some(7)).err(), Some(missing("media_type")));
    assert_eq!(
        asked(Some("music"), Some(7)).err(),
        Some(crate::actions::Refused::Unrecognised {
            argument: "media_type".to_owned(),
            offered: "try tv or movies".to_owned(),
        })
    );
}

/// A subtitle flag names the title and the language, each refused by name where it is
/// missing, and the member the operator names.
#[test]
fn a_subtitle_flag_names_its_title_and_its_language() {
    use lemonfiber_core::app::Viewing;
    let flag = |given: Arguments| super::viewing::asked_for("subtitle-flag", given);
    let missing = |argument: &str| crate::actions::Refused::Missing {
        action: "subtitle-flag".to_owned(),
        argument: argument.to_owned(),
    };
    assert_eq!(
        flag(Arguments {
            language: Some("nl".to_owned()),
            ..Arguments::default()
        })
        .err(),
        Some(missing("id"))
    );
    assert_eq!(
        flag(Arguments {
            id: Some("f1".to_owned()),
            ..Arguments::default()
        })
        .err(),
        Some(missing("language"))
    );
    assert_eq!(
        flag(Arguments {
            name: Some("ana".to_owned()),
            id: Some("f1".to_owned()),
            language: Some("nl".to_owned()),
            ..Arguments::default()
        })
        .ok(),
        Some(Command::Viewing(Viewing::FlagSubtitle {
            member: "ana".to_owned(),
            id: "f1".to_owned(),
            language: "nl".to_owned(),
        }))
    );
}

/// Letting a device in names the code it shows, refused by name where it is missing.
#[test]
fn a_device_is_let_in_by_the_code_it_shows() {
    use lemonfiber_core::app::{Shown, Viewing};
    let approve = |given: Arguments| super::viewing::asked_for("device-approve", given);
    assert_eq!(
        approve(Arguments::default()).err(),
        Some(crate::actions::Refused::Missing {
            action: "device-approve".to_owned(),
            argument: "code".to_owned(),
        })
    );
    assert_eq!(
        approve(Arguments {
            code: Some(Handed("482913".to_owned())),
            ..Arguments::default()
        })
        .ok(),
        Some(Command::Viewing(Viewing::ApproveDevice {
            member: String::new(),
            code: Shown("482913".to_owned()),
        }))
    );
}
