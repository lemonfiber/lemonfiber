use super::config::settings;
use super::fixtures::{
    a_lifecycle, a_plan, a_term, a_trace, a_version, a_watch, music_pick, preset, seed_report,
    some_forms,
};
use super::{answer, forms, logged, machine_readable, render, standing, versions, Lines};
use lemonfiber_core::app::archives::Listing;
use lemonfiber_core::app::restore::{Preview, Restoration};
use lemonfiber_core::app::support::Bundle;
use lemonfiber_core::app::Outcome;
use lemonfiber_core::backup::run::Report as Capture;
use lemonfiber_core::backup::{Manifest, Scope, SCHEMA};
use lemonfiber_core::bundle::Contents;
use lemonfiber_core::docker::Condition;
use lemonfiber_core::doctor::Overall;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::migration::carrying::not_carried;
use lemonfiber_core::migration::mode::offered;
use lemonfiber_core::model::{
    AdoptReport, AlertReport, BesideReport, CarryingReport, ConfigReport, ConflictReport,
    Disposition, DoctorReport, ExceptionReport, FormsReport, FrontDoorReport, HeldReport,
    HouseholdReport, MigrationReport, MovedReport, MusicReport, OccupantReport, PlayingReport,
    QualityReport, ResetReport, SettingReport, Standing, StandingReport, StatusReport, StuckReport,
    UnsupportedReport, UpgradeReport, VersionReport, WizardReport,
};
use lemonfiber_core::origin::Origin;
use lemonfiber_core::reconfigure::{Change, Cost, Findings, Review, Stance};
use lemonfiber_core::repair::run::{Report as Mending, Reversal};
use lemonfiber_core::wizard::{Phase, Step};
use lemonfiber_words::glossary::Vocabulary;

/// An archive's own account of itself, holding nothing.
fn an_archive() -> Manifest {
    Manifest {
        releases: Vec::new(),
        schema: SCHEMA,
        product_version: "0.8.0".to_owned(),
        created_at: Instant::from_seconds(1_785_369_600),
        data_root: "/srv/media".to_owned(),
        scope: Scope::WholeStack,
        sensitive: true,
        members: Vec::new(),
    }
}

/// A listing of settings, each carrying the origin given for it.
fn listing(settings: Vec<(&str, Origin)>) -> ConfigReport {
    ConfigReport {
        decisions: Vec::new(),
        unmanaged: Vec::new(),
        unmanaged_more: 0,
        settings: settings
            .into_iter()
            .map(|(key, origin)| SettingReport {
                key: key.to_owned(),
                value: "/data".to_owned(),
                secret: false,
                origin,
            })
            .collect(),
        changed: false,
        consequence: None,
        rehearsed: false,
        review: None,
        consumers: Vec::new(),
    }
}

