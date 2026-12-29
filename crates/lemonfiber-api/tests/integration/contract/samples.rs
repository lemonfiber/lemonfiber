//! One sample of every outcome, so each kind's description can be held against the
//! document that kind actually writes.

mod authoring;
mod built;
mod configured;
mod dispatched;
mod healing;
mod installed;
mod keys;
mod notifying;
mod offered;
mod watched;
mod watching;

use lemonfiber_core::app::Outcome;
use lemonfiber_core::model::{
    AdoptReport, AlertReport, BesideReport, CatalogueReport, CataloguedService, DoctorReport,
    FormsReport, HistoryReport, HostingReport, HouseholdReport, ImportReport, LifecycleReport,
    MigrationReport, MusicReport, ProvenanceReport, QualityReport, RemovedService, ReplaceReport,
    ResetReport, RunHealth, RunReport, ScheduledService, ServiceProvenance, StatusReport,
    StuckReport, SupervisionReport, TraceReport, UpgradeReport, VersionReport,
};
use lemonfiber_core::scheduled::kept::ScheduledRun;
use lemonfiber_words::glossary::Vocabulary;

use built::{
    a_credential_inventory, a_front_door, a_reckoning, a_removal, a_repair, a_run_going,
    a_settings_report, a_setup_part_way, a_shared_line, a_stack, a_substitution, a_walk, a_word,
    an_update, manifest, plan, what_is_wired, what_leaves, where_this_copy_stands,
};
use configured::the_configuration;
use installed::what_is_installed;
use keys::{
    a_device_key, a_key_claim, a_minted_key, every_device_key, every_key, metadata_imported,
};
use watched::{a_subtitle_finder, a_watcher};
use watching::{a_play, a_tune, the_channels, the_guide};

/// One sample of every outcome, so each kind's description can be held against
/// the document that kind actually writes.
///
/// Gathered from the lists of each part of what the product does.
pub(crate) fn samples() -> Vec<Outcome> {
    let mut every = running();
    every.extend(diagnosing());
    every.extend(serving());
    every.extend(watched::automating());
    every.extend(viewing());
    every.extend(keeping());
    every.extend(notifying::samples());
    every.extend(authoring::samples());
    every.extend(dispatched::samples());
    every
}

/// A stack at rest, one service of it on a schedule and one not open to the household yet.
fn a_stack_standing() -> StatusReport {
    StatusReport {
        forms: Vec::new(),
        active_forms: Vec::new(),
        filtered: Vec::new(),
        condition: lemonfiber_core::docker::Condition::Inactive,
        undeclared: Vec::new(),
        services: Vec::new(),
        disturbs: lemonfiber_core::model::Disturbances::all(lemonfiber_core::app::PATIENCE),
        unowned: vec![lemonfiber_core::model::Unowned::of(
            "seerr",
            "Seerr",
            lemonfiber_core::model::Ownerless::Closed,
        )],
        waiting: Vec::new(),
        marked: Vec::new(),
        scheduled: vec![a_scheduled_service()],
    }
}

