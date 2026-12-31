use super::*;
use crate::support::Scripted;

/// A process numbered `pid`.
fn process(pid: u32) -> Survivor {
    Survivor {
        pid,
        started: 7,
        name: "git".to_owned(),
        booted: 0,
    }
}

/// What `runner` leaves of an operation it is handed to now.
fn left_under(runner: &dyn Runner) -> Vec<Survivor> {
    let stopped = Stopped::default();
    let _same = runner.under(&stopped);
    stopped.left()
}

/// Everything `runner` hands over of a command of one `word`.
async fn heard(runner: &Passing, word: &str) -> Vec<Progress> {
    let mut heard = Vec::new();
    if let Ok(mut emitted) = runner.stream(&[word.to_owned()]).await {
        while let Some(one) = emitted.recv().await {
            heard.push(one);
        }
    }
    heard
}

#[tokio::test]
async fn what_could_not_be_ended_runs_until_it_is_said_to_have_ended() {
    let runner = Leaving::these(&[process(1), process(2)]);
    assert!(runner.run(&[]).await.is_err());
    assert_eq!(left_under(&runner), [process(1), process(2)]);
    assert!(left_under(&runner).is_empty(), "the next one started none");
    assert_eq!(
        runner.standing(&[process(2), process(3)]).await,
        [process(2)]
    );
    runner.all_ended();
    assert!(runner.standing(&[process(1)]).await.is_empty());
}

#[tokio::test]
async fn only_a_command_holding_the_word_is_run_and_only_as_it_is_asked_to_be() {
    let mut runner = Passing {
        word: "up",
        program: vec!["sh".to_owned()],
        streamed: true,
        over: Arc::new(Scripted(Ok(spoke("said")))),
    };
    let up = ["up".to_owned()];
    let said = runner.run(&up).await.map(|output| output.stdout);
    assert_eq!(said.ok().as_deref(), Some("said"));
    let other = runner.run(&["ps".to_owned()]).await;
    assert_eq!(other.ok(), Some(spoke("")));

    let whole = [Progress::Line("said".to_owned()), Progress::Ended(Some(0))];
    assert_eq!(heard(&runner, "up").await, whole);
    assert_eq!(heard(&runner, "ps").await, [Progress::Ended(Some(0))]);
    runner.streamed = false;
    assert_eq!(heard(&runner, "up").await, [Progress::Ended(Some(0))]);
}

#[tokio::test]
async fn what_may_still_run_is_what_the_runner_it_stands_before_says() {
    let runner = Passing {
        word: "up",
        program: Vec::new(),
        streamed: false,
        over: Arc::new(Leaving::these(&[process(4)])),
    };
    assert_eq!(left_under(&runner), [process(4)]);
    assert_eq!(runner.standing(&[process(4)]).await, [process(4)]);
    assert!(runner.run(&["up".to_owned()]).await.is_err());
}

#[tokio::test]
async fn an_operation_is_handed_the_same_runner_over_one_of_its_own() {
    let over: Arc<dyn Runner> = Arc::new(Passing {
        word: "up",
        program: Vec::new(),
        streamed: false,
        over: Arc::new(Leaving::these(&[])),
    });
    let handed = Passing {
        word: "up",
        program: vec!["up".to_owned()],
        streamed: true,
        over,
    }
    .under(&Stopped::default());
    assert!(
        handed.is_none(),
        "a runner that has none of its own is itself"
    );
}

#[tokio::test]
async fn only_what_is_never_stopped_is_run_by_one_that_runs_nothing_else() {
    assert!(Apart.run(&[]).await.is_err());
    assert!(Apart.run_apart(&[]).await.is_ok());
}

#[tokio::test]
async fn what_a_run_that_is_gone_left_is_found_and_runs_until_it_is_said_to_have_ended() {
    let traced = Traced {
        running: vec![process(1)],
        every: true,
    };
    let runner = Leaving::tracing(traced.clone());
    assert_eq!(runner.started_by(7, 0).await, traced);
    assert!(left_under(&runner).is_empty());
    assert_eq!(runner.standing(&traced.running).await, traced.running);
    assert_eq!(Apart.started_by(7, 0).await, Traced::default());
}
