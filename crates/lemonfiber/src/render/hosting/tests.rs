use super::{
    background, hosting, stands, underneath, Changed, HostedCommand, Hosting, HostingReport,
    StackReport, StackSource,
};
use lemonfiber::setting_up::Background;
use lemonfiber_core::instant::Instant;
use lemonfiber_core::model::{BackgroundJob, HostedWakes, MissedWake, WakesState};
use lemonfiber_core::ports::hosting::Manager;
use std::path::PathBuf;

fn a_command(name: &str, standing: Hosting) -> HostedCommand {
    HostedCommand {
        name: name.to_owned(),
        guarantees: "keeps a promise".to_owned(),
        command: format!("lemonfiber {name}"),
        standing,
        definition: None,
        runs: None,
        output: None,
        missing: None,
        takes_forms: name == "watch",
        follows: false,
        forms: None,
        wakes: None,
    }
}

fn a_report(manager: Manager, commands: Vec<HostedCommand>) -> HostingReport {
    HostingReport {
        rehearsed: false,
        manager,
        commands,
        changed: None,
        instruction: None,
        caveat: None,
    }
}

#[test]
fn a_command_nothing_keeps_running_says_it_stops_with_its_window() {
    let report = a_report(
        Manager::Launchd,
        vec![a_command("watch", Hosting::NotHosted)],
    );
    let text = hosting(&report).text();
    assert!(text.contains("launchd"));
    assert!(text.contains("watch — keeps a promise"));
    assert!(text.contains("stops when the window"));
    assert!(text.contains("would run: lemonfiber watch"));
}

#[test]
fn a_state_the_machine_would_not_confirm_is_never_shown_as_working() {
    let unverified = hosting(&a_report(
        Manager::Systemd,
        vec![a_command("expiring", Hosting::InstalledUnverified)],
    ))
    .text();
    assert!(unverified.contains("would not say whether it is running"));
    assert!(!unverified.contains("this machine is keeping it running"));
}

#[test]
fn every_state_has_words_of_its_own() {
    let every = [
        Hosting::NotHosted,
        Hosting::Hosted,
        Hosting::InstalledUnverified,
        Hosting::Stopped,
        Hosting::Orphaned,
        Hosting::Unsupported,
    ];
    let mut said: Vec<&str> = every.iter().map(|one| stands(*one)).collect();
    let held = said.len();
    said.sort_unstable();
    said.dedup();
    assert_eq!(said.len(), held);
}

#[test]
fn everything_a_definition_holds_is_shown_beneath_it() {
    let report = a_report(
        Manager::Launchd,
        vec![HostedCommand {
            definition: Some(PathBuf::from("/agents/com.lemonfiber.watch.plist")),
            runs: Some("/usr/local/bin/lemonfiber watch tv".to_owned()),
            output: Some(PathBuf::from("/records/watch.log")),
            missing: Some(PathBuf::from("/gone/lemonfiber")),
            ..a_command("watch", Hosting::Orphaned)
        }],
    );
    let text = hosting(&report).text();
    assert!(text.contains("runs: /usr/local/bin/lemonfiber watch tv"));
    assert!(text.contains("written to /records/watch.log"));
    assert!(text.contains("installed as /agents/com.lemonfiber.watch.plist"));
    assert!(text.contains("not there any more: /gone/lemonfiber"));
}

#[test]
fn a_platform_that_cannot_be_configured_is_told_what_to_do_instead() {
    let report = HostingReport {
        instruction: Some("arrange it yourself".to_owned()),
        ..a_report(
            Manager::Unsupported,
            vec![a_command("watch", Hosting::Unsupported)],
        )
    };
    let text = hosting(&report).text();
    assert!(text.contains("none"));
    assert!(text.contains("arrange it yourself"));
}

#[test]
fn a_manager_with_something_worth_knowing_says_it_before_it_is_relied_on() {
    let report = HostingReport {
        caveat: Some("it ends at logout".to_owned()),
        ..a_report(Manager::Systemd, Vec::new())
    };
    assert!(hosting(&report).text().contains("it ends at logout"));
}

#[test]
fn an_install_says_that_it_started_it_and_names_what_it_wrote() {
    let report = HostingReport {
        changed: Some(Changed {
            name: "watch".to_owned(),
            installed: true,
            touched: vec![PathBuf::from("/agents/com.lemonfiber.watch.plist")],
            started: true,
            rehearsed: false,
            forms: None,
            forms_before: None,
        }),
        ..a_report(Manager::Launchd, vec![a_command("watch", Hosting::Hosted)])
    };
    let text = hosting(&report).text();
    assert!(text.contains("installed watch"));
    assert!(text.contains("started it — watch is running now"));
    assert!(text.contains("/agents/com.lemonfiber.watch.plist"));
}