/// What running the stack answers with.
fn running() -> Vec<Outcome> {
    vec![
        Outcome::Version(VersionReport {
            binary: "0.1.0".to_owned(),
            supported_schema: vec![1],
            stack: "0.1.0".to_owned(),
            compose: None,
            attestation_status: Some(lemonfiber_core::instant::Instant::from_seconds(
                1_760_316_344,
            )),
            changelog: lemonfiber_core::changelog::Notes::unread(),
        }),
        Outcome::Forms(FormsReport { forms: Vec::new() }),
        Outcome::Preview(lemonfiber_core::stack::closure::Plan {
            running: lemonfiber_core::stack::closure::Running::Read(vec!["sonarr".to_owned()]),
            ..plan()
        }),
        Outcome::from(LifecycleReport {
            action: "up".to_owned(),
            plan: plan(),
            command: vec!["docker".to_owned()],
            rehearsed: false,
            status: Some(0),
            compose_said: None,
            services: Vec::new(),
            condition: Some(lemonfiber_core::docker::Condition::Active),
            stack_edits: Vec::new(),
            port_conflicts: vec![lemonfiber_core::model::ConflictReport {
                port: 8989,
                wanted_by: "sonarr".to_owned(),
                held_by: "somebody-elses/sonarr".to_owned(),
            }],
            forwarding: None,
            secured: None,
            watched: None,
            switched: None,
            held: None,
            offer: None,
            unvetted: None,
            moves: Vec::new(),
            installing: Vec::new(),
            restarts: Vec::new(),
            swept: Vec::new(),
            networks_created: Vec::new(),
            networks_recreated: Vec::new(),
            passing: None,
            unwatched: None,
            left_over: Vec::new(),
            still_going: vec![a_run_going()],
            fencing: None,
            unfenced: Vec::new(),
            outside_fence: Vec::new(),
            unegressed: Vec::new(),
            waiting: Vec::new(),
            rendering: None,
            unrendered: Vec::new(),
            guards: Vec::new(),
            unsettled: built::what_did_not_follow(),
            forwarded: None,
            first: lemonfiber_core::model::FirstStart::default(),
        }),
        Outcome::Config(the_configuration()),
        Outcome::Status(a_stack_standing()),
        Outcome::Ran(RunReport {
            service: "configarr".to_owned(),
            rehearsed: false,
            due: true,
            ran: Some(a_failed_run()),
            skipped: 1,
            held: Some("a run of it is still going".to_owned()),
        }),
        Outcome::Wizard(a_setup_part_way()),
        Outcome::Watch(SupervisionReport {
            rehearsed: false,
            forms: vec!["media".to_owned()],
            reason: "the data location went away".to_owned(),
            stopped: true,
            would: None,
        }),
        Outcome::Upkeep(lemonfiber_core::app::upkeep::UpkeepReport {
            line: Some(a_shared_line()),
            unread: Some("the download client would not answer".to_owned()),
            update: where_this_copy_stands(),
            rehearsed: true,
        }),
        Outcome::Walkthrough(a_walk()),
        // Every optional half filled, so the shape is compared whole: a version to
        // move to, one asked for, a command, a probe that answered, and the
        // sentence a downgrade is owed.
        Outcome::from(an_update()),
        Outcome::SelfUpdate(where_this_copy_stands()),
        Outcome::Uninstall(a_removal()),
    ]
}

