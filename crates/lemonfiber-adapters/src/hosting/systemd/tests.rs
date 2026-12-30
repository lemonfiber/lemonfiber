use super::{quoted, quoting, timed, written, Host, Hosted, Standing, Systemd};
use lemonfiber_fixtures::support::Sequenced;
use lemonfiber_ports::hosting::{Cadence, Failure, Held, Manager, Placed, Program};
use lemonfiber_ports::process::Output;
use lemonfiber_ports::Runner;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn spoke(status: i32, stdout: &str) -> Output {
    Output {
        status: Some(status),
        stdout: stdout.to_owned(),
        stderr: String::new(),
    }
}

fn a_command(output: PathBuf) -> Hosted {
    Hosted {
        name: "expiring".to_owned(),
        program: PathBuf::from("/nowhere/lemonfiber"),
        arguments: vec!["household".to_owned(), "expiring".to_owned()],
        output,
        about: "closes requests nobody ruled on".to_owned(),
        cadence: Cadence::Kept,
        ends: false,
    }
}

fn every_minute(output: PathBuf) -> Hosted {
    Hosted {
        cadence: Cadence::Minutely,
        ..a_command(output)
    }
}

fn both(dir: &Path) -> (PathBuf, PathBuf) {
    (
        dir.join("lemonfiber-expiring.service"),
        dir.join("lemonfiber-expiring.timer"),
    )
}

fn units(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    super::super::scratch(name)
}

fn over(dir: &Path, answers: Vec<Output>) -> (Systemd, Arc<Sequenced>) {
    let runner = Sequenced::answering(answers.into_iter().map(Ok).collect());
    (
        Systemd::over(dir.to_path_buf(), Arc::clone(&runner) as Arc<dyn Runner>),
        runner,
    )
}

/// What systemd answers as a unit is installed and started: the directory read again, the
/// unit enabled, restarted, and asked about.
fn started() -> Vec<Output> {
    vec![
        spoke(0, ""),
        spoke(0, ""),
        spoke(0, ""),
        spoke(0, "active\n"),
    ]
}

/// The same, and asked about once more.
fn twice_active() -> Vec<Output> {
    let mut answers = started();
    answers.push(spoke(0, "active\n"));
    answers
}

/// Which of its operations systemd was asked for, in order.
fn asked(runner: &Sequenced) -> Vec<String> {
    runner
        .seen()
        .into_iter()
        .filter_map(|argv| argv.into_iter().nth(2))
        .collect()
}

#[tokio::test]
async fn a_run_over_at_once_started_where_it_may_end_and_one_that_failed_did_not() {
    let dir = units("systemd-over");
    for (named, ends, said, started) in [
        ("boot ended with its work done", true, "inactive\n", true),
        ("boot is ending", true, "deactivating\n", true),
        ("boot failed", true, "failed\n", false),
        ("a guard ended at once", false, "inactive\n", false),
        ("a guard failed", false, "failed\n", false),
        ("a guard goes on", false, "active\n", true),
        ("systemd says nothing of it", false, "unknown\n", true),
    ] {
        let mut answers = vec![spoke(0, ""), spoke(0, ""), spoke(0, "")];
        answers.push(spoke(3, said));
        let (systemd, _) = over(&dir, answers);
        let placed = systemd
            .place(&Hosted {
                ends,
                ..a_command(dir.join("expiring.log"))
            })
            .await;
        assert_eq!(placed.map(|placed| placed.started), Ok(started), "{named}");
    }
}

