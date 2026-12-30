use super::{Diagnose, Failure, Output};

#[test]
fn only_a_zero_exit_counts_as_success() {
    let ok = Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    };
    assert!(ok.succeeded());

    let failed = Output {
        status: Some(1),
        ..ok.clone()
    };
    assert!(!failed.succeeded());

    let signalled = Output { status: None, ..ok };
    assert!(!signalled.succeeded());
}

#[test]
fn a_missing_program_sends_the_operator_somewhere_to_install_it() {
    let problem = Failure::NotFound {
        program: "docker".to_owned(),
    }
    .problem();
    assert!(problem.summary.contains("docker"));
    assert!(!problem.remedies.is_empty());
}

#[test]
fn an_unusable_program_keeps_the_system_s_own_words_as_detail() {
    let problem = Failure::Unusable {
        program: "docker".to_owned(),
        reason: "permission denied".to_owned(),
    }
    .problem();
    assert_eq!(problem.detail.as_deref(), Some("permission denied"));
    assert!(!problem.remedies.is_empty());
}

#[test]
fn every_failure_says_which_program_it_meant() {
    let failures = [
        Failure::NotFound {
            program: "docker".to_owned(),
        },
        Failure::Unusable {
            program: "docker".to_owned(),
            reason: "denied".to_owned(),
        },
    ];
    for failure in &failures {
        assert!(failure.to_string().contains("docker"));
        assert!(!failure.problem().remedies.is_empty());
    }
}

/// A stand-in that starts no process answers a run with variables as it answers any
/// run.
#[tokio::test]
async fn a_run_with_variables_is_a_run_where_nothing_overrides_it() {
    struct Echo;

    #[async_trait::async_trait]
    impl super::Runner for Echo {
        async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
            Ok(Output {
                status: Some(0),
                stdout: argv.join(" "),
                stderr: String::new(),
            })
        }
    }

    let ran = super::Runner::run_with(
        &Echo,
        &["git".to_owned(), "status".to_owned()],
        &[("GIT_TERMINAL_PROMPT".to_owned(), "0".to_owned())],
    )
    .await
    .map(|output| output.stdout);
    assert_eq!(ran.ok().as_deref(), Some("git status"));
}

/// A runner that only runs has no way of its own to start something apart, and stops nothing
/// that could still run.
#[tokio::test]
async fn a_runner_that_only_runs_leaves_nothing_running() {
    struct Bare;

    #[async_trait::async_trait]
    impl super::Runner for Bare {
        async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
            Ok(Output {
                status: Some(0),
                stdout: argv.join(" "),
                stderr: String::new(),
            })
        }
    }

    let argv = ["open".to_owned(), "it".to_owned()];
    let apart = super::Runner::run_apart(&Bare, &argv).await;
    assert_eq!(
        apart.ok().map(|output| output.stdout).as_deref(),
        Some("open it")
    );
    let one = super::Survivor {
        pid: 1,
        started: 1,
        name: "one".to_owned(),
        booted: 0,
    };
    let stopped = super::Stopped::default();
    assert!(super::Runner::under(&Bare, &stopped).is_none());
    assert!(stopped.left().is_empty());
    stopped.clone().note(vec![one.clone()]);
    assert_eq!(stopped.left(), std::slice::from_ref(&one));
    assert!(super::Runner::standing(&Bare, &[one]).await.is_empty());
}

#[test]
fn what_a_program_emits_is_named_and_not_read_where_it_is_written_down() {
    let (_sender, receiver) = tokio::sync::mpsc::channel(1);
    assert_eq!(format!("{:?}", super::Emitted::of(receiver)), "Emitted");
}