/// What diagnosing and wiring the stack answers with.
fn diagnosing() -> Vec<Outcome> {
    vec![
        Outcome::Doctor(DoctorReport {
            rehearsed: false,
            overall: lemonfiber_core::doctor::Overall::Healthy,
            findings: Vec::new(),
        }),
        Outcome::Repair(lemonfiber_core::repair::run::Report {
            rehearsed: false,
            offered: vec![a_repair()],
            agreement: lemonfiber_core::repair::agreement(&[a_repair()]),
            mended: vec![lemonfiber_core::repair::run::Mended {
                repair: a_repair(),
                outcome: lemonfiber_core::repair::Outcome::Fixed,
            }],
            beyond: vec![lemonfiber_core::repair::run::Beyond {
                check: "vpn.killswitch".to_owned(),
                remedy: lemonfiber_error::Remedy::new("ask for help"),
            }],
            acted: true,
        }),
        Outcome::Undo(lemonfiber_core::repair::run::Reversal {
            reversed: vec![lemonfiber_core::journal::Undo {
                target: "qbittorrent".to_owned(),
                action: lemonfiber_core::journal::Action::Restore {
                    key: "QBITTORRENT_PORT".to_owned(),
                    value: Some("8080".to_owned()),
                    wrote: "6881".to_owned(),
                },
            }],
            left: Vec::new(),
            noted: Vec::new(),
            rehearsed: false,
            ended: Vec::new(),
            given: Vec::new(),
        }),
        Outcome::Seed(lemonfiber_core::seed::Report::default()),
        Outcome::Reset(ResetReport::default()),
        Outcome::Wiring(what_is_wired()),
        Outcome::Substitution(a_substitution()),
        Outcome::Settings(a_settings_report()),
        Outcome::Catalogue(CatalogueReport {
            services: vec![CataloguedService {
                id: "bazarr".to_owned(),
                name: "Bazarr".to_owned(),
                describes: "Finds and downloads subtitles".to_owned(),
                without_it: "No automatic subtitles".to_owned(),
                criticality: lemonfiber_core::docker::Criticality::Enhancing,
            }],
            removed: vec![RemovedService {
                id: "readarr".to_owned(),
                removed_in: "0.1.0".to_owned(),
                reason: "Discontinued upstream in 2025".to_owned(),
                replaced_by: Some("bindery".to_owned()),
            }],
        }),
        // One of each kind, with every optional field filled, which is all the shape
        // comparison reads.
        Outcome::News(lemonfiber_core::news::News {
            updates: vec![lemonfiber_core::news::NewsUpdate {
                version: "0.17.1".to_owned(),
                delivers: Some("Fixes".to_owned()),
            }],
            requests: vec![lemonfiber_core::news::NewsRequest {
                request: "books-12".to_owned(),
                asked: Some(lemonfiber_core::instant::Instant::from_seconds(
                    1_762_603_200,
                )),
                title: Some("Dune".to_owned()),
                kind: Some(lemonfiber_core::model::TitleKind::Books),
                unit: Some(lemonfiber_core::model::TitleUnit::Series),
                by: "Anna".to_owned(),
            }],
            problems: vec![lemonfiber_core::news::NewsProblem {
                check: "service.sonarr".to_owned(),
                onset: lemonfiber_core::instant::Instant::from_seconds(1_759_400_000),
                summary: "Sonarr is stopped".to_owned(),
            }],
            unread: vec![lemonfiber_core::news::NewsKind::Requests],
        }),
        Outcome::Provenance(ProvenanceReport {
            services: vec![ServiceProvenance {
                id: "sonarr".to_owned(),
                name: "Sonarr".to_owned(),
                license: "GPL-3.0-only".to_owned(),
                upstream: "https://github.com/Sonarr/Sonarr".to_owned(),
                image: "lscr.io/linuxserver/sonarr".to_owned(),
                pinned: "4.0.15".to_owned(),
                digest: None,
            }],
        }),
        // One service and one removal rather than a whole stack: every field of
        // both entries is on it, which is all the shape comparison reads, and a
        // listing of nineteen would be nineteen copies of the same schema.
        Outcome::Plugins(what_is_installed()),
        Outcome::PluginCatalogue(offered::listed()),
        Outcome::PluginCatalogue(offered::off()),
        Outcome::PluginCatalogue(offered::failed()),
        // One service rather than a whole stack: every field of the entry is on
        // it, which is all the shape comparison reads, and a listing of nineteen
        // would be nineteen copies of the same schema.
    ]
}