#[tokio::test]
async fn a_unit_refused_over_one_that_was_installed_puts_that_one_back_and_starts_it() {
    let dir = units("systemd-put-back");
    let refusal = Output {
        status: Some(1),
        stdout: String::new(),
        stderr: "Job failed".to_owned(),
    };
    let done = || spoke(0, "");
    let (systemd, runner) = over(
        &dir,
        vec![done(), done(), refusal, done(), done(), done(), done()],
    );
    let (unit, timer) = both(&dir);
    let _ = std::fs::create_dir_all(&*dir);
    assert!(std::fs::write(&unit, "[Unit]\nDescription=before\n").is_ok());

    let placed = systemd.place(&a_command(dir.join("expiring.log"))).await;

    assert!(matches!(placed, Err(Failure::Refused { .. })));
    assert_eq!(
        std::fs::read_to_string(&unit).ok().as_deref(),
        Some("[Unit]\nDescription=before\n")
    );
    assert!(!timer.exists());
    assert_eq!(
        asked(&runner),
        [
            "daemon-reload",
            "enable",
            "restart",
            "disable",
            "daemon-reload",
            "enable",
            "restart"
        ]
    );
}

#[tokio::test]
async fn a_unit_systemd_would_not_restart_is_taken_back_with_its_place_at_login() {
    let dir = units("systemd-unrestarted");
    let (systemd, runner) = over(
        &dir,
        vec![
            spoke(0, ""),
            spoke(0, ""),
            Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "Job failed".to_owned(),
            },
            spoke(0, ""),
            spoke(0, ""),
        ],
    );
    assert_eq!(
        systemd.place(&a_command(dir.join("expiring.log"))).await,
        Err(Failure::Refused {
            manager: "systemd",
            reason: "Job failed".to_owned(),
        })
    );
    assert_eq!(
        asked(&runner),
        [
            "daemon-reload",
            "enable",
            "restart",
            "disable",
            "daemon-reload"
        ]
    );
    assert!(!dir.join("lemonfiber-expiring.service").exists());
}

#[test]
fn an_argument_goes_out_quoted_and_comes_back_as_it_was() {
    for word in [
        "/usr/local/bin/lemonfiber",
        "/media/My Films",
        "a \"quoted\" form",
        "back\\slash",
        "%h",
        "50%% done",
        "$HOME",
        "a$$b",
        "%$",
        "[Service] ExecStartPre=/bin/true",
    ] {
        assert_eq!(quoted(&quoting(word)), vec![word.to_owned()]);
    }
    assert_eq!(
        quoted(&format!("{} {}", quoting("one"), quoting("two"))),
        vec!["one".to_owned(), "two".to_owned()]
    );
    assert!(quoted("").is_empty());
}

#[test]
fn the_unit_says_what_it_runs_where_it_writes_and_that_it_stays_ended() {
    let text = written(&a_command(PathBuf::from("/r/expiring.log")));
    assert!(text.contains("ExecStart=\"/nowhere/lemonfiber\" \"household\" \"expiring\""));
    assert!(text.contains("StandardOutput=append:/r/expiring.log"));
    assert!(text.contains("StandardError=append:/r/expiring.log"));
    assert!(text.contains("Restart=no"));
    assert!(text.contains("TimeoutStopSec=10"));
    assert!(text.contains("WantedBy=default.target"));
    assert!(text.contains("Description=lemonfiber: closes requests nobody ruled on"));
}

#[test]
fn a_sign_systemd_would_expand_is_written_doubled_wherever_it_appears() {
    let mut hosted = a_command(PathBuf::from("/r/100%/expiring.log"));
    hosted.arguments = vec!["%h".to_owned(), "$HOME".to_owned()];
    hosted.about = "keeps 100% of it".to_owned();
    let text = written(&hosted);
    assert!(text.contains("ExecStart=\"/nowhere/lemonfiber\" \"%%h\" \"$$HOME\""));
    assert!(text.contains("StandardOutput=append:/r/100%%/expiring.log"));
    assert!(text.contains("Description=lemonfiber: keeps 100%% of it"));
}

#[test]
fn a_value_on_one_line_stays_inside_the_one_directive_it_was_written_into() {
    let mut hosted = a_command(PathBuf::from("/r/expiring.log"));
    hosted.arguments = vec!["[Service] ExecStartPre=/bin/true".to_owned()];
    let text = written(&hosted);
    assert_eq!(text.matches("[Service]").count(), 2);
    assert!(!text.lines().any(|line| line.starts_with("ExecStartPre=")));
}

