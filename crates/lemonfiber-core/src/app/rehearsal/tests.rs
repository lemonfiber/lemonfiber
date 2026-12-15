use super::refusing::refused;
use super::{
    carried, not_taught_yet, verdict, Asked, Rehearsal, A_PASSWORD_IS_TYPED,
    A_RECORDING_IS_THE_RUN, A_SEARCH_IS_THE_ANSWER, MATERIAL_IS_MATERIAL,
    THE_CHECK_IS_THE_DISRUPTION, THE_WALK_IS_THE_OBSERVATION,
};
use crate::app::command::{
    AlertAction, Arranged, Asking, BandwidthAsked, Chosen, Decision, Filling, Keeping, Linking,
    MigrateAction, QualityAction, Removing, Setting, Settling, Surfacing,
};
use crate::app::engine::Waiting;
use crate::app::setup::SetupAction;
use crate::app::Restarting;
use crate::app::{authoring, plugins};
use crate::app::{repair, restore, update};
use crate::app::{
    Command, Diagnosing, Gathering, Inviting, LettingGo, Restoring, Teardown, Tracing,
};

/// A command that has not been taught to rehearse is refused rather than run.
///
/// Nothing carries this verdict today — every command that changes something has
/// since been taught to say what it would change — so the answer is handed over
/// directly rather than asked of a command. That is the point of it: this is the
/// escape hatch whoever adds the next command gets, and an escape hatch nothing
/// has ever been through is one nobody knows the shape of. What it must do is
/// refuse, and refuse under its own code: an operator who typed `--dry-run` and
/// was quietly run for real is the failure the whole flag exists to prevent, and
/// "this one has not been taught yet" is a different thing to be told from "this
/// one cannot be rehearsed at all".
#[test]
fn a_command_nobody_has_taught_to_rehearse_is_refused_under_its_own_code() {
    let untaught = Asked {
        named: "invent",
        rehearsal: Rehearsal::Untaught,
        disturbs: None,
        answers: &[],
    };

    // Carried as a `Result` rather than opened with a `let ... else`. The else
    // arm is a region no passing run enters, and the coverage gate counts it
    // against this file — the same reason the test below reaches for
    // `reasoning` instead of `matches!`.
    let answer = verdict(&untaught).map_err(|refusal| refusal.code);

    assert_eq!(answer, Err(not_taught_yet(untaught.named).code));
    assert_ne!(
        answer,
        Err(refused(&untaught, THE_WALK_IS_THE_OBSERVATION).code),
        "not taught yet and cannot be rehearsed are different things to be told"
    );
}

/// The two refusals are told apart by their code, which is what an operator
/// searches for and what a surface keys off.
#[test]
fn the_two_refusals_carry_codes_of_their_own() {
    // `not_taught_yet` builds its refusal from the command's name rather than from
    // its verdict, so any command names one — which matters, because nothing
    // carries `Untaught` today. What is asked here is about the two sentences, not
    // about which command happens to be on the board when somebody reads them.
    let untaught = Command::Seed.asked();
    let never = (Command::Walkthrough { item: None }).asked();
    // Read with `reasoning` rather than with `matches!`, which expands to a match
    // whose second arm is only taken when the assertion is about to fail — a region
    // no passing run enters and one the coverage gate counts.
    assert!(
        reasoning(never.rehearsal).is_some(),
        "a walkthrough should refuse the flag outright"
    );
    // Put through the decision as well as read off the verdict. This crate is
    // compiled twice and each copy is counted on its own, so an arm entered only
    // by the other copy is an arm this one is charged for.
    assert!(
        verdict(&never).is_err(),
        "the decision refuses what cannot be rehearsed"
    );
    assert_ne!(
        not_taught_yet(untaught.named).code,
        refused(&never, "the reason it gives").code,
        "a gap being closed and a limitation that will not change read alike"
    );
}

