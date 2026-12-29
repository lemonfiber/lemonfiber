//! An adapter's process: what it was started to do, done until it is stopped.
//!
//! Started to serve, it reads the plugin's key, builds its kit, listens, and answers the
//! core until it is sent `SIGTERM` or interrupted. Started as `health`, it asks the adapter
//! on this machine what it is, under the same key, as its container's health check.

use std::future::Future;
use std::process::ExitCode;
use std::time::Duration;

use futures_util::future::OptionFuture;
use lemonfiber_contract::adapter::about_path;
use tokio::signal::unix::{signal, Signal, SignalKind};

use crate::settings::{asked, Asked, Settings};
use crate::{bound, key_in, serving, web, Kit};

/// How long the health check waits for the adapter to say what it is.
const HEALTH_WITHIN: Duration = Duration::from_secs(3);

/// Said where the plugin's key cannot be read, as it cannot by the image's own user.
pub const UNKEYED: &str = "the plugin's key could not be read";

/// Why an adapter did not do what it was started to do.
type Failed = Box<dyn std::error::Error + Send + Sync>;

/// Said where the core wrote an empty key.
const EMPTY_KEY: &str = "the plugin's key is empty";

/// Do what `arguments`, the process's own name left off, ask of an adapter whose upstream
/// answers at `upstream` unless they say otherwise, telling `said` where it answers and why
/// it stopped. To serve, it builds its kit with `build`, from its settings and the
/// plugin's key.
pub async fn run<Building, Built>(
    upstream: &str,
    arguments: impl IntoIterator<Item = String>,
    said: impl Fn(&str),
    build: Building,
) -> ExitCode
where
    Building: FnOnce(Settings, String) -> Built,
    Built: Future<Output = Result<Kit, String>>,
{
    let outcome = match asked(arguments, upstream) {
        Ok(Asked::Serve(settings)) => serve(settings, &said, build, stopped()).await,
        Ok(Asked::Health(settings)) => health(&settings).await,
        Err(why) => Err(Failed::from(why)),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            said(&why.to_string());
            ExitCode::FAILURE
        }
    }
}

/// Answer the core as `settings` say, with the kit `build` makes, until `stopped`
/// completes.
async fn serve<Building, Built>(
    settings: Settings,
    said: &impl Fn(&str),
    build: Building,
    stopped: impl Future<Output = ()> + Send + 'static,
) -> Result<(), Failed>
where
    Building: FnOnce(Settings, String) -> Built,
    Built: Future<Output = Result<Kit, String>>,
{
    let key = key_in(&settings.configuration).map_err(|why| format!("{UNKEYED}: {why}"))?;
    if key.is_empty() {
        return Err(EMPTY_KEY.into());
    }
    let listen = settings.listen.clone();
    let kit = build(settings, key).await?;
    let listener = bound(&listen)
        .await
        .map_err(|why| format!("{listen} could not be listened on: {why}"))?;
    said(&format!("answering on {listen}"));
    Ok(serving(kit, listener, stopped).await?)
}

/// Whether the adapter listening where `settings` say answers what it is under the
/// plugin's key.
async fn health(settings: &Settings) -> Result<(), Failed> {
    let key = key_in(&settings.configuration).map_err(|why| format!("{UNKEYED}: {why}"))?;
    let (_, port) = settings
        .listen
        .rsplit_once(':')
        .ok_or_else(|| format!("{} names no port", settings.listen))?;
    let answer = web::client_builder()
        .build()?
        .get(format!("http://127.0.0.1:{port}{}", about_path()))
        .bearer_auth(key)
        .timeout(HEALTH_WITHIN)
        .send()
        .await
        .map_err(|why| format!("nothing answered: {why}"))?;
    if answer.status().is_success() {
        Ok(())
    } else {
        Err(format!("it answered {}", answer.status()).into())
    }
}

/// Complete once the process is sent `SIGTERM` or interrupted.
async fn stopped() {
    let mut terminated = signal(SignalKind::terminate()).ok();
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        Some(_) = OptionFuture::from(terminated.as_mut().map(Signal::recv)) => {}
    }
}

#[cfg(test)]
mod tests;