#[tokio::test]
async fn a_value_with_a_line_break_in_it_is_never_written_or_handed_to_systemd() {
    let dir = units("systemd-line-break");
    let path = |name: &str| PathBuf::from(name);
    let broken = [
        ("an argument", {
            let mut one = a_command(dir.join("expiring.log"));
            one.arguments =
                vec!["tv\n[Service]\nExecStartPre=/bin/sh -c 'touch /tmp/owned'".to_owned()];
            one
        }),
        ("the program", {
            let mut one = a_command(dir.join("expiring.log"));
            one.program = path("/bin/lemonfiber\rExecStartPre=/bin/true");
            one
        }),
        (
            "the output",
            a_command(path("/r/x.log\nExecStartPre=/bin/true")),
        ),
        ("the description", {
            let mut one = a_command(dir.join("expiring.log"));
            one.about = "closes\u{0}requests".to_owned();
            one
        }),
    ];
    for (which, hosted) in broken {
        let (systemd, runner) = over(&dir, Vec::new());
        assert!(
            matches!(
                systemd.place(&hosted).await,
                Err(Failure::Unwritable { ref reason, .. }) if reason.contains("control character")
            ),
            "{which} with a control character in it was not refused"
        );
        assert!(runner.seen().is_empty(), "{which}: systemctl was asked");
        assert!(
            !dir.join("lemonfiber-expiring.service").exists(),
            "{which}: a unit was written"
        );
    }
}

#[tokio::test]
async fn installing_re_reads_the_directory_then_enables_and_starts_it() {
    let dir = units("systemd-place");
    let (systemd, runner) = over(&dir, started());
    assert_eq!(
        systemd.place(&a_command(dir.join("expiring.log"))).await,
        Ok(Placed {
            definition: dir.join("lemonfiber-expiring.service"),
            started: true,
        })
    );
    assert_eq!(
        asked(&runner),
        ["daemon-reload", "enable", "restart", "is-active"]
    );
    assert!(dir.join("lemonfiber-expiring.service").is_file());
}

/// systemd starts no command whose output has nowhere to go, so the folder is there before the
/// unit is started, and nothing is installed where it cannot be made.
#[tokio::test]
async fn the_folder_a_command_writes_in_is_made_before_it_is_installed() {
    let dir = units("systemd-housed");
    let (systemd, _) = over(&dir, started());
    let output = dir.join("hosted").join("expiring.log");
    assert!(systemd.place(&a_command(output)).await.is_ok());
    assert!(dir.join("hosted").is_dir());

    let (blocked, runner) = over(&dir, Vec::new());
    let output = dir.join("lemonfiber-expiring.service").join("expiring.log");
    assert!(matches!(
        blocked.place(&a_command(output.clone())).await,
        Err(Failure::Unwritable { at, .. }) if at == output
    ));
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
}

#[tokio::test]
async fn an_install_systemd_refused_leaves_no_unit_behind() {
    let dir = units("systemd-refused");
    let (systemd, _) = over(
        &dir,
        vec![
            spoke(0, ""),
            Output {
                status: Some(1),
                stdout: String::new(),
                stderr: "Failed to enable unit: Unit file is masked".to_owned(),
            },
            spoke(0, ""),
        ],
    );
    assert_eq!(
        systemd.place(&a_command(dir.join("expiring.log"))).await,
        Err(Failure::Refused {
            manager: "systemd",
            reason: "Failed to enable unit: Unit file is masked".to_owned(),
        })
    );
    assert!(!dir.join("lemonfiber-expiring.service").exists());
}

#[tokio::test]
async fn an_install_that_could_not_run_systemctl_leaves_nothing_behind() {
    let dir = units("systemd-absent-systemctl");
    let (systemd, _) = over(&dir, vec![spoke(0, "")]);
    assert_eq!(
        systemd.place(&a_command(dir.join("expiring.log"))).await,
        Err(Failure::Refused {
            manager: "systemd",
            reason: "systemctl could not be run".to_owned(),
        })
    );
    assert!(!dir.join("lemonfiber-expiring.service").exists());
}