#[test]
fn a_removal_names_what_went_and_says_so_where_nothing_had_to() {
    let removed = HostingReport {
        changed: Some(Changed {
            name: "watch".to_owned(),
            installed: false,
            touched: vec![PathBuf::from("/agents/com.lemonfiber.watch.plist")],
            started: false,
            rehearsed: false,
            forms: None,
            forms_before: None,
        }),
        ..a_report(Manager::Launchd, Vec::new())
    };
    let text = hosting(&removed).text();
    assert!(text.contains("removed watch"));
    assert!(text.contains("/agents/com.lemonfiber.watch.plist"));

    let nothing = HostingReport {
        changed: Some(Changed {
            name: "watch".to_owned(),
            installed: false,
            touched: Vec::new(),
            started: false,
            rehearsed: false,
            forms: None,
            forms_before: None,
        }),
        ..a_report(Manager::Launchd, Vec::new())
    };
    assert!(hosting(&nothing)
        .text()
        .contains("nothing was installed for watch"));
}

#[test]
fn a_rehearsal_says_what_it_would_do_and_never_that_it_did_it() {
    let installing = HostingReport {
        changed: Some(Changed {
            name: "expiring".to_owned(),
            installed: true,
            touched: Vec::new(),
            started: false,
            rehearsed: true,
            forms: None,
            forms_before: None,
        }),
        ..a_report(Manager::Systemd, Vec::new())
    };
    let text = hosting(&installing).text();
    assert!(text.contains("would install expiring"));
    assert!(!text.contains("installed expiring"));

    let removing = HostingReport {
        changed: Some(Changed {
            name: "watch".to_owned(),
            installed: false,
            touched: vec![PathBuf::from("/agents/one.plist")],
            started: false,
            rehearsed: true,
            forms: None,
            forms_before: None,
        }),
        ..a_report(Manager::Launchd, Vec::new())
    };
    assert!(hosting(&removing).text().contains("would remove watch"));

    let nothing = HostingReport {
        changed: Some(Changed {
            name: "watch".to_owned(),
            installed: false,
            touched: Vec::new(),
            started: false,
            rehearsed: true,
            forms: None,
            forms_before: None,
        }),
        ..a_report(Manager::Launchd, Vec::new())
    };
    assert!(hosting(&nothing)
        .text()
        .contains("nothing is installed for watch"));
}

#[test]
fn an_install_that_did_not_start_it_does_not_say_it_did() {
    let report = HostingReport {
        changed: Some(Changed {
            name: "watch".to_owned(),
            installed: true,
            touched: vec![PathBuf::from("/agents/one.plist")],
            started: false,
            rehearsed: false,
            forms: None,
            forms_before: None,
        }),
        ..a_report(Manager::Launchd, Vec::new())
    };
    let text = hosting(&report).text();
    assert!(text.contains("installed watch"));
    assert!(!text.contains("running now"));
}

#[test]
fn how_the_stack_runs_without_lemonfiber_names_whose_it_is_the_words_and_what_they_leave_out() {
    let report = StackReport {
        source: StackSource::Own("/home/ada/my-stack".to_owned()),
        project: "/home/ada/.config/lemonfiber/stack".to_owned(),
        env: "/home/ada/.config/lemonfiber/.env".to_owned(),
        plain_up: ["docker", "compose", "up", "--detach"]
            .map(str::to_owned)
            .to_vec(),
        non_interactive: lemonfiber_core::model::NonInteractive {
            form: "lemonfiber <command>".to_owned(),
        },
        exceptions: vec![lemonfiber_core::model::StackException {
            part: "jellyfin".to_owned(),
            because: "installed first".to_owned(),
        }],
    };

    let said = underneath(&report).text();

    assert!(
        said.contains("Your own stack, from /home/ada/my-stack."),
        "{said}"
    );
    assert!(said.contains("docker compose up --detach"), "{said}");
    assert!(said.contains("as lemonfiber <command>."), "{said}");
    assert!(said.contains("jellyfin   installed first"), "{said}");

    let shipped = underneath(&StackReport {
        source: StackSource::Bundled,
        exceptions: Vec::new(),
        ..report
    })
    .text();
    assert!(shipped.contains("The stack this build ships."), "{shipped}");
    assert!(!shipped.contains("leave out"), "{shipped}");
}

#[test]
fn an_install_says_what_the_guard_guards_and_guarded_and_that_it_did_not_start() {
    let forms = |named: &[&str]| Some(named.iter().map(|form| (*form).to_owned()).collect());
    let report = HostingReport {
        changed: Some(Changed {
            name: "watch".to_owned(),
            installed: true,
            touched: Vec::new(),
            started: false,
            rehearsed: false,
            forms: forms(&["tv"]),
            forms_before: forms(&["tv", "movies"]),
        }),
        ..a_report(
            Manager::Systemd,
            vec![HostedCommand {
                forms: forms(&["tv"]),
                ..a_command("watch", Hosting::Stopped)
            }],
        )
    };
    let text = hosting(&report).text();
    assert!(text.contains("it did not start — watch is installed and not running"));
    assert!(text.contains("guards: tv"));
    assert!(text.contains("guarded before: tv, movies"));
}

