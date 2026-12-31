use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::{begun, ending, every, locks, making, over, subcommand, Working};
use crate::app::Ctx;
use crate::config::held::Hold;
use crate::config::Settings;
use crate::ports::process::{Failure, Output, Progress, Runner};
use crate::stack::compose::Action;
use crate::test_support::{a_context, spoke};
use lemonfiber_fixtures::scratch::Scratch;

/// A machine whose settings file is `env`.
fn configured(env: &Path) -> Ctx {
    a_context()
        .settings(Settings {
            env_file: Some(env.to_path_buf()),
            ..Settings::default()
        })
        .build()
}

/// What the commands running beside `env` are doing now.
fn doing(env: &Path) -> Working {
    Working::now(&configured(env))
}

/// What a command making containers is doing.
fn made() -> Working {
    Working {
        making: true,
        ..Working::default()
    }
}

/// What a command ending the containers of `services` is doing.
fn ended(services: &[&str]) -> Working {
    Working {
        ending: services.iter().map(|one| (*one).to_owned()).collect(),
        ..Working::default()
    }
}

/// A runner writing down what the commands beside `env` were doing while each one ran.
struct Looking {
    env: PathBuf,
    seen: Mutex<Vec<Working>>,
}

impl Looking {
    fn beside(env: &Path) -> Arc<Self> {
        Arc::new(Self {
            env: env.to_path_buf(),
            seen: Mutex::default(),
        })
    }

    fn found(&self) -> Vec<Working> {
        self.seen
            .lock()
            .map(|seen| seen.clone())
            .unwrap_or_default()
    }
}

#[async_trait]
impl Runner for Looking {
    async fn run(&self, _argv: &[String]) -> Result<Output, Failure> {
        if let Ok(mut seen) = self.seen.lock() {
            seen.push(doing(&self.env));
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

#[test]
fn a_command_that_makes_containers_and_one_that_ends_them_hold_different_locks() {
    let env = Path::new("/config/.env");
    let two = vec![ending(env, "a"), ending(env, "b")];
    let every = vec![every(env)];
    let making = vec![making(env)];
    for (command, held) in [
        ("up --detach", &making),
        ("up --detach -- a b", &making),
        ("create", &making),
        ("stop", &every),
        ("down", &every),
        ("restart -- a b", &two),
        ("rm --force --stop -- a b", &two),
        ("stop -- a b", &two),
        ("pull -- a", &Vec::new()),
        ("run --rm -- a", &Vec::new()),
        ("config", &Vec::new()),
    ] {
        let argv = argv(&format!("docker compose --profile media {command}"));
        assert_eq!(&locks(env, &argv), held, "{command}");
    }
}

#[tokio::test]
async fn a_command_is_known_to_run_while_it_does_and_not_after() {
    let scratch = Scratch::new("at-work");
    let env = scratch.path().join(".env");
    let looking = Looking::beside(&env);
    let runner = over(looking.clone(), Some(&env));
    let whole = Working {
        every: true,
        ..Working::default()
    };
    let commands = [
        ("up", made()),
        ("stop", whole),
        ("restart -- a b", ended(&["a", "b"])),
        ("pull", Working::default()),
    ];
    for (command, _) in &commands {
        let ran = runner
            .run(&argv(&format!("docker compose {command}")))
            .await;
        assert!(ran.is_ok(), "{command}");
        assert_eq!(doing(&env), Working::default(), "{command}");
    }
    let set = runner.run_with(&argv("docker compose up"), &[]).await;
    assert!(set.is_ok());

    let mut wanted: Vec<Working> = commands.into_iter().map(|(_, doing)| doing).collect();
    wanted.push(made());
    assert_eq!(looking.found(), wanted);
}

#[test]
fn two_commands_hold_one_lock_at_once_and_it_stands_until_the_last_ends() {
    let scratch = Scratch::new("at-work-twice");
    let env = scratch.path().join(".env");
    let first = Hold::shared(&making(&env));
    let second = Hold::shared(&making(&env));
    assert!(first.is_some() && second.is_some());
    drop(first);
    assert_eq!(doing(&env), made());
    drop(second);
    assert_eq!(doing(&env), Working::default());
}

#[test]
fn what_ran_when_a_listing_began_or_ended_counts_for_it() {
    let scratch = Scratch::new("at-work-listing");
    let env = scratch.path().join(".env");
    let ctx = configured(&env);
    let before = Hold::shared(&ending(&env, "a"));
    assert!(before.is_some());
    let then = Working::now(&ctx);
    drop(before);
    let after = [ending(&env, "b"), making(&env), every(&env)].map(|at| Hold::shared(&at));
    assert!(after.iter().all(Option::is_some));
    assert_eq!(
        then.or_now(&ctx),
        Working {
            making: true,
            every: true,
            ..ended(&["a", "b"])
        }
    );
}

#[test]
fn only_a_stop_holds_the_lock_of_each_service_it_addresses() {
    let scratch = Scratch::new("at-work-begun");
    let env = scratch.path().join(".env");
    let ctx = configured(&env);
    let two = ["a".to_owned(), "b".to_owned()];
    let held = begun(&ctx, &Action::Stop(Vec::new()), &two);
    assert_eq!(doing(&env), ended(&["a", "b"]));
    drop(held);
    for other in [Action::Up, Action::Restart(two.to_vec())] {
        assert!(begun(&ctx, &other, &two).is_empty(), "{other:?}");
    }
    let unconfigured = a_context().build();
    assert!(begun(&unconfigured, &Action::Stop(Vec::new()), &two).is_empty());
    assert_eq!(Working::now(&unconfigured), Working::default());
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
    assert_eq!(doing(&env), made());

    drop(sender);
    assert_eq!(said.recv().await, None);
    assert_eq!(doing(&env), Working::default());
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
    assert_eq!(doing(&env), Working::default());

    let (_sender, receiver) = tokio::sync::mpsc::channel(1);
    let runner = over(Arc::new(Paced(Mutex::new(Some(receiver)))), Some(&env));
    assert!(runner.stream(&argv("docker compose pull")).await.is_ok());
    assert_eq!(doing(&env), Working::default());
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
    assert_eq!(looking.found(), [Working::default(), Working::default()]);
    assert!(!scratch.path().join("gone").exists());
}
