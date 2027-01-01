use crate::alert::Appetite;
use crate::app::{
    update, AlertAction, Automating, BandwidthAsked, CleanupAction, Command, Diagnosing, LettingGo,
    QualityAction, ReadingLogs, Reclaiming, Removing, Restarting, SubtitlesAction, Teardown,
    Viewing, Waiting,
};
use crate::doctor::Narrowing;
use crate::uninstall::Tier;
use crate::update::run::Underway;

/// A diagnosis somebody asked for is an answer, also where it disturbs what runs.
#[test]
fn a_diagnosis_only_answers() {
    for disruptive in [false, true] {
        let asked = Command::Doctor(Diagnosing {
            narrowing: Narrowing::Suite,
            disruptive,
            by_hand: true,
            accept: None,
        });
        assert!(asked.only_answers(), "{disruptive}");
    }
}

/// What starts, stops or fetches says what it does as it goes, and so does a read of the logs.
#[test]
fn what_acts_and_what_reads_the_logs_goes_on_saying() {
    for asked in [
        Command::Up {
            forms: Vec::new(),
            offer: None,
        },
        Command::Down(Teardown {
            forms: Vec::new(),
            wait: Waiting::Never,
        }),
        Command::Pull { forms: Vec::new() },
        Command::Restart(Restarting {
            forms: Vec::new(),
            services: Vec::new(),
            offer: None,
        }),
        Command::Seed,
        Command::Logs(ReadingLogs {
            forms: Vec::new(),
            services: Vec::new(),
            tail: 10,
            follow: false,
        }),
        Command::Reset {
            agreement: Some("agreed".to_owned()),
        },
    ] {
        assert!(!asked.only_answers(), "{asked:?}");
    }
}

/// An update of every service, as far as it was agreed to.
fn an_update(confirm: bool, offer: Option<&str>) -> Command {
    Command::Update(update::Asked {
        service: None,
        confirm,
        underway: Underway::default(),
        offer: offer.map(str::to_owned),
        approved: Vec::new(),
    })
}

/// A completed download let go, as far as it was agreed to.
fn a_letting_go(agreement: Option<&str>) -> Command {
    Command::StopSeeding(LettingGo {
        download: "a download".to_owned(),
        agreement: agreement.map(str::to_owned),
    })
}

/// What states its cost first only answers until it is agreed to.
#[test]
fn what_is_asked_first_only_answers_and_acts_once_agreed() {
    let removing = Removing::surveying(Tier::Services);
    for asked in [
        Command::Automations(Automating::List),
        Command::Automations(Automating::Cleanup(CleanupAction::Show)),
        Command::Bandwidth(BandwidthAsked::default()),
        a_letting_go(None),
        Command::Uninstall(removing.clone()),
        an_update(false, None),
    ] {
        assert!(asked.only_answers(), "{asked:?}");
    }
    for asked in [
        Command::Automations(Automating::Cleanup(CleanupAction::Plan)),
        Command::Bandwidth(BandwidthAsked {
            down: Some("50%".to_owned()),
            ..BandwidthAsked::default()
        }),
        a_letting_go(Some("agreed")),
        Command::Uninstall(removing.clone().confirmed(true)),
        Command::Uninstall(removing.agreeing(Some("agreed".to_owned()))),
        an_update(true, None),
        an_update(false, Some("agreed")),
    ] {
        assert!(!asked.only_answers(), "{asked:?}");
    }
}

/// Space made again, a member removed and a full reset, as far as each was agreed to.
fn what_takes_an_agreement(agreement: Option<&str>) -> [Command; 3] {
    let agreement = agreement.map(str::to_owned);
    [
        Command::Space(Reclaiming {
            agreement: agreement.clone(),
            only: Vec::new(),
        }),
        Command::Remove {
            name: "ada".to_owned(),
            agreement: agreement.clone(),
        },
        Command::Reset { agreement },
    ]
}

/// What only shows a choice answers, and what makes or carries out one acts.
#[test]
fn what_shows_a_choice_only_answers_and_what_makes_one_acts() {
    for asked in [
        Command::History,
        Command::Household { member: None },
        Command::Alerts(AlertAction::Show),
        Command::Quality(QualityAction::Show),
        Command::Subtitles(SubtitlesAction::Show),
        Command::Subtitles(SubtitlesAction::Languages),
        Command::Viewing(Viewing::Channels {
            member: "ada".to_owned(),
        }),
        Command::Forget {
            confirm: false,
            unseen: None,
        },
    ]
    .into_iter()
    .chain(what_takes_an_agreement(None))
    {
        assert!(asked.only_answers(), "{asked:?}");
    }
    for asked in [
        Command::Alerts(AlertAction::Set(Appetite::Everything)),
        Command::Quality(QualityAction::Reapply),
        Command::Subtitles(SubtitlesAction::Prove),
        Command::Viewing(Viewing::Grant {
            member: "ada".to_owned(),
            device: "the television".to_owned(),
        }),
        Command::Forget {
            confirm: true,
            unseen: None,
        },
    ]
    .into_iter()
    .chain(what_takes_an_agreement(Some("agreed")))
    {
        assert!(!asked.only_answers(), "{asked:?}");
    }
}