/// What the household and the words answer with.
fn serving() -> Vec<Outcome> {
    vec![
        Outcome::Quality(QualityReport::default()),
        Outcome::Music(MusicReport::default()),
        Outcome::Upgrade(UpgradeReport::default()),
        Outcome::Trace(TraceReport::default()),
        Outcome::Hosting(HostingReport::default()),
        Outcome::Household(HouseholdReport::default()),
        Outcome::Held(lemonfiber_core::model::HeldReport::default()),
        Outcome::Playing(lemonfiber_core::model::PlayingReport::default()),
        Outcome::Askable(a_search()),
        Outcome::AskableKinds(the_kinds()),
        Outcome::Asked(an_ask()),
        Outcome::Stuck(StuckReport::default()),
        Outcome::Boot(a_boot()),
        Outcome::Watcher(a_watcher()),
        Outcome::Copying(a_copy()),
        Outcome::Queue(healing::a_queue()),
        Outcome::Invitation(an_invitation()),
        Outcome::Handoff(lemonfiber_core::model::Handoff {
            name: "ana".to_owned(),
            state: lemonfiber_core::model::HandoffState::Connected,
            reason: None,
            remedy: None,
            address: Some("http://a-machine.local:8096".to_owned()),
            caution: None,
            issued: Some(lemonfiber_core::instant::Instant::from_seconds(
                1_759_140_000,
            )),
            quick_connect: true,
            steps: vec!["Open the app on their device.".to_owned()],
            clients: vec![lemonfiber_core::model::HandedClient {
                device: "Android phone or tablet".to_owned(),
                client: "the official Jellyfin app".to_owned(),
                open_source: true,
                code: "http://a-machine.local:8096".to_owned(),
                deep_link: false,
            }],
            sessions: vec![lemonfiber_core::model::HandedSession {
                device: "Pixel 8".to_owned(),
                client: "Jellyfin Android".to_owned(),
                last_seen: Some(lemonfiber_core::instant::Instant::from_seconds(
                    1_759_140_300,
                )),
            }],
            rehearsed: false,
        }),
        Outcome::Removal(lemonfiber_core::model::HouseholdRemoval {
            rehearsed: false,
            name: "ana".to_owned(),
            confirmed: false,
            offer: "00000000-00000000-00000000".to_owned(),
            requests: 1,
            asks_through_the_request_service: true,
            revoked: lemonfiber_core::model::Revoked::Nothing,
            watch_history: "Their watch history goes with the account, and cannot be got back."
                .to_owned(),
            findings: Vec::new(),
        }),
        Outcome::FrontDoor(a_front_door()),
        Outcome::Stack(a_stack()),
        Outcome::Settled(lemonfiber_core::model::SettledReport {
            setup: lemonfiber_core::model::SetUp::Done,
            data_root: Some("/srv/media".to_owned()),
            protocols: lemonfiber_core::config::Protocols {
                usenet: true,
                torrent: false,
            },
            service_user: lemonfiber_core::model::ServiceUser {
                uid: 1000,
                gid: 1000,
                from: lemonfiber_core::model::UserFrom::StackOwner,
            },
        }),
        Outcome::Pairing(a_pairing()),
        Outcome::Certificate(lemonfiber_core::companion::Replacement {
            rehearsed: false,
            replaced: true,
            fingerprint: Some("ab".repeat(32)),
            compare: Some(lemonfiber_core::companion::comparable(&"ab".repeat(32))),
            consequence: "Every paired phone refuses this machine until paired again.".to_owned(),
            browsers: "A browser reaching this machine meets a new certificate.".to_owned(),
            device_keys: Some(vec!["pixel".to_owned()]),
            push_endpoints: Some(vec!["phone".to_owned()]),
            offer: Some("1a2b3c4d".to_owned()),
            pairing: Some(a_pairing()),
            unpaired: Some("nothing reaches it".to_owned()),
        }),
        // Carrying its caution rather than leaving it out, so the optional half
        // of the shape is compared too.
        Outcome::Clients(lemonfiber_core::clients::guidance(Some(
            lemonfiber_core::transcoding::Warning {
                preset: lemonfiber_core::quality::Preset::Maximum,
            },
        ))),
        Outcome::Alerts(AlertReport::default()),
        Outcome::Word(a_word()),
        Outcome::Glossary(Vocabulary {
            words: vec![a_word()],
        }),
    ]
}

/// What a member's own client is answered with when they sit down to watch.
fn viewing() -> Vec<Outcome> {
    vec![
        Outcome::Title(a_title()),
        Outcome::PartWay(lemonfiber_core::model::PartWayReport::default()),
        Outcome::Granted(lemonfiber_core::model::GrantReport::default()),
        Outcome::Watched(lemonfiber_core::model::WatchedReport::default()),
        Outcome::Channels(the_channels()),
        Outcome::Guide(the_guide()),
        Outcome::Tuned(a_tune()),
        Outcome::Play(a_play()),
        Outcome::SubtitleFlagged(a_flag()),
        Outcome::Approved(lemonfiber_core::model::ApprovalReport {
            approved: true,
            rehearsed: false,
        }),
        Outcome::SubtitleLanguages(lemonfiber_core::model::SubtitleLanguagesReport {
            languages: vec!["Dutch".to_owned(), "English".to_owned()],
        }),
    ]
}

/// A backup read before it is restored, onto a machine without its data location.
fn a_restoration() -> lemonfiber_core::app::restore::Restoration {
    lemonfiber_core::app::restore::Restoration {
        rehearsed: false,
        would: lemonfiber_core::app::restore::Preview {
            manifest: manifest(),
            downgrade: false,
            relocation: None,
            agreement: "5c3a1d20".to_owned(),
        },
        data_location: Some(lemonfiber_core::app::restore::DataLocation {
            path: "/srv/media".to_owned(),
            there: false,
        }),
        done: None,
    }
}