/// A refusal says which command refused, because an operator running a script
/// sees the message without the command beside it.
#[test]
fn a_refusal_names_the_command_it_refused() {
    let one = Command::Seed.asked();
    assert!(
        not_taught_yet(one.named).summary.contains("seed"),
        "a refusal that does not name the command leaves the operator guessing"
    );
}

/// Reading a credential and rotating one arrive as the same command, and only one
/// of them changes anything. A verdict taken at the outer variant would hold the
/// read to a rule written for the write.
#[test]
fn reading_a_credential_is_not_read_the_way_rotating_one_is() {
    assert!(Command::Credentials(Asking::Read).asked().rehearsal == Rehearsal::Reads);
    assert!(
        Command::Credentials(Asking::Rotate {
            credential: "qbittorrent".to_owned(),
            agreement: None,
        })
        .asked()
        .rehearsal
            == Rehearsal::Reports
    );
    let revoke = Command::Credentials(Asking::Revoke {
        plugin: "komga".to_owned(),
        credential: "SONARR_API_KEY".to_owned(),
        agreement: None,
    })
    .asked();
    assert!(revoke.rehearsal == Rehearsal::Reports);
    assert_eq!(revoke.named, "credentials revoke");
}

/// The reason a verdict gives, where it gives one.
///
/// Here rather than on `Rehearsal` because here is the only place that asks. A
/// verdict carries its reason and `permitted` reads it out of the pattern, so an
/// accessor beside it was a second way to ask one question — and the shipped
/// build never called it, which is a whole function's worth of lines nothing
/// enters and the coverage gate counts.
fn reasoning(rehearsal: Rehearsal) -> Option<&'static str> {
    match rehearsal {
        Rehearsal::Cannot(why) => Some(why),
        Rehearsal::Reads | Rehearsal::Reports | Rehearsal::Untaught => None,
    }
}

/// A trace, asked with and without a live search.
fn tracing(searching: bool) -> Command {
    Command::Trace(Tracing {
        term: "anything".to_owned(),
        season: None,
        searching,
    })
}

/// A doctor run, disruptive or not, acknowledging nothing.
fn examining(disruptive: bool) -> Command {
    Command::Doctor(Diagnosing {
        narrowing: crate::doctor::Narrowing::Suite,
        disruptive,
        accept: None,
    })
}

/// A recording of a plugin's run proofs, held to what is there or written.
fn recording(check: bool) -> Command {
    Command::Authoring(authoring::Asked::Record {
        path: "komga".into(),
        taking: crate::plugin::Retaking {
            check,
            ..crate::plugin::Retaking::default()
        },
    })
}

/// A support bundle, written out or only described.
fn bundling(write: bool) -> Command {
    Command::Support(Gathering {
        write,
        wanted: crate::bundle::run::Wanted::default(),
        dest: crate::app::support::Destination::Kept,
    })
}

/// The five that refuse the flag for good say so, the read half of each command
/// that shares a name with one does not, and the reason reaches the operator.
///
/// Driven rather than read, because the two halves of `trace` and of `doctor` are
/// one word to an operator and two arms here, as are the two halves of `plugin record`, and an arm nothing reaches is an arm
/// whose pattern could be wrong in either direction without anything saying so.
#[test]
fn what_cannot_be_rehearsed_is_told_from_the_read_beside_it() {
    for (command, refuses) in [
        (tracing(true), true),
        (tracing(false), false),
        (examining(true), true),
        (examining(false), false),
        (Command::Walkthrough { item: None }, true),
        (Command::Companion(crate::companion::Asked::Pair), true),
        (
            Command::Companion(crate::companion::Asked::certificate(Some(
                "00000000".to_owned(),
            ))),
            false,
        ),
        (bundling(false), false),
        (recording(true), false),
        (recording(false), true),
    ] {
        let asked = command.asked();
        assert!(
            reasoning(asked.rehearsal).is_some() == refuses,
            "{command:?} was read as the wrong one of the two"
        );
        // The reason reaches the operator rather than staying in the source, which
        // is the difference between refusing and refusing usefully.
        if let Some(why) = reasoning(asked.rehearsal) {
            assert!(refused(&asked, why).meaning.contains(why), "{command:?}");
        }
    }
}

