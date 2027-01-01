use crate::app::command::{
    Asking, Diagnosing, Keeping, Linking, MigrateAction, Queueing, Settling, Tracing, Whom, Wishing,
};
use crate::app::setup::SetupAction;
use crate::app::{Automating, Command, Surfacing, authoring, plugins};
use crate::model::kind::{self, Kind};

/// Each read of what runs beside the stack, and the kind it answers with.
fn automating() -> [(Command, Kind); 7] {
    [
        (Command::Watcher, kind::WATCHER),
        (Command::Automations(Automating::List), kind::AUTOMATIONS),
        (
            Command::Automations(Automating::CrossSeed(crate::app::CrossSeedAction::Show)),
            kind::CROSS_SEED,
        ),
        (
            Command::Automations(Automating::Announce(crate::app::AnnounceAction::Show)),
            kind::ANNOUNCE,
        ),
        (
            Command::Automations(Automating::PlaybackStats(
                crate::app::PlaybackStatsAction::Show,
            )),
            kind::PLAYBACK_STATS,
        ),
        (
            Command::Automations(Automating::Metrics(crate::app::MetricsAction::Show)),
            kind::METRICS,
        ),
        (
            Command::Automations(Automating::Metrics(crate::app::MetricsAction::Dashboard {
                name: "stack".to_owned(),
                range: None,
            })),
            kind::METRICS_DASHBOARD,
        ),
    ]
}

/// Each command that only reads, and the kind it answers with.
fn reading() -> Vec<(Command, Kind)> {
    let mut reads = vec![
        (Command::Version, kind::VERSION),
        (Command::Forms, kind::FORMS),
        (
            Command::Preview {
                forms: vec!["library".to_owned()],
            },
            kind::PREVIEW,
        ),
        (Command::Status { forms: Vec::new() }, kind::STATUS),
        (
            Command::Doctor(Diagnosing {
                narrowing: crate::doctor::Narrowing::Suite,
                disruptive: false,
                by_hand: false,
                accept: None,
            }),
            kind::DOCTOR,
        ),
        (Command::Hosting(Keeping::Read), kind::HOSTING),
        (
            Command::FrontDoor(crate::app::Doorway::default()),
            kind::FRONT_DOOR,
        ),
        (Command::Stack, kind::STACK),
        (Command::Settled, kind::SETTLED),
        (
            Command::Notify(crate::notify::configuring::Asked::List),
            kind::NOTIFY,
        ),
        (
            Command::Notify(crate::notify::configuring::Asked::Mine {
                member: "ana".to_owned(),
            }),
            kind::NOTIFY_MINE,
        ),
        (Command::News, kind::NEWS_ITEMS),
        (
            Command::Trace(Tracing {
                term: "Sintel".to_owned(),
                season: None,
                searching: false,
            }),
            kind::TRACE,
        ),
        (Command::Stuck, kind::STUCK),
        (
            Command::Subtitles(crate::app::SubtitlesAction::Languages),
            kind::SUBTITLE_LANGUAGES,
        ),
        (
            Command::ConfigGet {
                key: "DATA_ROOT".to_owned(),
            },
            kind::CONFIG,
        ),
        (Command::ConfigShow, kind::CONFIG),
        (
            Command::Explain {
                word: "seeding".to_owned(),
            },
            kind::WORD,
        ),
        (Command::Glossary, kind::GLOSSARY),
        (Command::Archives, kind::ARCHIVES),
        (Command::Outbound, kind::OUTBOUND),
        (Command::Provenance, kind::PROVENANCE),
        (Command::Catalogue, kind::CATALOGUE),
        (Command::Stored, kind::STORED),
        (Command::Clients, kind::CLIENTS),
        (Command::Credentials(Asking::Read), kind::CREDENTIALS),
        (Command::Migrate(MigrateAction::Survey), kind::MIGRATION),
        (Command::History, kind::HISTORY),
        (Command::SelfUpdate { to: None }, kind::SELF_UPDATE),
        (Command::Plugins(plugins::Asked::Installed), kind::PLUGINS),
        (Command::PluginCatalogue, kind::PLUGIN_CATALOGUE),
        (Command::Wiring(Linking::Read), kind::WIRING),
        (Command::Settings(Settling::Read), kind::SETTINGS),
        (Command::Playing { member: None }, kind::PLAYING),
        (Command::Boot, kind::BOOT),
        (Command::Copying, kind::COPYING),
        (Command::Queue(Queueing::Read), kind::QUEUE),
        (
            Command::Wish(Wishing::Find {
                member: "Ada".to_owned(),
                term: "harbour".to_owned(),
                after: None,
                unit: None,
            }),
            kind::ASKABLE,
        ),
        (
            Command::Wish(Wishing::Kinds {
                member: "Ada".to_owned(),
            }),
            kind::ASKABLE_KINDS,
        ),
    ];
    reads.extend(automating());
    reads
}