#[test]
fn a_command_that_wakes_says_whether_on_time_when_it_last_did_and_why_not() {
    let at = Instant::from_seconds(1_798_416_000);
    let woke = |state, last_completed, missed: Option<&str>| {
        let wakes = HostedWakes {
            every_s: 30,
            grace_s: 600,
            state,
            started: Some(at),
            last_completed,
            missed: missed.map(|why| MissedWake {
                at,
                why: why.to_owned(),
            }),
        };
        let command = HostedCommand {
            wakes: Some(wakes),
            ..a_command("metrics", Hosting::Hosted)
        };
        hosting(&a_report(Manager::Launchd, vec![command])).text()
    };
    let fine = woke(WakesState::OnTime, Some(at), None);
    assert!(fine.contains("does its work on time, and last did it at 2026-12-28"));
    assert!(!fine.contains("came to nothing"));
    let late = woke(WakesState::Late, Some(at), Some("It was full."));
    assert!(late.contains("has stopped doing its work on time"));
    assert!(late.contains("its last wake came to nothing: It was full."));
    let unknown = woke(WakesState::Unknown, None, None);
    assert!(unknown.contains("is not known, and has not done it yet"));
}

#[test]
fn one_that_was_started_and_is_over_is_not_said_to_run_nor_to_have_failed_to_start() {
    let said = |name: &str, standing| {
        let report = HostingReport {
            changed: Some(Changed {
                name: name.to_owned(),
                installed: true,
                touched: Vec::new(),
                started: true,
                rehearsed: false,
                forms: None,
                forms_before: None,
            }),
            ..a_report(Manager::Systemd, vec![a_command(name, standing)])
        };
        hosting(&report).text()
    };
    let boot = said("boot", Hosting::Stopped);
    assert!(boot.contains("started it — boot is over once its work is done"));
    assert!(!boot.contains("did not start"));
    assert!(said("watch", Hosting::Stopped).contains("started it — watch is not running now"));
    assert!(said("watch", Hosting::Hosted).contains("started it — watch is running now"));
}

#[test]
fn a_guard_that_follows_says_so_and_which_forms_those_are_now() {
    let said = |forms: &[&str]| {
        let command = HostedCommand {
            follows: true,
            forms: Some(forms.iter().map(|form| (*form).to_owned()).collect()),
            ..a_command("watch", Hosting::Hosted)
        };
        hosting(&a_report(Manager::Systemd, vec![command])).text()
    };
    assert!(said(&["library"]).contains("guards the forms last started: library"));
    assert!(said(&[]).contains("guards the forms last started: none was started yet"));
}

/// How setup says `name` stands, asked for or not.
fn a_job(name: &str, wanted: bool, standing: Hosting) -> BackgroundJob {
    BackgroundJob {
        name: name.to_owned(),
        wanted,
        standing,
        why: None,
        lacking: (!standing.installed()).then(|| "Nothing comes back.".to_owned()),
        command: format!("lemonfiber hosting install {name}"),
    }
}

/// What setup says of `jobs`, with each flag of `read_as_no` not given.
fn after_setup(jobs: Vec<BackgroundJob>, read_as_no: &[&str]) -> String {
    background(&Background {
        jobs,
        read_as_no: read_as_no.iter().map(|flag| (*flag).to_owned()).collect(),
    })
    .text()
}

#[test]
fn what_setup_installed_is_said_to_be_installed_and_to_run() {
    let said = after_setup(
        vec![
            a_job("boot", true, Hosting::Stopped),
            a_job("watch", true, Hosting::Hosted),
        ],
        &[],
    );
    assert!(said.contains("after a restart: installed, and runs at each start"));
    assert!(said.contains("watch in the background: this machine is keeping it running"));
    assert!(!said.contains("without it"), "{said}");
    assert!(!said.contains("Read as a no"), "{said}");
}

#[test]
fn what_setup_did_not_install_says_what_goes_without_it_and_what_installs_it() {
    let refused = BackgroundJob {
        why: Some("The service manager refused".to_owned()),
        ..a_job("watch", true, Hosting::NotHosted)
    };
    let said = after_setup(
        vec![a_job("boot", false, Hosting::NotHosted), refused],
        &["--autostart"],
    );
    assert!(said.contains("after a restart: no"), "{said}");
    assert!(said.contains("without it: Nothing comes back."), "{said}");
    assert!(said.contains("to install it: lemonfiber hosting install boot"));
    assert!(
        said.contains("background: could not be installed"),
        "{said}"
    );
    assert!(said.contains("why: The service manager refused"), "{said}");
    assert!(said.contains("because it was not given: --autostart."));
}