/// Every command, against the answer a rehearsal of it gives.
///
/// The match is exhaustive, so the compiler already refuses a new command with no
/// verdict. What it cannot refuse is a *wrong* verdict, or a pattern catching more
/// than it means — and an arm nothing drives is an arm whose pattern could be wrong
/// in either direction with nothing to say so. Forty-five of these had never been
/// read by anything.
///
/// Here rather than beside the integration test that dispatches them, and the
/// reason is not tidiness. This file is compiled twice — once into the binary and
/// once for its own tests — and a table living in another crate leaves this copy's
/// arms unentered however thoroughly the other copy is driven. The coverage gate
/// counts both, which is how a module every line of which is reached came to read
/// as ninety-four per cent.
///
/// The sub-patterns are listed beside the variants they split, because the split is
/// where the mistake lives: `Support { write: false }` and `Support { .. }` are one
/// word to an operator and two arms here.
///
/// One group below per verdict, and the verdict written once for the group rather
/// than once per row, so the heading is the answer: a row that declared its own
/// answer beside itself would read correctly while sitting under the wrong heading.
fn every_verdict() -> Vec<(Command, Rehearsal)> {
    fn under(commands: Vec<Command>, verdict: Rehearsal) -> Vec<(Command, Rehearsal)> {
        commands
            .into_iter()
            .map(|command| (command, verdict))
            .collect()
    }

    let mut every = under(reads(), Rehearsal::Reads);
    every.extend(refused_for_good());
    every.extend(under(reports(), Rehearsal::Reports));
    every.extend(under(untaught(), Rehearsal::Untaught));
    every
}

/// The commands a rehearsal runs exactly as it always does.
///
/// Nothing here reaches for anything it could put back, so there is nothing to
/// hold off on and no report to give in place of the work.
fn reads() -> Vec<Command> {
    let mut every = read_beside();
    every.extend(read_by_the_surfaces());
    every
}

fn read_by_the_surfaces() -> Vec<Command> {
    vec![
        Command::Surface(Surfacing::Standing),
        Command::Surface(Surfacing::Gather { now: false }),
        Command::Surface(Surfacing::Glance { now: true }),
        Command::Surface(Surfacing::Fetch(crate::app::Fetching::Bundle {
            name: "lemonfiber-support-1.tar.gz".to_owned(),
        })),
        Command::Surface(Surfacing::Fetch(crate::app::Fetching::Kept {
            member: String::new(),
            reference: "r1".to_owned(),
        })),
        Command::Authoring(authoring::Asked::Published(authoring::Document::Schema)),
        Command::Authoring(authoring::Asked::Published(authoring::Document::Points)),
        Command::Authoring(authoring::Asked::Published(authoring::Document::Vocabulary)),
    ]
}