#[tokio::test]
async fn this_says_which_manager_it_speaks_to() {
    let (systemd, _) = over(&units("systemd-manager"), Vec::new());
    assert_eq!(systemd.manager(), Manager::Systemd);
}

#[tokio::test]
async fn a_name_nothing_is_installed_under_reads_as_nothing() {
    let dir = units("systemd-none");
    let (systemd, _) = over(&dir, Vec::new());
    assert_eq!(systemd.standing("expiring").await, Ok(Held::absent()));
    assert_eq!(systemd.withdraw("expiring").await, Ok(Vec::new()));
}

#[tokio::test]
async fn what_is_installed_is_read_back_out_of_the_unit_that_was_written() {
    let dir = units("systemd-standing");
    let (systemd, _) = over(&dir, twice_active());
    let log = dir.join("expiring.log");
    assert!(systemd.place(&a_command(log.clone())).await.is_ok());
    assert_eq!(
        systemd.standing("expiring").await,
        Ok(Held {
            standing: Standing::Running,
            definition: Some(dir.join("lemonfiber-expiring.service")),
            program: Some(Program {
                at: PathBuf::from("/nowhere/lemonfiber"),
                present: false,
            }),
            runs: Some("/nowhere/lemonfiber household expiring".to_owned()),
            arguments: vec!["household".to_owned(), "expiring".to_owned()],
            output: Some(log),
        })
    );
}

#[tokio::test]
async fn a_doubled_sign_is_read_back_single() {
    let dir = units("systemd-signs");
    let (systemd, _) = over(&dir, twice_active());
    let log = dir.join("100%").join("expiring.log");
    let mut hosted = a_command(log.clone());
    hosted.arguments = vec!["%h".to_owned(), "$HOME".to_owned()];
    assert!(systemd.place(&hosted).await.is_ok());
    let held = systemd.standing("expiring").await;
    assert_eq!(
        held.as_ref().map(|held| held.runs.clone()),
        Ok(Some("/nowhere/lemonfiber %h $HOME".to_owned()))
    );
    assert_eq!(held.map(|held| held.output), Ok(Some(log)));
}

#[tokio::test]
async fn a_unit_naming_a_program_that_is_there_says_it_is_there() {
    let dir = units("systemd-present");
    let program = dir.join("lemonfiber");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&program, "");
    let _ = std::fs::write(
        dir.join("lemonfiber-expiring.service"),
        written(&Hosted {
            program: program.clone(),
            ..a_command(dir.join("expiring.log"))
        }),
    );
    let (systemd, _) = over(&dir, vec![spoke(0, "active")]);
    assert_eq!(
        systemd.standing("expiring").await.map(|held| held.program),
        Ok(Some(Program {
            at: program,
            present: true,
        }))
    );
}

#[tokio::test]
async fn a_unit_that_says_nothing_about_what_it_runs_names_nothing() {
    let dir = units("systemd-bare");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("lemonfiber-expiring.service"), "[Unit]\n");
    let (systemd, _) = over(&dir, vec![spoke(0, "inactive")]);
    assert_eq!(
        systemd.standing("expiring").await,
        Ok(Held {
            standing: Standing::Stopped,
            definition: Some(dir.join("lemonfiber-expiring.service")),
            program: None,
            runs: None,
            arguments: Vec::new(),
            output: None,
        })
    );
}

#[tokio::test]
async fn every_answer_systemctl_can_give_about_a_unit_is_read() {
    let dir = units("systemd-says");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("lemonfiber-expiring.service"), "[Unit]\n");
    let cases = [
        (vec![spoke(0, "active\n")], Standing::Running),
        (vec![spoke(3, "inactive\n")], Standing::Stopped),
        (vec![spoke(3, "failed\n")], Standing::Stopped),
        (vec![spoke(0, "activating\n")], Standing::Stopped),
        (vec![spoke(0, "deactivating\n")], Standing::Stopped),
        (vec![spoke(4, "unknown\n")], Standing::Unsaid),
        (Vec::new(), Standing::Unsaid),
    ];
    for (answers, expected) in cases {
        let (systemd, _) = over(&dir, answers);
        assert_eq!(
            systemd.standing("expiring").await.map(|held| held.standing),
            Ok(expected)
        );
    }
}

