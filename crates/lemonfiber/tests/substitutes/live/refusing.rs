//! A service that asks its caller to sign in on its health path too, installed from a plugin
//! written here: one a dashboard shows up all the same.

use std::path::Path;

use super::core::Core;
use super::{declared, step};

/// The id of the plugin and of its one service.
const REFUSING: &str = "refusing";

/// The port it is published on, which no service of the stack publishes.
const PORT: u16 = 39401;

/// What it runs, in the image of the dashboard the bundle installs: an answer of `401`, and
/// of what its proof reads, to whoever asks, but of `200` to the check that image runs of
/// itself, by which the engine tells it is healthy.
const ANSWERS: &str = "require('http').createServer((asked, answer) => { \
    answer.statusCode = asked.url === '/api/healthcheck' ? 200 : 401; \
    answer.end('Sign in first'); }).listen(3000)";

/// Install it into the stack of `core` from a tree written beneath `root`, on the image
/// `plugin` runs, and seed the stack again, which has the dashboard show it.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub(super) fn installed(core: &Core, root: &Path, plugin: &str) {
    let written = written(root, plugin);
    assert!(written.is_ok(), "{written:?}");
    if let Ok(tree) = written {
        step(
            &core.approved(&["plugin", "install", &tree.to_string_lossy()]),
            "a service refusing its caller",
        );
        step(&core.run(&["seed"], ""), "seed with it");
    }
}

/// Where its plugin was written.
///
/// # Errors
///
/// Why it could not be.
fn written(root: &Path, plugin: &str) -> Result<std::path::PathBuf, String> {
    let named = |field: &str| {
        declared(plugin, plugin, field)
            .and_then(|value| value.as_str().map(str::to_owned))
            .ok_or_else(|| format!("the bundle's {plugin} names no {field}"))
    };
    let (image, digest, tag) = (named("image")?, named("digest")?, named("tag")?);
    let tree = root.join(REFUSING);
    std::fs::create_dir_all(&tree).map_err(|why| why.to_string())?;
    let manifest = format!(
        r#"schema_version = 1

[plugin]
id          = "{REFUSING}"
name        = "Refusing"
version     = "1.0.0"
description = "Asks every caller to sign in"
without_it  = "Nobody is asked"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["full"]

[[service]]
id          = "{REFUSING}"
name        = "Refusing"
image       = "{image}"
digest      = "{digest}"
tag         = "{tag}"
port        = {PORT}
bind        = "loopback"
listens     = 3000
args        = ["node", "-e", "{ANSWERS}"]
health      = {{ kind = "http", path = "/", timeout_s = 60 }}
criticality = "optional"
config_path = "/config"

[[proof]]
id      = "{REFUSING}.refuses"
title   = "It asks every caller to sign in"
why     = "One that answered would show nothing of how a refusal is read"
request = {{ method = "GET", path = "/" }}
expect  = {{ status = 401, body_starts_with = "Sign in first" }}
"#
    );
    std::fs::write(tree.join("plugin.toml"), manifest).map_err(|why| why.to_string())?;
    Ok(tree)
}