/// Each read the command line reaches the core with, and the kind it answers with.
fn dispatched() -> Vec<(Command, Kind)> {
    vec![
        (Command::Password, kind::PASSWORD),
        (Command::WalkthroughOffer, kind::WALKTHROUGH_OFFER),
        (
            Command::Logs(crate::app::ReadingLogs {
                forms: Vec::new(),
                services: Vec::new(),
                tail: 10,
                follow: false,
            }),
            kind::LOGS,
        ),
        (
            Command::InFlight {
                forms: Vec::new(),
                services: Vec::new(),
            },
            kind::IN_FLIGHT,
        ),
        (
            Command::Served(crate::companion::served::Served {
                port: 8443,
                encrypted: true,
                network: false,
            }),
            kind::SERVED,
        ),
        (Command::Serving, kind::SERVED),
        (Command::Surface(Surfacing::Standing), kind::STANDING),
        (
            Command::Surface(Surfacing::Told(crate::notify::events::Telling {
                presented: String::new(),
                event: crate::notify::events::Event {
                    event: crate::notify::events::Happened::Added,
                    reference: None,
                    name: String::new(),
                    reason: None,
                    cleared: false,
                },
                from: None,
            })),
            kind::NOTIFY_HEARD,
        ),
        (Command::Surface(Surfacing::Untune), kind::UNTUNED),
        (
            Command::Surface(Surfacing::Gather { now: false }),
            kind::DASHBOARD,
        ),
        (
            Command::Surface(Surfacing::Export(crate::app::Exporting::Shown {
                text: String::new(),
                written: 1,
            })),
            kind::LOGS_EXPORTED,
        ),
        (
            Command::Admission(crate::app::admitting::Asked::Password(
                crate::app::admitting::Offered {
                    name: None,
                    claim: None,
                    peer: None,
                },
            )),
            kind::ADMISSION,
        ),
        (
            Command::Admission(crate::app::admitting::Asked::Caller(
                crate::app::admitting::Carried {
                    offered: None,
                    arrived: None,
                    woken: false,
                },
            )),
            kind::CALLER,
        ),
        (
            Command::Admission(crate::app::admitting::Asked::Ended(None)),
            kind::SIGNED_OUT,
        ),
    ]
}

/// Each question asked of the device keys that answers with a kind of its own.
fn of_the_device_keys() -> Vec<(Command, Kind)> {
    vec![
        (
            Command::DeviceKeys(crate::device_keys::run::Asked::Challenge {
                name: "pixel".to_owned(),
                session: "a-session".to_owned(),
            }),
            kind::DEVICE_CHALLENGE,
        ),
        (
            Command::DeviceKeys(crate::device_keys::run::Asked::Registering {
                session: "a-session".to_owned(),
            }),
            kind::DEVICE_CHALLENGE,
        ),
        (
            Command::DeviceKeys(crate::device_keys::run::Asked::Import {
                metadata: "a-file".to_owned(),
                password: false,
                from: None,
            }),
            kind::DEVICE_KEY_METADATA,
        ),
    ]
}

/// A code asked for answers with the code, or with a session once it is approved.
#[test]
fn a_code_answers_with_the_code_or_the_session_it_opens() {
    let coded = Command::Admission(crate::app::admitting::Asked::Code(
        crate::app::admitting::Coded {
            session: None,
            from: None,
            waiting: None,
        },
    ));
    assert_eq!(
        coded.answered_under(),
        &[kind::SIGN_IN_CODE, kind::ADMISSION]
    );
}