fn read_beside() -> Vec<Command> {
    vec![
        Command::WalkthroughOffer,
        Command::Surface(Surfacing::Standing),
        Command::Admission(crate::app::admitting::Asked::Caller(
            crate::app::admitting::Carried {
                offered: None,
                arrived: None,
                woken: false,
            },
        )),
        Command::Logs(crate::app::ReadingLogs {
            forms: Vec::new(),
            services: Vec::new(),
            tail: 10,
            follow: false,
        }),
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
        Command::Surface(Surfacing::Untune),
        Command::InFlight {
            forms: Vec::new(),
            services: Vec::new(),
        },
        Command::Served(crate::companion::served::Served {
            port: 8443,
            encrypted: true,
            network: true,
        }),
        Command::Serving,
        Command::Version,
        Command::Forms,
        Command::Preview {
            forms: vec!["library".to_owned()],
        },
        Command::ConfigGet {
            key: "DATA_ROOT".to_owned(),
        },
        Command::ConfigShow,
        Command::History,
        Command::Status { forms: Vec::new() },
        Command::Stuck,
        Command::FrontDoor(crate::app::Doorway::default()),
        Command::Stack,
        Command::Settled,
        Command::News,
        Command::Playing { member: None },
        Command::Explain {
            word: "seeding".to_owned(),
        },
        Command::Glossary,
        Command::Clients,
        Command::Catalogue,
        Command::Outbound,
        Command::Provenance,
        Command::Stored,
        Command::Plugins(plugins::Asked::Installed),
        Command::PluginCatalogue,
        Command::Authoring(authoring::Asked::Claims {
            path: "komga".into(),
        }),
        Command::Authoring(authoring::Asked::Conform {
            path: "komga".into(),
        }),
        Command::Authoring(authoring::Asked::Provenance {
            path: "komga".into(),
            keys: Vec::new(),
        }),
        recording(true),
        Command::Archives,
        Command::Migrate(MigrateAction::Survey),
        Command::Credentials(Asking::Read),
        Command::Credentials(Asking::Reveal {
            credential: "qbittorrent".to_owned(),
            confirmed: true,
        }),
        Command::Hosting(Keeping::Read),
        Command::Setup(SetupAction::Where),
        Command::SelfUpdate { to: None },
        bundling(false),
        tracing(false),
        examining(false),
    ]
}

/// Those that refuse the flag for good, each with its own reason.
///
/// Listed with their reasons rather than under one verdict, because here the
/// reason is the whole of the verdict: they differ in nothing else.
fn refused_for_good() -> Vec<(Command, Rehearsal)> {
    vec![
        (Command::Password, Rehearsal::Cannot(A_PASSWORD_IS_TYPED)),
        (
            Command::Admission(crate::app::admitting::Asked::Password(
                crate::app::admitting::Offered {
                    name: None,
                    claim: None,
                    peer: None,
                },
            )),
            Rehearsal::Cannot(A_PASSWORD_IS_TYPED),
        ),
        (
            Command::Admission(crate::app::admitting::Asked::Ended(None)),
            Rehearsal::Cannot(super::keyed::A_SESSION_ENDS_ITSELF),
        ),
        (tracing(true), Rehearsal::Cannot(A_SEARCH_IS_THE_ANSWER)),
        (
            examining(true),
            Rehearsal::Cannot(THE_CHECK_IS_THE_DISRUPTION),
        ),
        (
            Command::Walkthrough { item: None },
            Rehearsal::Cannot(THE_WALK_IS_THE_OBSERVATION),
        ),
        (
            Command::Companion(crate::companion::Asked::Pair),
            Rehearsal::Cannot(MATERIAL_IS_MATERIAL),
        ),
        (recording(false), Rehearsal::Cannot(A_RECORDING_IS_THE_RUN)),
    ]
}

/// The commands that report instead of acting.
///
/// Each builds what it would have filled in and stops before the step it cannot
/// take back.
///
/// Three lists rather than one, because one of them outgrew the length rule and
/// the seams were already written into it as comments. They are the three ways a
/// command comes to rehearse: it always did, it was taught to, or it already had
/// an answer for an unconfirmed run and a rehearsal is that answer with the yes
/// taken back on the way in.
fn reports() -> Vec<Command> {
    let mut every = always_reported();
    every.extend(taught_to_report());
    every.extend(answering_twice());
    every.push(Command::Surface(Surfacing::Export(
        crate::app::Exporting::Shown {
            text: String::new(),
            written: 1,
        },
    )));
    every
}

