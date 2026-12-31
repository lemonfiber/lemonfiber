use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{lock, over, subcommand};
use crate::config::held::shared_elsewhere;
use crate::ports::process::{Failure, Output, Progress, Runner};
use crate::test_support::spoke;
use lemonfiber_fixtures::scratch::Scratch;

/// A runner writing down whether the lock beside `env` was held while each command ran.
struct Looking {
    env: std::path::PathBuf,
    held: Mutex<Vec<bool>>,
}

impl Looking {
    fn beside(env: &Path) -> Arc<Self> {
        Arc::new(Self {
            env: env.to_path_buf(),
            held: Mutex::default(),
        })
    }

    fn found(&self) -> Vec<bool> {
        self.held
            .lock()
            .map(|held| held.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl Runner for Looking {
    async fn run(&self, _argv: &[String]) -> Result<Output, Failure> {
        if let Ok(mut held) = self.held.lock() {
            held.push(shared_elsewhere(&lock(&self.env)));
        }
        Ok(spoke("said"))
    }
}

fn argv(words: &str) -> Vec<String> {
    words.split(' ').map(str::to_owned).collect()
}

#[test]
fn the_subcommand_is_what_follows_the_options_and_their_values() {
    let up = argv("docker --context far compose --project-name stop --profile rm up --detach");
    assert_eq!(subcommand(&up), Some("up"));
    for none in ["docker ps", "docker compose", "docker compose --profile"] {
        assert_eq!(subcommand(&argv(none)), None, "{none}");
    }
}

#[tokio::test]
async fn the_lock_is_held_while_a_command_changes_what_runs_and_not_after_or_for_another() {
    let scratch = Scratch::new("at-work");
    let env = scratch.path().join(".env");
    let looking = Looking::beside(&env);
    let runner = over(looking.clone(), Some(&env));

    for command in ["up", "down", "stop", "rm", "create", "restart"] {
        let ran = runner
            .run(&argv(&format!("docker compose {command}")))
            .await;
        assert!(ran.is_ok(), "{command}");
        assert!(!shared_elsewhere(&lock(&env)), "{command}");
    }
    assert_eq!(looking.found(), [true; 6]);

    for command in ["pull", "config", "run", "ps"] {
        let ran = runner
            .run(&argv(&format!("docker compose {command}")))
            .await;
        assert!(ran.is_ok(), "{command}");
    }
    assert_eq!(looking.found().get(6..), Some([false; 4].as_slice()));

    let set = runner.run_with(&argv("docker compose up"), &[]).await;
    assert!(set.is_ok());
    assert_eq!(looking.found().last(), Some(&true));
}

#[tokio::test]
async fn two_commands_at_once_both_run_and_the_lock_stands_until_the_last_ends() {
    let scratch = Scratch::new("at-work-twice");
    let at = lock(&scratch.path().join(".env"));
    let first = crate::config::held::Hold::shared(&at);
    let second = crate::config::held::Hold::shared(&at);
    assert!(first.is_some() && second.is_some());
    drop(first);
    assert!(shared_elsewhere(&at));
    drop(second);
    assert!(!shared_elsewhere(&at));
}

/// A runner whose streamed command ends when the test lets it.
struct Paced(Mutex<Option<tokio::sync::mpsc::Receiver<Progress>>>);

#[async_trait]
impl Runner for Paced {
    async fn run(&self, _argv: &[String]) -> Result<Output, Failure> {
        Ok(spoke(""))
    }

    async fn stream(
        &self,
        argv: &[String],
    ) -> Result<tokio::sync::mpsc::Receiver<Progress>, Failure> {
        self.0
            .lock()
            .ok()
            .and_then(|mut held| held.take())
            .ok_or_else(|| Failure::NotFound {
                program: argv.join(" "),
            })
    }
}

#[tokio::test]
async fn a_streamed_command_holds_the_lock_until_its_stream_ends() {
    let scratch = Scratch::new("at-work-streamed");
    let env = scratch.path().join(".env");
    let (sender, receiver) = tokio::sync::mpsc::channel(1);
    let runner = over(Arc::new(Paced(Mutex::new(Some(receiver)))), Some(&env));

    let up = argv("docker compose up");
    let Ok(mut said) = runner.stream(&up).await else {
        unreachable!("the stream was not opened");
    };
    let line = Progress::Line("created".to_owned());
    assert!(sender.send(line.clone()).await.is_ok());
    assert_eq!(said.recv().await, Some(line));
    assert!(shared_elsewhere(&lock(&env)));

    drop(sender);
    assert_eq!(said.recv().await, None);
    assert!(!shared_elsewhere(&lock(&env)));
    assert!(runner.stream(&up).await.is_err());
}

#[tokio::test]
async fn a_stream_nobody_reads_any_more_lets_go_and_one_changing_nothing_never_holds() {
    let scratch = Scratch::new("at-work-unread");
    let env = scratch.path().join(".env");
    let (sender, receiver) = tokio::sync::mpsc::channel(1);
    let runner = over(Arc::new(Paced(Mutex::new(Some(receiver)))), Some(&env));
    let said = runner.stream(&argv("docker compose up")).await;
    assert!(said.is_ok());
    drop(said);
    assert!(sender.send(Progress::Ended(Some(0))).await.is_ok());
    sender.closed().await;
    assert!(!shared_elsewhere(&lock(&env)));

    let (_sender, receiver) = tokio::sync::mpsc::channel(1);
    let runner = over(Arc::new(Paced(Mutex::new(Some(receiver)))), Some(&env));
    assert!(runner.stream(&argv("docker compose pull")).await.is_ok());
    assert!(!shared_elsewhere(&lock(&env)));
}

#[tokio::test]
async fn nothing_is_made_where_there_is_no_configuration() {
    let scratch = Scratch::new("at-work-unconfigured");
    let env = scratch.path().join("gone").join(".env");
    let looking = Looking::beside(&env);
    for runner in [
        over(looking.clone(), Some(&env)),
        over(looking.clone(), None),
    ] {
        assert!(runner.run(&argv("docker compose up")).await.is_ok());
    }
    assert_eq!(looking.found(), [false, false]);
    assert!(!scratch.path().join("gone").exists());
}