/// One of every outcome the dispatch can answer with.
///
/// A list rather than a derivation, so it has to be edited when a variant is added
/// — and the test below is what makes forgetting expensive: an outcome missing here
/// is one whose prose and whose envelope are both proved by nothing.
///
/// In two halves only because one list of them outgrew what a function may hold.
fn every_outcome() -> Vec<Outcome> {
    let mut every = the_first_of_them();
    every.extend(the_migrations());
    every.extend(the_rest_of_them());
    every.extend(the_keys());
    every.push(Outcome::PushEndpoint(lemonfiber_core::push::Registered {
        name: "pixel".to_owned(),
        host: "push.example".to_owned(),
        fingerprint: "f7a263f8786e9f95".to_owned(),
        registered: Instant::from_seconds(1_794_009_600),
        note: None,
        rehearsed: false,
    }));
    every.push(Outcome::Renewed(lemonfiber_core::screening::Renewed {
        member: "ada".to_owned(),
        lasts_until: "2026-12-25".to_owned(),
        rehearsed: false,
    }));
    every.push(Outcome::Upkeep(
        lemonfiber_core::app::upkeep::UpkeepReport {
            line: None,
            unread: Some("no stack is set up here".to_owned()),
            update: lemonfiber_core::model::UpdateReport::default(),
            rehearsed: false,
        },
    ));
    every.push(Outcome::PushKey(lemonfiber_core::push::PushKey {
        public_key: "BEl62iUY".to_owned(),
    }));
    every.push(Outcome::Wake(lemonfiber_core::push::Wake {
        id: "w1".to_owned(),
        title: "lemonfiber".to_owned(),
        says: "Sonarr stopped answering".to_owned(),
        sent: Instant::from_seconds(1_794_009_600),
    }));
    every.push(Outcome::PushEndpoints(lemonfiber_core::push::Listing {
        endpoints: Vec::new(),
        removed: None,
        rehearsed: false,
    }));
    every.push(Outcome::Notify(lemonfiber_core::model::NotifyReport {
        state: lemonfiber_core::model::NotifyState::Unconfigured,
        backends: Vec::new(),
        unread: Vec::new(),
        rehearsed: false,
    }));
    every.push(Outcome::NotifyMine(
        lemonfiber_core::model::NotifyMineReport {
            offered: Vec::new(),
            phone: false,
            rehearsed: false,
        },
    ));
    every.push(Outcome::Settings(lemonfiber_core::model::SettingsReport {
        settings: Vec::new(),
        secrets: Vec::new(),
        change: None,
        entered: None,
        rehearsed: false,
        unvetted: None,
        waiting: Vec::new(),
        guards: Vec::new(),
        unsettled: Vec::new(),
        watched: None,
    }));
    every
}

/// The three a key answers with: one just minted, with everything a client elsewhere
/// needs, one minted as a claim, and a listing holding a key in use, one waiting to be
/// collected and one revoked.
fn the_keys() -> Vec<Outcome> {
    use lemonfiber_core::keys::{Claimed, Listed, Listing, Minted, Purpose, Secret, State};
    let source = lemonfiber_fixtures::ports::Chance::exactly(Some(vec![7; 32]));
    let Some(secret) = Secret::mint(&source) else {
        unreachable!("thirty-two bytes mint a key")
    };
    let listed = |name: &str, state: State| Listed {
        name: name.to_owned(),
        scope: "read".to_owned(),
        purpose: Purpose::Mcp,
        state,
        minted: Instant::from_seconds(1_791_180_000),
        used: Some(Instant::from_seconds(1_791_183_600)),
        revoked: None,
        member_minted: false,
        proved_by: None,
    };
    vec![
        Outcome::Minted(Minted {
            name: "ha".to_owned(),
            scope: "act".to_owned(),
            logs: Some("It reads the logs.".to_owned()),
            purpose: Purpose::HomeAssistant,
            secret,
            address: Some("https://den.local:8443".to_owned()),
            pin: Some("ab".repeat(32)),
            caution: None,
        }),
        Outcome::KeyClaim(Claimed {
            name: "camera".to_owned(),
            scope: "read".to_owned(),
            logs: Some("It reads the logs.".to_owned()),
            purpose: Purpose::Other,
            link: format!("lemonfiber://key?claim=lfc_{}", "7".repeat(64)),
            lapses: Instant::from_seconds(1_791_180_600),
        }),
        Outcome::Keys(Listing {
            keys: vec![
                listed("assistant", State::Active),
                listed("camera", State::Waiting),
                listed("gone", State::Revoked),
            ],
            revoked: Some("gone".to_owned()),
            purposes: "A purpose is what the minter said.".to_owned(),
            rehearsed: false,
        }),
    ]
}