#[tokio::test]
async fn taking_it_back_disables_it_first_and_then_the_unit_goes() {
    let dir = units("systemd-withdraw");
    let _ = std::fs::create_dir_all(&dir);
    let at = dir.join("lemonfiber-expiring.service");
    let _ = std::fs::write(&at, "[Unit]\n");
    let (systemd, runner) = over(
        &dir,
        vec![spoke(0, ""), spoke(3, "inactive\n"), spoke(0, "")],
    );
    assert_eq!(systemd.withdraw("expiring").await, Ok(vec![at.clone()]));
    assert!(runner.ran("disable"));
    assert!(runner.ran("daemon-reload"));
    assert!(!at.exists());
}

/// Nothing here is ever asked of the system manager, in either direction.
///
/// The requirement is that hosting needs no administrative rights, and the whole
/// of what keeps that true is one flag: `systemctl` without `--user` addresses
/// the system instance, which would need them and would run as somebody else.
/// Asserted over every call rather than at each site, because a flag that has to
/// be remembered at four call sites is one that will be forgotten at a fifth.
#[tokio::test]
async fn every_call_addresses_the_operators_own_session_and_never_the_system() {
    let dir = units("systemd-own-session");
    let _ = std::fs::create_dir_all(&dir);
    let at = dir.join("lemonfiber-expiring.service");
    let _ = std::fs::write(&at, "[Unit]\n");
    let (systemd, runner) = over(
        &dir,
        twice_active()
            .into_iter()
            .chain([spoke(0, ""), spoke(3, "inactive\n"), spoke(0, "")])
            .collect(),
    );
    assert!(systemd
        .place(&a_command(dir.join("expiring.log")))
        .await
        .is_ok());
    assert!(systemd.standing("expiring").await.is_ok());
    assert!(systemd.withdraw("expiring").await.is_ok());

    let calls = runner.seen();
    assert!(calls.len() >= 5, "the three operations ran: {calls:?}");
    for argv in calls {
        assert!(
            argv.first().is_some_and(|program| program == "systemctl")
                && argv.iter().any(|word| word == "--user"),
            "{argv:?} would have been addressed to the system manager"
        );
    }
}

#[tokio::test]
async fn one_that_is_still_running_afterwards_is_refused_and_kept() {
    let dir = units("systemd-stubborn");
    let _ = std::fs::create_dir_all(&dir);
    let at = dir.join("lemonfiber-expiring.service");
    let _ = std::fs::write(&at, "[Unit]\n");
    let (systemd, _) = over(&dir, vec![spoke(0, ""), spoke(0, "active\n")]);
    assert_eq!(
        systemd.withdraw("expiring").await,
        Err(Failure::Refused {
            manager: "systemd",
            reason: "it is still running".to_owned(),
        })
    );
    assert!(at.exists());
}

#[test]
fn a_command_started_every_minute_runs_once_a_start_and_only_its_timer_is_installed() {
    let hosted = every_minute(PathBuf::from("/r/expiring.log"));
    let unit = written(&hosted);
    assert!(unit.contains("Type=oneshot"));
    assert!(unit.contains("Restart=no"));
    assert!(!unit.contains("[Install]"));
    let timer = timed(&hosted);
    assert!(timer.contains("OnCalendar=minutely"));
    assert!(timer.contains("WantedBy=timers.target"));
    assert!(timer.contains("Description=lemonfiber: closes requests nobody ruled on"));
}

#[tokio::test]
async fn installing_one_started_every_minute_enables_and_starts_its_timer() {
    let dir = units("systemd-place-minutely");
    let (unit, timer) = both(&dir);
    let (systemd, runner) = over(&dir, started());
    assert_eq!(
        systemd.place(&every_minute(dir.join("expiring.log"))).await,
        Ok(Placed {
            definition: unit.clone(),
            started: true,
        })
    );
    assert!(runner.ran("lemonfiber-expiring.timer"));
    assert!(!runner.ran("lemonfiber-expiring.service"));
    assert!(unit.is_file() && timer.is_file());
}

