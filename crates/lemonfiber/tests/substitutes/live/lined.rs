//! The line in the place of the stack's media server, as this build writes it and the engine
//! runs it: held to the memory, the kernel's settings and the guard the core names, healthy,
//! and carrying what the guard asks to the server it leads to and to nobody else's.

use std::process::Command;
use std::time::Duration;

use serde_json::{json, Value};

use super::guarding::{docker, TOOLS};
use super::{anew, bridged, container, started, step, waited, NOTHING_FETCHED};

/// The variable that has this run.
pub const RUNS: &str = "LINE_STANDS";

/// The service whose place the line takes, and the guard before it.
const SERVED: &str = "jellyfin";
const GUARD: &str = "door";

/// The operator's own server: its container, and the port it is published on.
const THEIRS: &str = "lemonfiber-arm-theirs";
const PORT: u16 = 18_096;

/// What a server tells anybody of itself.
const ABOUT: &str = "/System/Info/Public";

/// The line's memory, in bytes.
const MEMORY: u64 = 160 * 1024 * 1024;

/// How long either server may take to answer.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5 * 60);

/// The operator's own server, gone with this.
struct Theirs;

impl Theirs {
    /// One of `image`, published at `at` alone.
    fn of(image: &str, at: &str) -> Result<Self, String> {
        let _ = docker(&["rm", "-fv", THEIRS]);
        let publishing = format!("{at}:{PORT}:8096");
        docker(&["run", "-d", "--name", THEIRS, "-p", &publishing, image]).map(|_| Self)
    }
}

impl Drop for Theirs {
    fn drop(&mut self) {
        let _ = docker(&["rm", "-fv", THEIRS]);
    }
}

/// The id the server at `url` tells itself apart by, asked from beside `service`.
fn id(service: &str, url: &str) -> Result<String, String> {
    let beside = format!("container:{service}");
    let url = format!("{url}{ABOUT}");
    let asked = [
        "run",
        "--rm",
        "--network",
        &beside,
        TOOLS,
        "wget",
        "-qO-",
        "-T",
        "10",
        &url,
    ];
    let said: Value = serde_json::from_str(&docker(&asked)?).map_err(|why| why.to_string())?;
    said.get("Id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("{url} names no id: {said}"))
}

/// What `docker inspect` says of `container`.
fn inspected(container: &str) -> Value {
    docker(&["inspect", container])
        .ok()
        .and_then(|said| serde_json::from_str::<Vec<Value>>(&said).ok())
        .and_then(|said| said.into_iter().next())
        .unwrap_or_default()
}

/// The last lines `container` wrote, on either of its streams.
fn logged(container: &str) -> String {
    let ran = Command::new("docker")
        .args(["logs", "--tail", "40", container])
        .output();
    ran.map_or_else(
        |why| why.to_string(),
        |ran| {
            let [out, err] = [ran.stdout, ran.stderr];
            String::from_utf8_lossy(&[out, err].concat()).into_owned()
        },
    )
}

/// Put the line in the place of the media server of a stack beneath `root`.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &std::path::Path) {
    let forms = ["library"];
    let Some(core) = started(root, &forms, NOTHING_FETCHED, &[]) else {
        return;
    };
    let (Some(household), line) = (bridged(), container(SERVED)) else {
        unreachable!("no address of this machine");
    };
    let before = inspected(&line);
    let image = before.pointer("/Config/Image").and_then(Value::as_str);
    let theirs = Theirs::of(image.unwrap_or_default(), &household);
    assert!(theirs.is_ok(), "{:?}", theirs.err());
    let guard = container(GUARD);
    let direct = "http://127.0.0.1:8096";
    let mut told = Err("never asked".to_owned());
    assert!(
        waited(ANSWERS_WITHIN, || {
            told = id(THEIRS, direct);
            told.is_ok()
        }),
        "{told:?}"
    );
    let named = format!("http://{SERVED}:8096");
    assert_ne!(id(&guard, &named), told, "the stack's own answers first");

    let address = format!("http://host.docker.internal:{PORT}");
    let mut record = anew::record();
    if let Some(fields) = record.as_object_mut() {
        let line = json!({
            "address": address, "port": 8096, "tls_port": 8920, "this_machine": [household],
        });
        fields.insert("line".to_owned(), line);
        fields.insert("account".to_owned(), Value::Null);
        fields.insert("starting_over".to_owned(), Value::Null);
    }
    anew::written(&core, &record);
    let up = core.approved_installs(&["up", "library"]);

    let healthy = waited(ANSWERS_WITHIN, || {
        inspected(&line).pointer("/State/Health/Status") == Some(&json!("healthy"))
    });
    let stands = inspected(&line);
    assert!(healthy, "{}\n{stands}\n{}", logged(&line), up.printed);
    step(&up, "up with the line");
    assert_eq!(stands.pointer("/Config/Cmd"), Some(&json!(["line"])));
    assert_eq!(stands.pointer("/HostConfig/Memory"), Some(&json!(MEMORY)));
    assert_eq!(
        stands.pointer("/HostConfig/Sysctls"),
        Some(&json!({
            "net.ipv4.tcp_rmem": "4096 131072 2097152",
            "net.ipv4.tcp_wmem": "4096 16384 2097152",
        }))
    );
    let handed = stands.pointer("/Config/Env").map(Value::to_string);
    assert!(handed.is_some_and(|env| env.contains("LINE_GUARD=")));
    println!("The line runs {:?}.", stands.pointer("/Config/Image"));

    assert_eq!(id(&guard, &named), told, "the guard is answered by theirs");
}