/// The two a migration answers with, which are their own family and grew the list
/// past what one function may hold.
fn the_migrations() -> Vec<Outcome> {
    vec![
        Outcome::Migration(MigrationReport {
            read: true,
            standing: vec![StandingReport {
                project: "media".to_owned(),
                services: vec![OccupantReport {
                    service: "sonarr".to_owned(),
                    running: true,
                    ports: vec![8989],
                    adoptable: true,
                    config: lemonfiber_core::model::Location::At("/srv/apps/sonarr".to_owned()),
                    library: lemonfiber_core::model::Location::At("/srv/media".to_owned()),
                }],
            }],
            conflicts: vec![ConflictReport {
                port: 8989,
                wanted_by: "sonarr".to_owned(),
                held_by: "media/sonarr".to_owned(),
            }],
            unsupported: vec![UnsupportedReport {
                what: "media/ombi".to_owned(),
                because: "lemonfiber does not run this service".to_owned(),
            }],
            carrying: vec![CarryingReport {
                service: "sonarr".to_owned(),
                existing: "4.0.1".to_owned(),
                ours: "4.0.2".to_owned(),
                verdict: "upgrade".to_owned(),
                because: "backed up before anything opens it".to_owned(),
                backup_first: true,
                refused: false,
            }],
            not_carried: not_carried(),
            modes: offered(),
            beside: Vec::new(),
            linking: None,
        }),
        Outcome::Adoption(AdoptReport {
            project: Some("media".to_owned()),
            stance: Stance::Applied,
            ..AdoptReport::default()
        }),
        Outcome::Import(lemonfiber_core::model::ImportReport {
            carried: vec![lemonfiber_core::model::RecordReport {
                service: "sonarr".to_owned(),
                kind: "series".to_owned(),
                name: "Taskmaster".to_owned(),
            }],
            stance: Stance::Applied,
            ..lemonfiber_core::model::ImportReport::default()
        }),
        Outcome::Replacement(lemonfiber_core::model::ReplaceReport {
            project: Some("media".to_owned()),
            stopped: vec!["sonarr".to_owned()],
            stance: Stance::Applied,
            ..lemonfiber_core::model::ReplaceReport::default()
        }),
        Outcome::Beside(BesideReport {
            ports: vec![MovedReport {
                service: "sonarr".to_owned(),
                from: 8989,
                to: 8990,
            }],
            written: Some("/cfg/beside.yml".to_owned()),
            stance: Stance::Applied,
            ..BesideReport::default()
        }),
    ]
}

/// What a stack nobody has set up settled.
fn nothing_settled() -> lemonfiber_core::model::SettledReport {
    lemonfiber_core::model::SettledReport {
        setup: lemonfiber_core::model::SetUp::None,
        data_root: None,
        protocols: lemonfiber_core::config::Protocols::none(),
        service_user: lemonfiber_core::model::ServiceUser {
            uid: 1000,
            gid: 1000,
            from: lemonfiber_core::model::UserFrom::StackOwner,
        },
    }
}