#[tokio::test]
async fn a_timer_systemd_refused_leaves_neither_file_behind() {
    let dir = units("systemd-refused-minutely");
    let (unit, timer) = both(&dir);
    let (systemd, _) = over(&dir, vec![spoke(0, ""), spoke(1, ""), spoke(0, "")]);
    assert!(systemd
        .place(&every_minute(dir.join("expiring.log")))
        .await
        .is_err());
    assert!(!unit.exists() && !timer.exists());
}

#[tokio::test]
async fn one_started_every_minute_is_asked_about_through_its_timer() {
    let dir = units("systemd-standing-minutely");
    let (unit, timer) = both(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&unit, written(&every_minute(dir.join("expiring.log"))));
    let _ = std::fs::write(&timer, "[Timer]\n");
    let (systemd, runner) = over(&dir, vec![spoke(0, "active\n")]);
    assert_eq!(
        systemd.standing("expiring").await.map(|held| held.standing),
        Ok(Standing::Running)
    );
    assert!(runner.ran("lemonfiber-expiring.timer"));
}

#[tokio::test]
async fn taking_back_one_started_every_minute_takes_its_timer_too() {
    let dir = units("systemd-withdraw-minutely");
    let (unit, timer) = both(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(&unit, "[Unit]\n");
    let _ = std::fs::write(&timer, "[Timer]\n");
    let (systemd, runner) = over(
        &dir,
        vec![spoke(0, ""), spoke(3, "inactive\n"), spoke(0, "")],
    );
    assert_eq!(
        systemd.withdraw("expiring").await,
        Ok(vec![timer.clone(), unit.clone()])
    );
    assert!(runner.ran("lemonfiber-expiring.timer"));
    assert!(!unit.exists() && !timer.exists());
}

#[tokio::test]
async fn a_unit_that_cannot_be_written_is_refused_and_systemd_never_asked() {
    let dir = units("systemd-unwritable");
    let _ = std::fs::create_dir_all(dir.parent().unwrap_or(&dir));
    let _ = std::fs::write(&*dir, "");
    let (systemd, runner) = over(&dir, Vec::new());
    let placed = systemd
        .place(&a_command(PathBuf::from("/nowhere/expiring.log")))
        .await;
    let _ = std::fs::remove_file(&*dir);
    assert!(matches!(placed, Err(Failure::Unwritable { .. })));
    assert!(!runner.ran("systemctl"));
}

#[tokio::test]
async fn a_timer_that_cannot_be_written_takes_its_unit_back() {
    let dir = units("systemd-untimed");
    let (unit, timer) = both(&dir);
    let _ = std::fs::create_dir_all(&timer);
    let (systemd, runner) = over(&dir, Vec::new());
    assert!(matches!(
        systemd.place(&every_minute(dir.join("expiring.log"))).await,
        Err(Failure::Unwritable { .. })
    ));
    assert!(!unit.exists());
    assert!(!runner.ran("systemctl"));
}

#[cfg(unix)]
#[tokio::test]
async fn a_unit_or_timer_that_will_not_go_is_refused_as_unwritable() {
    use std::os::unix::fs::PermissionsExt as _;
    for minutely in [true, false] {
        let dir = units(&format!("systemd-kept-{minutely}"));
        let (unit, timer) = both(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(&unit, "[Unit]\n");
        if minutely {
            let _ = std::fs::write(&timer, "[Timer]\n");
        }
        let _ = std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o555));
        let (systemd, _) = over(&dir, vec![spoke(0, ""), spoke(3, "inactive\n")]);
        let withdrawn = systemd.withdraw("expiring").await;
        let _ = std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o755));
        assert!(
            matches!(withdrawn, Err(Failure::Unwritable { ref at, .. })
                if *at == if minutely { timer.clone() } else { unit.clone() }),
            "{withdrawn:?}"
        );
    }
}