/// The ones that reported before any of this: the flag was read where it mattered
/// and the write was never reached.
fn always_reported() -> Vec<Command> {
    vec![
        Command::Up {
            forms: Vec::new(),
            offer: None,
        },
        Command::Start {
            forms: Vec::new(),
            services: Vec::new(),
        },
        Command::Down(Teardown {
            forms: Vec::new(),
            wait: Waiting::Never,
        }),
        Command::Halt(crate::app::Halting {
            forms: Vec::new(),
            services: Vec::new(),
            wait: crate::app::Waiting::Never,
        }),
        Command::Switch {
            forms: vec!["library".to_owned()],
            offer: None,
        },
        Command::Restart(Restarting {
            forms: Vec::new(),
            services: Vec::new(),
            offer: None,
        }),
        Command::Pull { forms: Vec::new() },
        Command::ConfigSet(Setting::to("DATA_ROOT", "/srv/library").agreed(true)),
        Command::Quality(QualityAction::Set {
            preset: crate::quality::Preset::Maximum,
            media_type: None,
            confirm: true,
        }),
        Command::Alerts(AlertAction::Set(crate::alert::Appetite::Everything)),
        Command::QualityMusic {
            format: crate::audio::Format::Lossless,
        },
        Command::Household { member: None },
        Command::Held(crate::app::Shelf {
            member: crate::app::Whom::Named("ana".to_owned()),
            most: 25,
        }),
        Command::Allowing(Chosen::default()),
        Command::Deciding(Decision {
            request: crate::collected::Reference::Filed(1),
            answer: crate::app::Answer::LetThrough,
        }),
        Command::Expiring(Arranged::After(30)),
        Command::Hosting(Keeping::Install {
            what: crate::app::Hostable::Watch,
            forms: Vec::new(),
        }),
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: crate::app::Allowance::default(),
            confirm: true,
        }),
        Command::Reissue {
            name: "ana".to_owned(),
        },
        Command::Handoff {
            name: "ana".to_owned(),
        },
        Command::Forget { confirm: true },
        Command::Space(crate::app::Reclaiming {
            agreement: Some("anything".to_owned()),
            only: Vec::new(),
        }),
        Command::StopSeeding(LettingGo {
            download: "anything".to_owned(),
            agreement: None,
        }),
        Command::Bandwidth(BandwidthAsked {
            down: Some("20".to_owned()),
            ..BandwidthAsked::default()
        }),
        Command::Downloads(crate::app::Downloading {
            asked: crate::bandwidth::pausing::Pausing::Pause,
            offer: None,
        }),
        Command::Uninstall(Removing {
            tier: crate::uninstall::Tier::Configuration,
            confirm: true,
            agreement: None,
            waiting: Waiting::Never,
        }),
    ]
}

/// Taught to report rather than to act: each stops short of the write and says
/// what the write would have been.
fn taught_to_report() -> Vec<Command> {
    use crate::app::{Viewing, Whom};
    use crate::ports::service::HowFar;
    let title = "0123456789abcdef0123456789abcdef".to_owned();
    vec![
        Command::Viewing(Viewing::Title {
            member: Whom::Defaults,
            id: title.clone(),
        }),
        Command::Viewing(Viewing::PartWay {
            member: Whom::Named("ana".to_owned()),
            most: 3,
        }),
        Command::Viewing(Viewing::Grant {
            member: "ana".to_owned(),
            device: "a-phone-0123".to_owned(),
        }),
        Command::Viewing(Viewing::Watched {
            member: "ana".to_owned(),
            id: title.clone(),
            how_far: HowFar {
                position: 1,
                ended: false,
            },
        }),
        Command::Viewing(Viewing::FlagSubtitle {
            member: "ana".to_owned(),
            id: title,
            language: "nl".to_owned(),
        }),
        Command::Viewing(Viewing::ApproveDevice {
            member: "ana".to_owned(),
            code: crate::app::Shown("482913".to_owned()),
        }),
        Command::Viewing(Viewing::Spoke {
            member: "ana".to_owned(),
        }),
        Command::Automations(crate::automations::Automating::Watched(
            crate::automations::WatchedAction::Hide {
                member: "ana".to_owned(),
                hidden: true,
            },
        )),
        examining_accepting(),
        Command::Watch { forms: Vec::new() },
        Command::Undo { run: None },
        Command::Credentials(Asking::Rotate {
            credential: "qbittorrent".to_owned(),
            agreement: None,
        }),
        Command::Setup(SetupAction::Apply),
        Command::Backup { service: None },
        Command::Plugins(plugins::Asked::Install {
            signers: Vec::new(),
            source: crate::plugin::Source::Path(std::path::PathBuf::from("/srv/komga")),
            consent: plugins::Consent::default(),
        }),
        Command::Plugins(plugins::Asked::Update {
            signers: Vec::new(),
            plugin: "komga".to_owned(),
            source: crate::plugin::Source::Path(std::path::PathBuf::from("komga")),
            consent: plugins::Consent::default(),
        }),
        Command::Plugins(plugins::Asked::Remove {
            plugin: "komga".to_owned(),
            consent: plugins::Consent::default(),
        }),
        Command::Plugins(plugins::Asked::Prove {
            plugin: "komga".to_owned(),
            consent: plugins::Consent::default(),
        }),
    ]
}