/// What keeping, moving and accounting for things answers with.
fn keeping() -> Vec<Outcome> {
    vec![
        Outcome::Subtitles(a_subtitle_finder()),
        Outcome::Adoption(AdoptReport::default()),
        Outcome::Beside(BesideReport::default()),
        Outcome::Replacement(ReplaceReport::default()),
        Outcome::Import(ImportReport::default()),
        Outcome::History(HistoryReport::default()),
        Outcome::Migration(MigrationReport::default()),
        Outcome::Backup(lemonfiber_core::backup::run::Report {
            path: std::path::PathBuf::new(),
            scope: lemonfiber_core::backup::Scope::WholeStack,
            sensitive: true,
            missing: Vec::new(),
            pruned: Vec::new(),
            pace: lemonfiber_core::backup::Pace::of(0),
            rehearsed: false,
        }),
        Outcome::Bundle(lemonfiber_core::app::support::Bundle {
            rehearsed: false,
            contents: lemonfiber_core::bundle::Contents::default(),
            bytes: 0,
            path: None,
            would_go: None,
        }),
        Outcome::Restore(a_restoration()),
        Outcome::Archives(lemonfiber_core::app::archives::Listing {
            archives: vec!["lemonfiber-full-1.tar.gz".to_owned()],
        }),
        Outcome::Stored(lemonfiber_core::stored::stored(
            &lemonfiber_core::config::paths::Paths::rooted(
                std::path::Path::new("/home/op/.config"),
                std::path::Path::new("/home/op/.local/share"),
            ),
            lemonfiber_core::stored::Removal::Done {
                gone: vec!["/home/op/.config/lemonfiber".to_owned()],
                left: vec![lemonfiber_core::stored::Left {
                    at: "/home/op/.local/share/lemonfiber".to_owned(),
                    why: "permission denied".to_owned(),
                }],
            },
        )),
        // Carrying a rotation and a reveal as well as the inventory, so every
        // optional half of the shape is compared rather than only the reading.
        Outcome::Credentials(a_credential_inventory()),
        Outcome::Space(a_reckoning()),
        Outcome::StopSeeding(lemonfiber_core::space::letting::offering(
            lemonfiber_core::space::Candidate {
                name: "A.Release".to_owned(),
                bytes: 90_000_000_000,
                standing: lemonfiber_core::space::Standing::Seeding { ratio: 175 },
                consequence: Some(lemonfiber_core::space::RATIO_CONSEQUENCE.to_owned()),
            },
        )),
        Outcome::Bandwidth(a_shared_line()),
        Outcome::Pausing(every_client_paused()),
        Outcome::Outbound(what_leaves()),
        Outcome::Minted(a_minted_key()),
        Outcome::KeyClaim(a_key_claim()),
        Outcome::Keys(every_key()),
        Outcome::DeviceKey(a_device_key()),
        Outcome::DeviceKeys(every_device_key()),
        Outcome::DeviceKeyMetadata(metadata_imported()),
        Outcome::PushEndpoint(lemonfiber_core::push::Registered {
            name: "pixel".to_owned(),
            host: "push.example".to_owned(),
            fingerprint: "f7a263f8786e9f95".to_owned(),
            registered: lemonfiber_core::instant::Instant::from_seconds(1_762_473_600),
            note: Some("A wake sent to a browser leaves the self-hosted posture.".to_owned()),
            rehearsed: false,
        }),
        Outcome::PushKey(lemonfiber_core::push::PushKey {
            public_key: "BEl62iUYgUivxIkv69yViEuiBIa-Ib9-SkvMeAtA3LFgDzkrxZJjSgSnfckjBJuBkr3qBUYIHBQFLXYp5Nksh8U".to_owned(),
        }),
        Outcome::Wake(lemonfiber_core::push::Wake {
            id: "c2VudC10by1hLXBob25l".to_owned(),
            title: "lemonfiber".to_owned(),
            says: "Sonarr stopped answering".to_owned(),
            sent: lemonfiber_core::instant::Instant::from_seconds(1_762_473_600),
        }),
        Outcome::PushEndpoints(lemonfiber_core::push::Listing {
            endpoints: vec![lemonfiber_core::push::Listed {
                name: "pixel".to_owned(),
                host: "push.example".to_owned(),
                fingerprint: "f7a263f8786e9f95".to_owned(),
                registered: lemonfiber_core::instant::Instant::from_seconds(1_762_473_600),
            }],
            removed: Some("tablet".to_owned()),
            rehearsed: false,
        }),
    ]
}