/// Each question an author asks of a plugin's source, and the kind it answers with.
fn authoring() -> Vec<(Command, Kind)> {
    vec![
        (
            Command::Authoring(authoring::Asked::Claims {
                path: "subber".into(),
            }),
            kind::PLUGIN_CLAIMS,
        ),
        (
            Command::Authoring(authoring::Asked::Conform {
                path: "subber".into(),
            }),
            kind::PLUGIN_CONFORMANCE,
        ),
        (
            Command::Authoring(authoring::Asked::Provenance {
                path: "subber".into(),
                keys: Vec::new(),
            }),
            kind::PLUGIN_PROVENANCE,
        ),
        (
            Command::Authoring(authoring::Asked::Record {
                path: "subber".into(),
                taking: crate::plugin::Retaking {
                    check: true,
                    ..crate::plugin::Retaking::default()
                },
            }),
            kind::PLUGIN_RECORDING,
        ),
    ]
}

/// A command that only reads answers with the one kind its outcome is written under.
#[test]
fn each_reading_answers_with_its_own_kind() {
    let every = reading()
        .into_iter()
        .chain(dispatched())
        .chain(of_the_device_keys())
        .chain(authoring());
    for (command, expected) in every {
        assert_eq!(
            command.answered_under(),
            &[expected],
            "{} answered under the wrong kind",
            command.asked().named
        );
    }
}

/// What the routes keeping keys, device keys and push endpoints, and the one asking where
/// setup stands, answer under: the kind their outcome is written under.
#[test]
fn each_keeping_answers_with_its_own_kind() {
    use crate::keys::Minter;
    use crate::keys::run::Asked as Keyed;
    let keeping = [
        (Command::Setup(SetupAction::Where), kind::WIZARD),
        (
            Command::Keys(Keyed::List {
                by: Minter::Operator,
            }),
            kind::KEYS,
        ),
        (
            Command::Keys(Keyed::Mint {
                name: "ha".to_owned(),
                scope: "read".to_owned(),
                purpose: "other".to_owned(),
                by: Minter::Operator,
                claim: false,
                proving: None,
            }),
            kind::MINTED_KEY,
        ),
        (
            Command::Keys(Keyed::Collect {
                claim: "claim".to_owned(),
                from: None,
            }),
            kind::MINTED_KEY,
        ),
        (
            Command::DeviceKeys(crate::device_keys::run::Asked::List),
            kind::DEVICE_KEYS,
        ),
        (
            Command::DeviceKeys(crate::device_keys::run::Asked::Register {
                name: "phone".to_owned(),
                public_key: Some("key".to_owned()),
                attestation: None,
                from: None,
                session: String::new(),
                console: None,
            }),
            kind::DEVICE_KEY,
        ),
        (
            Command::PushEndpoints(crate::push::run::Asked::List { owner: None }),
            kind::PUSH_ENDPOINTS,
        ),
        (
            Command::PushEndpoints(crate::push::run::Asked::Key { owner: None }),
            kind::PUSH_KEY,
        ),
        (
            Command::PushEndpoints(crate::push::run::Asked::Said {
                id: "wake".to_owned(),
                owner: None,
            }),
            kind::WAKE,
        ),
    ];
    for (command, expected) in keeping {
        assert_eq!(
            command.answered_under(),
            &[expected],
            "{} answered under the wrong kind",
            command.asked().named
        );
    }
}

/// A command that reports a rehearsal answers under the kinds the rehearsal table names,
/// rather than under a second list written beside it.
#[test]
fn a_command_that_reports_answers_as_the_rehearsal_table_says() {
    let household = Command::Household {
        member: Some(Whom::Defaults),
    };
    assert_eq!(household.answered_under(), household.asked().answers);
    assert_eq!(household.answered_under(), &[kind::HOUSEHOLD]);
}

/// A command neither table reaches is said to answer with nothing, never with a guess.
#[test]
fn a_command_neither_table_reaches_answers_with_nothing() {
    let walking = Command::Walkthrough { item: None };
    assert!(walking.answered_under().is_empty());
}

/// A polled read answers with what the route asking the same read answers with.
#[test]
fn a_polled_read_answers_as_its_route_does() {
    for polled in crate::app::command::polling::tests::every_polled() {
        let route = polled.clone().twin();
        assert_eq!(super::polls(&polled), route.answered_under(), "{polled:?}");
        assert_eq!(
            Command::Surface(Surfacing::Polled(polled.clone())).answered_under(),
            route.answered_under(),
            "{polled:?}"
        );
    }
}

#[test]
fn bytes_handed_over_answer_under_no_published_kind() {
    let fetched = Command::Surface(Surfacing::Fetch(crate::app::Fetching::Bundle {
        name: "lemonfiber-support-1.tar.gz".to_owned(),
    }));
    assert!(fetched.answered_under().is_empty());
}