/// The first half of the list above.
fn the_first_of_them() -> Vec<Outcome> {
    vec![
        Outcome::Version(a_version()),
        Outcome::Forms(some_forms()),
        Outcome::Preview(a_plan("media", Vec::new())),
        // A setting to list: an empty, unchanged config renders nothing at all,
        // which is correct and is covered by its own test.
        Outcome::Config(listing(vec![("DATA_ROOT", Origin::Operator)])),
        Outcome::Alerts(AlertReport {
            preset: "problems-only".to_owned(),
            means: "Told when something is wrong. Silence means healthy.".to_owned(),
            exceptions: vec![ExceptionReport {
                kind: "storage.space".to_owned(),
                wanted: true,
            }],
            kinds: Vec::new(),
            changed: true,
            rehearsed: false,
        }),
        Outcome::Quality(QualityReport {
            rehearsed: false,
            choices: vec![preset(false)],
            music: None,
            customised: false,
            overwritten: None,
            offered: lemonfiber_core::model::QualityOffered::default(),
            sync: Vec::new(),
            changes: None,
            explained: None,
            disposition: Disposition::Shown,
        }),
        Outcome::Upgrade(UpgradeReport {
            rehearsed: false,
            confirmed: true,
            media: Vec::new(),
        }),
        Outcome::Music(MusicReport {
            rehearsed: false,
            choice: music_pick(),
            disposition: Disposition::Recorded,
            outcome: None,
            changes: lemonfiber_core::quality::CHANGES.to_owned(),
        }),
        Outcome::Trace(a_trace()),
        Outcome::Household(HouseholdReport {
            rehearsed: false,
            signs_in_itself: None,
            members: Vec::new(),
            available: true,
            findings: Vec::new(),
            noted: Vec::new(),
            filtering: None,
            policy: None,
            allows: None,
            restored: None,
        }),
        Outcome::Held(HeldReport {
            rehearsed: false,
            member: "Ada".to_owned(),
            id: "a7f3".to_owned(),
            holdings: Vec::new(),
            available: true,
            findings: Vec::new(),
        }),
        Outcome::Playing(PlayingReport::default()),
        Outcome::Title(lemonfiber_core::model::TitleReport::default()),
        Outcome::PartWay(lemonfiber_core::model::PartWayReport::default()),
        Outcome::Granted(lemonfiber_core::model::GrantReport::default()),
        Outcome::Watched(lemonfiber_core::model::WatchedReport::default()),
        Outcome::Channels(lemonfiber_core::model::ChannelsReport::default()),
        Outcome::Guide(lemonfiber_core::model::GuideReport::default()),
        Outcome::Tuned(lemonfiber_core::model::TunedReport::default()),
        Outcome::Play(lemonfiber_core::model::PlayReport::default()),
        Outcome::SubtitleFlagged(lemonfiber_core::model::SubtitleFlagReport {
            id: "f1".to_owned(),
            language: "nl".to_owned(),
            flagged: lemonfiber_core::model::SubtitleFlagging::Looking,
            rehearsed: false,
        }),
        Outcome::SubtitleLanguages(lemonfiber_core::model::SubtitleLanguagesReport::default()),
        Outcome::Stuck(StuckReport {
            items: Vec::new(),
            incomplete: false,
        }),
        Outcome::Boot(lemonfiber_core::model::BootReport::default()),
        Outcome::Watcher(lemonfiber_core::model::WatcherReport::default()),
        Outcome::Queue(lemonfiber_core::model::QueueHealth::default()),
        Outcome::FrontDoor(FrontDoorReport {
            standing: Standing::Absent,
            chosen: Some(lemonfiber_core::door::Chosen::Derived),
            service: None,
            address: None,
            reaches: lemonfiber_core::door::Reaches::Unknown,
            unaddressed: None,
            facing: None,
            meaning: "there is none".to_owned(),
            beside: Vec::new(),
        }),
        a_stack(),
        Outcome::Settled(nothing_settled()),
        Outcome::from(a_lifecycle("up", a_plan("media", Vec::new()))),
        Outcome::Credentials(lemonfiber_core::credential::Inventory::of(Vec::new())),
    ]
}

/// How a shipped stack runs without lemonfiber.
fn a_stack() -> Outcome {
    Outcome::Stack(lemonfiber_core::model::StackReport {
        source: lemonfiber_core::model::StackSource::Bundled,
        project: "/srv/stack".to_owned(),
        env: "/srv/.env".to_owned(),
        plain_up: vec!["docker".to_owned(), "compose".to_owned()],
        non_interactive: lemonfiber_core::model::NonInteractive {
            form: "lemonfiber <command>".to_owned(),
        },
        exceptions: Vec::new(),
    })
}

/// What removing somebody would cost, unconfirmed.
fn a_member_removed() -> Outcome {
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
        own_account: None,
        taken_out: lemonfiber_core::ports::service::TakenOut::NotKnown,
        findings: Vec::new(),
    })
}

/// A backup of everything that left nothing out.
fn a_backup_of_everything() -> Outcome {
    Outcome::Backup(Capture {
        path: std::path::PathBuf::from("/data/lemonfiber/backups/full.tar.gz"),
        scope: Scope::WholeStack,
        sensitive: false,
        missing: Vec::new(),
        left_out: Vec::new(),
        access_lists: lemonfiber_core::backup::run::AccessLists::default(),
        pruned: Vec::new(),
        pace: lemonfiber_core::backup::Pace::of(1_024),
        rehearsed: false,
    })
}

/// A stack with nothing running and nothing wrong.
fn a_status() -> StatusReport {
    StatusReport {
        forms: Vec::new(),
        active_forms: Vec::new(),
        filtered: Vec::new(),
        condition: Condition::Inactive,
        undeclared: Vec::new(),
        services: Vec::new(),
        scheduled: Vec::new(),
        since_restore: None,
        owed: Vec::new(),
        disturbs: lemonfiber_core::model::Disturbances::all(lemonfiber_core::app::PATIENCE),
        waiting: Vec::new(),
        marked: Vec::new(),
        nonconforming: Vec::new(),
        low: Vec::new(),
    }
}

