use super::*;

/// A call no key names, where nothing was said for everything else, finds no program.
#[tokio::test]
async fn a_call_no_key_names_and_nothing_else_answers_finds_no_program() {
    let runner = Keyed::by_command(vec![("docker compose up", Ok(spoke("")))], None);

    let ran = runner.run(&["podman".to_owned(), "ps".to_owned()]).await;

    assert!(matches!(ran, Err(Failure::NotFound { program }) if program == "podman"));
    assert!(runner.ran("podman"));
}

/// What is sent arrives on the first command streamed, and nothing else is a program.
#[tokio::test]
async fn a_paced_command_streams_once_what_the_test_sends() {
    let (sender, said) = tokio::sync::mpsc::channel(1);
    let runner = Paced::streaming(said);
    let up = ["docker".to_owned()];
    assert!(sender.send(Progress::Ended(Some(3))).await.is_ok());

    let Ok(mut streamed) = runner.stream(&up).await else {
        unreachable!("the first stream was not opened");
    };
    assert_eq!(streamed.recv().await, Some(Progress::Ended(Some(3))));

    let missing = |failure: Option<Failure>| matches!(failure, Some(Failure::NotFound { program }) if program == "docker");
    assert!(missing(runner.stream(&up).await.err()));
    assert!(missing(runner.run(&up).await.err()));
}