/// The ones that answer twice.
///
/// Here rather than under `Untaught` because the answer each gives unconfirmed is
/// the report a rehearsal wants, and `carried` is what takes the yes back on the
/// way in.
fn answering_twice() -> Vec<Command> {
    vec![
        Command::Companion(crate::companion::Asked::certificate(Some(
            "00000000".to_owned(),
        ))),
        Command::Migrate(MigrateAction::Act {
            mode: crate::migration::mode::Mode::Adopt,
            confirmed: true,
        }),
        Command::Migrate(MigrateAction::Replace {
            offer: Some("5c3a1d20".to_owned()),
        }),
        Command::Remove {
            name: "ana".to_owned(),
            agreement: Some("00000000-00000000-00000000".to_owned()),
        },
        Command::QualityUpgrade { confirm: true },
        Command::Repair {
            consent: crate::repair::run::Consent::Standing,
            disruptive: false,
        },
        Command::Reset {
            agreement: Some("00000000-00000000".to_owned()),
        },
        Command::Update(crate::update::run::Asked {
            approved: Vec::new(),
            service: None,
            confirm: true,
            wait: Waiting::Never,
            offer: None,
        }),
        Command::Restore(Restoring {
            archive: crate::app::restore::Kept::Named("anything".to_owned()),
            repoint: false,
            consent: crate::app::restore::Consent::Standing,
        }),
        bundling(true),
        Command::Seed,
        Command::Adopt,
    ]
}

/// The commands that change something and have not been taught to say what.
///
/// Empty, and kept rather than deleted: the verdict it stands for is still one of
/// the four, a command added tomorrow can still be given it, and a reader comparing
/// this table with the match wants to see that nothing carries it rather than to
/// find the row missing. `every_command_is_answered_the_way_the_table_says` reads
/// it whatever it holds.
fn untaught() -> Vec<Command> {
    Vec::new()
}

/// A doctor run acknowledging a finding, which is the third of its three arms.
fn examining_accepting() -> Command {
    Command::Doctor(Diagnosing {
        narrowing: crate::doctor::Narrowing::Suite,
        disruptive: false,
        accept: Some("storage.one-filesystem".to_owned()),
    })
}

/// Every command gives the verdict this module says it gives.
#[test]
fn every_command_is_answered_the_way_the_table_says() {
    // `then_some` rather than an `if` with a body, and the name built before
    // the comparison rather than inside it. A block that runs only when a row
    // disagrees is a block nothing enters while the table is right, and the
    // coverage gate counts regions: this test passing is exactly the condition
    // under which the old shape read as an unreached line. Naming all
    // sixty-five commands to use none of them costs nothing here.
    let wrong: Vec<String> = every_verdict()
        .into_iter()
        .filter_map(|(command, expected)| {
            let named = format!("{command:?}");
            (command.asked().rehearsal != expected).then_some(named)
        })
        .collect();

    assert!(
        wrong.is_empty(),
        "these were read as a verdict other than the one declared for them: {wrong:?}"
    );
}

/// The table, as written, so the kinds it names are read off it rather than off a
/// list of commands typed out beside it — a command missing from that list would be a
/// kind this never looked at.
const TABLE: &str = include_str!("../rehearsal.rs");