/// An invitation with nothing applied and no link of any kind.
fn an_invitation() -> Outcome {
    Outcome::Invitation(lemonfiber_core::model::Invitation {
        name: "ana".to_owned(),
        address: "http://a-machine.local:8096".to_owned(),
        join: None,
        unjoinable: None,
        caution: None,
        hours: 48,
        withdrawn: Vec::new(),
        suspended: Vec::new(),
        rehearsed: false,
        standing: lemonfiber_core::model::InvitationStanding::Made,
        linked: lemonfiber_core::model::Linked::Made,
        entry: lemonfiber_core::model::InvitationEntry::default(),
        applied: None,
    })
}

/// The second half of the list above.
fn the_rest_of_them() -> Vec<Outcome> {
    vec![
        Outcome::Status(a_status()),
        Outcome::Doctor(DoctorReport {
            rehearsed: false,
            overall: Overall::Healthy,
            findings: Vec::new(),
        }),
        Outcome::Seed(seed_report(Vec::new())),
        Outcome::Hosting(lemonfiber_core::model::HostingReport::default()),
        Outcome::Reset(ResetReport {
            offer: "00000000-00000000".to_owned(),
            ..ResetReport::default()
        }),
        Outcome::Word(a_term()),
        Outcome::Glossary(Vocabulary {
            words: vec![a_term()],
        }),
        a_backup_of_everything(),
        // Nothing gathered, nothing revealed and nothing written: the answer a
        // bare run gives, which is the one with every optional paragraph absent.
        Outcome::Bundle(Bundle {
            rehearsed: false,
            contents: Contents::default(),
            bytes: 0,
            path: None,
            would_go: None,
        }),
        Outcome::Restore(Box::new(Restoration {
            rehearsed: false,
            would: Preview {
                crossing: None,
                keeps_first: None,
                unbacked: None,
                returns: Vec::new(),
                household: None,
                manifest: an_archive(),
                downgrade: false,
                relocation: None,
                agreement: "5c3a1d20".to_owned(),
            },
            data_location: None,
            done: None,
        })),
        // Nothing offered and nothing put back: what a machine with nothing wrong
        // answers, which is also the pair with no list in either.
        Outcome::Repair(Mending::default()),
        Outcome::Undo(Reversal::default()),
        Outcome::Archives(Listing {
            archives: vec!["lemonfiber-full-1.tar.gz".to_owned()],
            not_restorable: Vec::new(),
        }),
        an_invitation(),
        a_handoff(),
        a_member_removed(),
        // Nothing measured and nothing taken, which is the answer with every
        // optional paragraph absent — and still a report rather than a blank.
        Outcome::Space(lemonfiber_core::space::reckon(
            &lemonfiber_core::space::Measured::default(),
        )),
        // An offer with the cost stated and nothing taken, which is the shape the
        // consequence has to survive being rendered in.
        Outcome::StopSeeding(lemonfiber_core::space::letting::offering(
            lemonfiber_core::space::Candidate {
                name: "A.Show.S01E01".to_owned(),
                bytes: 8_000,
                standing: lemonfiber_core::space::Standing::Seeding { ratio: 175 },
                consequence: Some(lemonfiber_core::space::RATIO_CONSEQUENCE.to_owned()),
            },
        )),
        // The same, over the line: nothing declared, nothing measured and no
        // client answering, which is the answer with every optional paragraph
        // absent and still a report rather than a blank.
        Outcome::Bandwidth(lemonfiber_core::bandwidth::weigh(
            &lemonfiber_core::bandwidth::Measured::default(),
        )),
        // A pause that reached one client and could not open the other, so both lines
        // of a report are drawn.
        Outcome::Pausing(a_pause()),
        // A removal that took the whole of what it found, with every paragraph a
        // manifest can carry present: a line going and a line kept, something
        // beside the library, a volume worth a note, a download still coming
        // down, a backup offered, a gap in the reading, and what was left behind.
        Outcome::Uninstall(a_removal()),
    ]
}