/// A pause one client took and one nothing reached, with the caution a spent cap
/// carries, so every optional half of the shape is compared.
/// A run that exited non-zero, with the lines it wrote last.
fn a_failed_run() -> ScheduledRun {
    ScheduledRun {
        started: lemonfiber_core::instant::Instant::from_seconds(1_759_400_000),
        ended: lemonfiber_core::instant::Instant::from_seconds(1_759_400_042),
        exit: Some(1),
        log: vec!["sync failed: the quality guide could not be reached".to_owned()],
    }
}

/// A run-and-exit service whose last run failed, every optional half filled.
fn a_scheduled_service() -> ScheduledService {
    let last = a_failed_run();
    ScheduledService {
        id: "configarr".to_owned(),
        name: "Configarr".to_owned(),
        running: false,
        fired: true,
        health: RunHealth::of(Some(&last)),
        last: Some(last),
        skipped: 2,
    }
}

fn every_client_paused() -> lemonfiber_core::bandwidth::Pauses {
    use lemonfiber_core::bandwidth::{Paused, Pauses, Pausing, Pulling};
    Pauses {
        asked: Pausing::Resume,
        clients: vec![
            Paused {
                client: "qbittorrent".to_owned(),
                was: Some(Pulling::Stopped),
                now: Some(Pulling::Fetching),
                unreached: None,
            },
            Paused {
                client: "sabnzbd".to_owned(),
                was: None,
                now: None,
                unreached: Some("it would not answer".to_owned()),
            },
        ],
        caution: Some("This month's cap is spent.".to_owned()),
        rehearsed: false,
        offer: String::new(),
    }
}

/// Pairing material, with the caution an address that is a number carries, so the
/// optional half of the shape is compared too.
fn a_pairing() -> lemonfiber_core::companion::Pairing {
    let material = lemonfiber_core::companion::Material {
        address: "https://192.168.1.9:8443".to_owned(),
        fingerprint: "ab".repeat(32),
        expires: lemonfiber_core::instant::Instant::from_seconds(1_790_813_400),
        stack: "000102030405060708090a0b0c0d0e0f".to_owned(),
    };
    lemonfiber_core::companion::Pairing {
        written: serde_json::to_string(&material).unwrap_or_default(),
        compare: lemonfiber_core::companion::comparable(&material.fingerprint),
        material,
        until: lemonfiber_core::instant::Instant::from_seconds(1_790_813_400),
        replacing: "It changes only when somebody replaces it.".to_owned(),
        caution: Some("That address is a number.".to_owned()),
    }
}

/// A series as a member sees it, located at the door, with one episode in one season:
/// every field a title, a season and an episode carry.
fn a_title() -> lemonfiber_core::model::TitleReport {
    use lemonfiber_core::model::{Episode, Held, Medium, Season, Title, TitleReport};
    use lemonfiber_core::model::{Located, Pinned};
    let located = |id: &str, medium: Medium| Held {
        id: id.to_owned(),
        title: "The Wire".to_owned(),
        year: Some(2002),
        medium,
        at: Located {
            poster: Some(format!(
                "https://house.local:8920/Items/{id}/Images/Primary"
            )),
            backdrop: Some(format!(
                "https://house.local:8920/Items/{id}/Images/Backdrop"
            )),
            stream_from: Some(format!("https://house.local:8920/Videos/{id}/master.m3u8")),
            door: Some(Pinned {
                fingerprint: "ab".repeat(32),
            }),
            unlocated: None,
        },
    };
    TitleReport {
        member: "ana".to_owned(),
        id: "a7f3".to_owned(),
        title: Some(Title {
            held: located("s1", Medium::Series),
            overview: Some("Baltimore.".to_owned()),
            minutes: Some(60),
            genres: vec!["Crime".to_owned()],
            certificate: Some("16".to_owned()),
            released: Some("2002-06-02".to_owned()),
            seasons: vec![Season {
                id: "x1".to_owned(),
                name: "Season 1".to_owned(),
                number: Some(1),
                episodes: vec![Episode {
                    held: located("e1", Medium::Episode),
                    number: Some(1),
                    overview: Some("The Target.".to_owned()),
                    minutes: Some(62),
                }],
            }],
        }),
        rehearsed: false,
    }
}

