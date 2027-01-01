use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use lemonfiber_contract::adapter::KEY_FILE;
use rustix::process::{Signal as Sent, getpid, kill_process};
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};

use super::{EMPTY_KEY, UNKEYED, health, run};
use crate::settings::Settings;
use crate::tests::{KEY, kit};
use crate::{Kit, serving};

/// Where the upstream these tests name answers.
const UPSTREAM: &str = "http://upstream:8080";

/// The upstream an adapter that cannot be built is told to reach.
const UNBUILDABLE: &str = "http://unbuildable:8080";

/// How long a test waits for a process to stop once it is told to.
const STOPS_WITHIN: Duration = Duration::from_secs(10);

/// How often a test tells a process to stop until it does.
const TOLD_EVERY: Duration = Duration::from_millis(20);

/// A directory of its own for `name`, holding `key` as the plugin's key where there is one.
fn configuration(name: &str, key: Option<&str>) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("adapter-kit-running-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    if let Some(key) = key {
        let _ = std::fs::write(dir.join(KEY_FILE), key);
    }
    dir
}

/// The settings of an adapter listening on `listen`, configured in `configuration`.
fn settings(listen: &str, configuration: &Path) -> Settings {
    Settings {
        listen: listen.to_owned(),
        configuration: configuration.to_path_buf(),
        ..Settings::reaching(UPSTREAM)
    }
}

/// What a process was told, kept to be read back.
#[derive(Clone, Default)]
struct Told(Arc<Mutex<Vec<String>>>);

impl Told {
    fn say(&self, said: &str) {
        if let Ok(mut told) = self.0.lock() {
            told.push(said.to_owned());
        }
    }

    fn all(&self) -> Vec<String> {
        self.0.lock().map(|told| told.clone()).unwrap_or_default()
    }
}

/// The kit every adapter in these tests is built as, unless it was told to reach
/// [`UNBUILDABLE`], where it is refused under the key it was handed.
async fn built(settings: Settings, key: String) -> Result<Kit, String> {
    if settings.upstream == UNBUILDABLE {
        return Err(format!("no kit under {key}"));
    }
    Ok(kit())
}

/// What `run` came to on `arguments`, and everything it said: the one way these tests
/// run it, so every line of it is measured as the one adapter they build.
async fn ran(arguments: &str) -> (ExitCode, Vec<String>) {
    let told = Told::default();
    let telling = told.clone();
    let ran = run(
        UPSTREAM,
        words(arguments),
        move |said: &str| telling.say(said),
        built,
    )
    .await;
    (ran, told.all())
}

/// A port on this machine nothing listens on.
async fn a_closed_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").await;
    listener
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .unwrap_or_default()
}

/// The kit, answering on a port of this machine until the test ends, and that port.
async fn answering() -> u16 {
    let mut port = 0;
    if let Ok(listener) = TcpListener::bind("127.0.0.1:0").await {
        port = listener
            .local_addr()
            .map(|address| address.port())
            .unwrap_or_default();
        tokio::spawn(serving(kit(), listener, std::future::pending()));
    }
    port
}

