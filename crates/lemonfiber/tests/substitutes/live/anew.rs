//! The request service started over by this build and wired again by its own seed, against
//! the real one: a member's request is in it, lemonfiber empties it as it does once a media
//! server of the operator's own let it in, and the seed that follows sets it up again with
//! the stack's own media server, under the key it had.

use serde_json::{json, Value};

use super::core::{strings_under, Core};
use super::{http, member_asked, published, started, step, waited, Asked, GRAB_WITHIN, USENET};

/// The variable that has this run.
pub const RUNS: &str = "REQUESTS_ANEW";

/// The request service, by its plugin and its service alike.
const REQUESTS: &str = "seerr";

/// The service whose place a connected media server takes.
const SERVED: &str = "jellyfin";

/// The credential the request service's key is held under.
const KEY: &str = "seerr:upstream-key";

/// What the request service answers at `path`, asked with `key`.
fn read(port: u16, key: &str, path: &str) -> Result<Value, String> {
    let answer = http::call("GET", port, path, key, None)?;
    if answer.status != 200 {
        return Err(format!("{path}: {} {}", answer.status, answer.body));
    }
    serde_json::from_str(&answer.body).map_err(|why| format!("{path}: {why}"))
}

/// How many `path` lists, by the total the request service answers beside its page.
fn total(port: u16, key: &str, path: &str) -> Result<u64, String> {
    let page = read(port, key, path)?;
    page.pointer("/pageInfo/results")
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("{path} answers no total: {page}"))
}

/// The record of a connected media server that let lemonfiber in, for which the request
/// service was agreed to start over.
pub(super) fn record() -> Value {
    let address = "http://192.0.2.1:8096";
    json!({
        "service": SERVED, "mark": "a1b2c3", "address": address,
        "server": {"id": "0123456789abcdef0123456789abcdef", "name": "Living room", "version": "10.11.11"},
        "account": {"name": "lemonfiber-a1b2c3", "id": "fedcba9876543210fedcba9876543210"},
        "line": {"address": address, "port": 8096, "tls_port": 8920},
        "starting_over": {"service": REQUESTS, "name": "Seerr", "plugin": REQUESTS},
    })
}

/// Start the request service of a stack beneath `root` over once `asked` was asked for, and
/// hold it to what lemonfiber's own seed makes of it.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &std::path::Path, asked: &Asked) {
    let Some(core) = started(root, asked.forms, USENET.protocol, &[]) else {
        return;
    };
    let revealed = core.run(&["credentials", "--reveal", KEY, "--confirm"], "");
    step(&revealed, "the request service's key");
    let key = strings_under(&revealed.said, "value").into_iter().next();
    let (Some(key), Some(port)) = (key, published(REQUESTS, REQUESTS)) else {
        unreachable!("the request service has no key or no port");
    };
    member_asked(&core, asked);
    let requests = "/api/v1/request?take=1";
    let before = total(port, &key, requests);
    assert!(before.as_ref().is_ok_and(|total| *total > 0), "{before:?}");

    emptied(&core, root);
    let fresh = waited(GRAB_WITHIN, || {
        read(port, &key, "/api/v1/settings/public")
            .is_ok_and(|public| public.get("initialized") == Some(&Value::Bool(false)))
    });
    assert!(
        fresh,
        "the request service does not stand as at its first start"
    );

    disconnected(&core, asked.forms);
    let public = read(port, &key, "/api/v1/settings/public");
    assert!(
        public
            .as_ref()
            .is_ok_and(|public| public.get("initialized") == Some(&Value::Bool(true))),
        "{public:?}"
    );
    assert_eq!(total(port, &key, requests), Ok(0), "what was asked is gone");
    let curators = read(port, &key, "/api/v1/settings/radarr");
    assert!(
        curators
            .as_ref()
            .is_ok_and(|one| one.as_array().is_some_and(|one| !one.is_empty())),
        "{curators:?}"
    );

    member_asked(&core, asked);
    let after = total(port, &key, requests);
    assert!(after.as_ref().is_ok_and(|total| *total > 0), "{after:?}");
}

/// Have the seed empty the request service: the media server it would then go on with is at an
/// address nobody has, so what the seed comes to after that is not held to anything.
fn emptied(core: &Core, root: &std::path::Path) {
    written(core, &record());
    let seeded = core.run(&["seed"], "");
    let backups = core.paths().backups();
    let kept = std::fs::read_dir(&backups).map_or(0, |kept| {
        kept.flatten()
            .filter(|one| one.file_name().to_string_lossy().contains(REQUESTS))
            .count()
    });
    assert!(
        kept > 0,
        "no backup of it at {} beneath {}:\n{}",
        backups.display(),
        root.display(),
        seeded.printed
    );
}

/// The stack back with its own media server, brought up with `forms` and seeded.
fn disconnected(core: &Core, forms: &[&str]) {
    written(core, &Value::Null);
    let mut up = vec!["up"];
    up.extend(forms);
    step(
        &core.approved_installs(&up),
        "up with the stack's own media server",
    );
    step(
        &core.run(&["seed"], ""),
        "the seed of the emptied request service",
    );
}

/// `record` written where the record of the connection is kept.
pub(super) fn written(core: &Core, record: &Value) {
    let at = core.paths().env_file().with_file_name("connected.json");
    let written = std::fs::write(&at, record.to_string());
    assert!(written.is_ok(), "{}: {written:?}", at.display());
}