/// A member's flag of a subtitle, another being looked for.
fn a_flag() -> lemonfiber_core::model::SubtitleFlagReport {
    lemonfiber_core::model::SubtitleFlagReport {
        id: "0123456789abcdef0123456789abcdef".to_owned(),
        language: "nl".to_owned(),
        flagged: lemonfiber_core::model::SubtitleFlagging::Looking,
        rehearsed: false,
    }
}

/// The kinds a member may ask for, one with units and one without.
fn the_kinds() -> lemonfiber_core::model::AskableKindsReport {
    use lemonfiber_core::model::{AskableKind, AskableKindsReport, TitleKind, TitleUnit};
    AskableKindsReport {
        member: "Ada".to_owned(),
        kinds: vec![
            AskableKind {
                kind: TitleKind::Movies,
                units: Vec::new(),
            },
            AskableKind {
                kind: TitleKind::Music,
                units: vec![TitleUnit::Album, TitleUnit::Artist],
            },
        ],
    }
}

/// One page of a member's search, with every field a page can carry.
fn a_search() -> lemonfiber_core::model::AskableReport {
    use lemonfiber_core::asking::{Policy, Standing};
    use lemonfiber_core::model::{
        Askable, AskableReport, Counted, MemberAsking, Stands, TitleKind,
    };
    let counted = |limit, used| Counted {
        limit: Some(limit),
        used,
        remaining: Some(limit - used),
        period: Some("a month".to_owned()),
    };
    AskableReport {
        member: "ana".to_owned(),
        term: "harbour".to_owned(),
        kinds: vec![TitleKind::Tv, TitleKind::Movies],
        titles: vec![Askable {
            id: "1399".to_owned(),
            kind: TitleKind::Tv,
            unit: None,
            title: "Harbour Lights".to_owned(),
            by: None,
            year: Some(2011),
            cover: None,
            stands: Stands::Askable,
            approximate: false,
            found: Some("1794186000.6f1d0c2a9b8e7d6c5b4a39281706f5e4".to_owned()),
        }],
        next: Some("eyJwYWdlIjoyLCJzaG93biI6WyIxMzk5Il19".to_owned()),
        asking: MemberAsking {
            policy: Policy::EverythingWaits,
            standing: Standing::WithinQuota,
            films: counted(2, 1),
            television: counted(5, 0),
            frees_up: Some(lemonfiber_core::instant::Instant::from_seconds(
                1_762_250_400,
            )),
        },
        approval: "Nothing arrives until whoever runs the house has said yes to it.".to_owned(),
    }
}

/// What asking for an album came to, with every field an answer can carry.
fn an_ask() -> lemonfiber_core::model::AskedReport {
    use lemonfiber_core::model::{AskedReport, Became, LeftAfter, TitleKind, TitleUnit};
    AskedReport {
        member: "ana".to_owned(),
        title: "f5093c06-23e3-404f-aeaa-40f72885ee3a".to_owned(),
        kind: TitleKind::Music,
        unit: Some(TitleUnit::Album),
        seasons: Vec::new(),
        request: Some("music-3".to_owned()),
        outcome: Became::Waiting,
        leaves: LeftAfter {
            music: Some(2),
            ..LeftAfter::default()
        },
        released: true,
        said: "Asked. Whoever runs the house will say yes or no.".to_owned(),
        rehearsed: false,
    }
}