/// Every kind the table says a rehearsal is reported under, as it is written on the wire.
fn reported_under() -> Vec<String> {
    let mut kinds: Vec<String> = Vec::new();
    for arm in TABLE.split("reports(\"").skip(1) {
        let named = arm.split_once("])").map_or("", |(named, _)| named);
        for mention in named.split("kind::").skip(1) {
            let ident: String = mention
                .chars()
                .take_while(|letter| letter.is_ascii_uppercase() || *letter == '_')
                .collect();
            kinds.push(ident.to_ascii_lowercase().replace('_', "-"));
        }
    }
    kinds.sort();
    kinds.dedup();
    kinds
}

/// Every kind a rehearsal can be reported under says, in a field of its own, that it
/// was one: a surface that asked for a rehearsal is owed an answer it can tell from
/// the real run without reading the sentences.
#[test]
fn every_kind_a_rehearsal_is_reported_under_says_it_was_one() {
    let reported = reported_under();
    let known: Vec<&str> = crate::model::kind::ALL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    assert!(
        reported.len() > 20,
        "the table could not be read: {reported:?}"
    );
    for kind in &reported {
        assert!(
            known.contains(&kind.as_str()),
            "the table names no kind {kind}"
        );
    }
    // Marked, the outcome sets its own field when the run was a rehearsal, and a
    // marked payload without the field does not compile — so being on this list is
    // both halves of saying so.
    let saying: Vec<&str> = crate::app::outcome::SAID_AS_A_REHEARSAL
        .iter()
        .map(|kind| kind.as_str())
        .collect();
    let silent: Vec<&String> = reported
        .iter()
        .filter(|kind| !saying.contains(&kind.as_str()))
        .collect();
    assert!(
        silent.is_empty(),
        "these never say a rehearsal was one: {silent:?}"
    );
}

/// A command that reports a rehearsal names the kinds it reports under.
#[test]
fn every_command_that_reports_names_what_it_reports_under() {
    for command in reports() {
        let answer = command.asked();
        assert!(
            !answer.answers.is_empty(),
            "{} reports under no kind",
            answer.named
        );
    }
}

/// A rehearsed run's outcome says it was one, and a reading's is left as it was.
#[test]
fn an_outcome_is_said_as_a_rehearsal_only_where_one_can_be() {
    let reset = crate::app::Outcome::Reset(crate::model::ResetReport::default());
    let said = reset.said_as_a_rehearsal();
    assert!(matches!(said, crate::app::Outcome::Reset(ref report) if report.rehearsed));

    let read = crate::app::Outcome::Glossary(crate::glossary::vocabulary());
    assert_eq!(read.clone().said_as_a_rehearsal(), read);
}

/// A reading says it is no rehearsal's report, and an outcome without the field is left as
/// it was.
#[test]
fn a_reading_says_it_is_no_rehearsals_report() {
    let reset =
        crate::app::Outcome::Reset(crate::model::ResetReport::default()).said_as_a_rehearsal();
    let read = reset.said_as_a_reading();
    assert!(matches!(read, crate::app::Outcome::Reset(ref report) if !report.rehearsed));

    for rehearsed in [
        crate::app::Outcome::Renewed(crate::screening::Renewed {
            member: "a7f3".to_owned(),
            lasts_until: "2026-12-25".to_owned(),
            rehearsed: true,
        }),
        crate::app::Outcome::Upkeep(crate::app::upkeep::UpkeepReport {
            line: None,
            unread: None,
            update: crate::model::UpdateReport::default(),
            rehearsed: true,
        }),
    ] {
        let read = rehearsed.clone().said_as_a_reading();
        assert_ne!(read, rehearsed);
        assert_eq!(read.said_as_a_rehearsal(), rehearsed);
    }
    let glossary = crate::app::Outcome::Glossary(crate::glossary::vocabulary());
    assert_eq!(glossary.clone().said_as_a_reading(), glossary);
}

mod carrying;
mod keyed;
mod settling;
