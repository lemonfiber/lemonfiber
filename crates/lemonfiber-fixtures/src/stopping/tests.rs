use super::*;
use crate::support::Scripted;

/// A process numbered `pid`.
fn process(pid: u32) -> Survivor {
    Survivor {
        pid,
        started: 7,
        name: "git".to_owned(),
    }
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
    assert_eq!(runner.remaining().await, [process(1), process(2)]);
    assert_eq!(
        runner.standing(&[process(2), process(3)]).await,
        [process(2)]
    );
    runner.all_ended();
    assert!(runner.remaining().await.is_empty());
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
    assert_eq!(runner.remaining().await, [process(4)]);
    assert_eq!(runner.standing(&[process(4)]).await, [process(4)]);
    assert!(runner.run(&["up".to_owned()]).await.is_err());
}