/// A restart whose check found the tunnel down, beside the newest check that passed.
fn a_boot() -> lemonfiber_core::model::BootReport {
    use lemonfiber_core::model::{
        BootOutcome, BootReport, BootTunnel, BootVerification, Forwarded,
    };
    let failed = BootVerification {
        against: Some(1_762_500_000),
        at: 1_762_500_300,
        outcome: BootOutcome::Failed,
        not_back: vec!["qbittorrent".to_owned()],
        tunnel: BootTunnel::NotEstablished {
            said: "the stack came back and its tunnel did not: vpn.tunnel".to_owned(),
        },
        port: Some(Forwarded {
            was: Some(51_413),
            now: Some(51_999),
            pushed: false,
        }),
        unsettled: built::what_did_not_follow(),
        said: Some("the stack came back and its tunnel did not: vpn.tunnel".to_owned()),
    };
    BootReport {
        booted_at: Some(1_762_500_000),
        verified: Some(failed.clone()),
        last_verified: Some(failed),
        declined: None,
        failing_since: Some(1_762_500_300),
        failed_boots: Some(1),
    }
}

/// An invitation with every way in it carries.
fn an_invitation() -> lemonfiber_core::model::Invitation {
    lemonfiber_core::model::Invitation {
        name: "ana".to_owned(),
        address: "http://a-machine.local:8096".to_owned(),
        decline: Some(
            "http://a-machine.local:5056/decline/9f2c4e8a1b7d3f60a5e2c9b4d7f1a3e8".to_owned(),
        ),
        join: Some(
            "lemonfiber://join?address=https%3A%2F%2Fa-machine.local%3A8443&fingerprint=\
                     3b7c0e1d9a4f2b6c8e5d1a7f3c9b2e4d6a8f0c1e3b5d7f9a2c4e6b8d0f1a3c5e&stack=\
                     000102030405060708090a0b0c0d0e0f&expires=1791417600&name=ana&claim=\
                     4c8e2a6f1b9d3e7a5c0f8b2d6e4a1c9f"
                .to_owned(),
        ),
        unjoinable: None,
        caution: None,
        hours: 48,
        withdrawn: Vec::new(),
        suspended: Vec::new(),
        rehearsed: false,
        standing: lemonfiber_core::model::InvitationStanding::Made,
        linked: lemonfiber_core::model::Linked::Made,
        entry: lemonfiber_core::model::InvitationEntry {
            link: Some(
                "http://a-machine.local:5056/invitation/4c8e2a6f1b9d3e7a5c0f8b2d6e4a1c9f"
                    .to_owned(),
            ),
            link_until: Some(lemonfiber_core::ports::Instant::from_seconds(1_791_417_600)),
            with_code: true,
            code: Some("bcdfghjkmn".to_owned()),
            encrypted: Some(false),
            signed_out: vec![lemonfiber_core::model::ResetSignedOut {
                place: lemonfiber_core::model::SignedOutOf::RequestService,
                how: lemonfiber_core::model::SignedOutHow::StillSignedIn,
                said: "A device that was signed in at the request service stays signed in there"
                    .to_owned(),
            }],
        },
        applied: Some(lemonfiber_core::model::Applied {
            limit: Some("nothing above about 12".to_owned()),
            libraries: vec!["Films".to_owned()],
            unrated: lemonfiber_core::ports::service::Unrated::HeldBack,
            requesting: lemonfiber_core::model::Linked::Made,
            asking: Some(lemonfiber_core::asking::Policy::EverythingWaits),
            filtering: "These limits are a content filter, not a lock".to_owned(),
        }),
    }
}

/// A restore of one service, stalled part-way.
fn a_copy() -> lemonfiber_core::copying::Copying {
    lemonfiber_core::copying::Copying {
        running: Some(lemonfiber_core::copying::Running {
            what: lemonfiber_core::copying::What::Restore,
            scope: lemonfiber_core::copying::Copied::Service {
                name: "sonarr".to_owned(),
            },
            job: Some("9f2c1a7e04b3d815".to_owned()),
            started: lemonfiber_core::instant::Instant::from_seconds(1_795_563_600),
            written: 1 << 20,
            whole: 2 << 20,
            part: "sonarr configuration".to_owned(),
            state: lemonfiber_core::copying::State::Stalled {
                wrote: lemonfiber_core::instant::Instant::from_seconds(1_795_563_660),
            },
        }),
    }
}