/// Whether the adapter listening on `listen`, configured in `configuration`, is healthy,
/// and why not where it is not.
async fn healthy(listen: &str, configuration: &Path) -> Result<(), String> {
    health(&settings(listen, configuration))
        .await
        .map_err(|why| why.to_string())
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

#[tokio::test]
async fn it_serves_nothing_without_a_key_a_kit_or_an_address() {
    let unkeyed = configuration("unkeyed", None);
    let empty = configuration("empty", Some("\n"));
    let keyed = configuration("keyed", Some(&format!("{KEY}\n")));
    let (exit, told) = ran(&format!(
        "--listen 127.0.0.1:0 --configuration {}",
        unkeyed.display()
    ))
    .await;
    assert_eq!(exit, ExitCode::FAILURE);
    assert!(
        told.len() == 1 && told.iter().all(|said| said.starts_with(UNKEYED)),
        "{told:?}"
    );
    let refused = ran(&format!(
        "--listen 127.0.0.1:0 --configuration {}",
        empty.display()
    ))
    .await;
    assert_eq!(refused, (ExitCode::FAILURE, vec![EMPTY_KEY.to_owned()]));
    let refused = ran(&format!(
        "--listen 127.0.0.1:0 --upstream {UNBUILDABLE} --configuration {}",
        keyed.display()
    ))
    .await;
    assert_eq!(
        refused,
        (ExitCode::FAILURE, vec![format!("no kit under {KEY}")])
    );
    let (exit, told) = ran(&format!(
        "--listen nowhere --configuration {}",
        keyed.display()
    ))
    .await;
    assert_eq!(exit, ExitCode::FAILURE);
    assert!(
        told.len() == 1
            && told
                .iter()
                .all(|said| said.starts_with("nowhere could not be listened on")),
        "{told:?}"
    );
}

#[tokio::test]
async fn health_is_the_adapter_answering_what_it_is_under_the_key() {
    let port = answering().await;
    let keyed = configuration("health", Some(KEY));
    assert_eq!(healthy(&format!("0.0.0.0:{port}"), &keyed).await, Ok(()));
    let another = configuration("health-another", Some("another-key"));
    assert_eq!(
        healthy(&format!("0.0.0.0:{port}"), &another).await,
        Err("it answered 401 Unauthorized".to_owned())
    );
}

#[tokio::test]
async fn health_fails_without_a_key_a_port_or_an_answer() {
    let unkeyed = configuration("health-unkeyed", None);
    let keyed = configuration("health-keyed", Some(KEY));
    let closed = a_closed_port().await;
    assert!(
        healthy("0.0.0.0:8080", &unkeyed)
            .await
            .is_err_and(|why| why.starts_with(UNKEYED))
    );
    assert_eq!(
        healthy("nowhere", &keyed).await,
        Err("nowhere names no port".to_owned())
    );
    assert!(
        healthy(&format!("0.0.0.0:{closed}"), &keyed)
            .await
            .is_err_and(|why| why.starts_with("nothing answered"))
    );
}

#[tokio::test]
async fn run_answers_health_and_says_why_it_failed() {
    let port = answering().await;
    let keyed = configuration("run-health", Some(KEY));
    let answered = ran(&format!(
        "health --listen 0.0.0.0:{port} --configuration {}",
        keyed.display()
    ))
    .await;
    assert_eq!(answered, (ExitCode::SUCCESS, Vec::new()));
    let (failed, told) = ran("--port 9").await;
    assert_eq!(failed, ExitCode::FAILURE);
    assert!(
        told.iter().any(|said| said.starts_with("--port")),
        "{told:?}"
    );
}

/// What `run` came to and said, serving until this process is sent `sent` again and again.
async fn ran_until(name: &str, sent: Sent) -> Option<(ExitCode, Vec<String>)> {
    let caught = (
        signal(SignalKind::terminate()),
        signal(SignalKind::interrupt()),
    );
    assert!(
        caught.0.is_ok() && caught.1.is_ok(),
        "the signals are caught"
    );
    let keyed = configuration(name, Some(KEY));
    let asked = format!("--listen 127.0.0.1:0 --configuration {}", keyed.display());
    let running = tokio::spawn(async move { ran(&asked).await });
    let stopping = async {
        while !running.is_finished() {
            let _ = kill_process(getpid(), sent);
            tokio::time::sleep(TOLD_EVERY).await;
        }
    };
    let stopped = tokio::time::timeout(STOPS_WITHIN, stopping).await.is_ok();
    if stopped { running.await.ok() } else { None }
}

#[tokio::test(flavor = "multi_thread")]
async fn run_serves_until_it_is_terminated() {
    assert_eq!(
        ran_until("run-terminated", Sent::TERM).await,
        Some((
            ExitCode::SUCCESS,
            vec!["answering on 127.0.0.1:0".to_owned()]
        ))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn run_serves_until_it_is_interrupted() {
    assert_eq!(
        ran_until("run-interrupted", Sent::INT).await,
        Some((
            ExitCode::SUCCESS,
            vec!["answering on 127.0.0.1:0".to_owned()]
        ))
    );
}