/// A removal carrying every paragraph the renderer can put out, so rendering it
/// exercises the whole of them rather than the two a simple case has.
fn a_removal() -> lemonfiber_core::uninstall::Uninstall {
    use lemonfiber_core::uninstall::{
        Coming, Confidence, Foreign, Item, Left, Manifest, Removal, Sort, Tier, Uninstall,
    };

    Uninstall {
        unseen: None,
        rehearsed: false,
        manifest: Manifest {
            unbacked: None,
            tier: Tier::Media,
            removes: Tier::Media.removes().to_owned(),
            keeps: Tier::Media.keeps().to_owned(),
            items: vec![
                Item {
                    name: "/srv/media/downloads".to_owned(),
                    sort: Sort::Path,
                    what: "the stack's own downloads".to_owned(),
                    bytes: Some(1_000),
                    kept: None,
                    secret: true,
                },
                Item {
                    name: "/srv/media".to_owned(),
                    sort: Sort::Path,
                    what: "the data location".to_owned(),
                    bytes: Some(1_500),
                    kept: Some("there are files beneath it the stack did not put there".to_owned()),
                    secret: false,
                },
            ],
            bytes: 1_000,
            foreign: vec![
                Foreign {
                    at: "Photographs".to_owned(),
                    files: 9,
                    bytes: 500,
                },
                Foreign {
                    at: "notes.txt".to_owned(),
                    files: 1,
                    bytes: 12,
                },
            ],
            volume: Some("the data location is on a network share".to_owned()),
            coming: vec![Coming {
                name: "A.Show.S01E01".to_owned(),
                progress: 94,
            }],
            coming_unread: Vec::new(),
            outside: vec![lemonfiber_core::uninstall::Outside {
                what: "Docker itself".to_owned(),
                why: "lemonfiber runs on it and did not install it".to_owned(),
                by_hand: "drag Docker to the Bin".to_owned(),
                found: true,
            }],
            backup: Some("Take a backup first".to_owned()),
            backups: None,
            confidence: Confidence::whole().short("the engine would not answer"),
            agreement: "deadbeef".to_owned(),
        },
        removal: Removal::Partial {
            gone: vec!["/srv/media/downloads".to_owned()],
            credentials: vec!["/cfg/lemonfiber/.env".to_owned()],
            not_backed_up: false,
            backups: None,
            left: vec![Left {
                name: "/srv/media/media/tv".to_owned(),
                why: "permission denied".to_owned(),
                by_hand: "rm -rf '/srv/media/media/tv'".to_owned(),
            }],
        },
        still_going: Vec::new(),
    }
}

mod outcomes;
mod plain;
mod settings;

/// A hand-off waiting on the device, which is the state that draws the most: the
/// address, its code, the steps and the apps.
fn a_handoff() -> Outcome {
    Outcome::Handoff(lemonfiber_core::model::Handoff {
        name: "ana".to_owned(),
        state: lemonfiber_core::model::HandoffState::Pending,
        reason: None,
        remedy: None,
        address: Some("http://a-machine.local:8096".to_owned()),
        caution: None,
        issued: None,
        quick_connect: false,
        steps: vec!["Open the app.".to_owned()],
        clients: Vec::new(),
        sessions: Vec::new(),
        rehearsed: false,
    })
}

/// A pause that stopped the torrent client and could not reach the Usenet one.
fn a_pause() -> lemonfiber_core::bandwidth::Pauses {
    use lemonfiber_core::bandwidth::{Paused, Pauses, Pausing, Pulling};
    Pauses {
        asked: Pausing::Pause,
        clients: vec![
            Paused {
                client: "qbittorrent".to_owned(),
                was: Some(Pulling::Fetching),
                now: Some(Pulling::Stopped),
                unreached: None,
            },
            Paused {
                client: "sabnzbd".to_owned(),
                was: None,
                now: None,
                unreached: Some("it would not answer".to_owned()),
            },
        ],
        caution: None,
        rehearsed: false,
        offer: String::new(),
    }
}
