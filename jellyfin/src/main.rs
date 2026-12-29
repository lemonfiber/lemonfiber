//! The adapter's process: read the plugin's key, then answer the core until stopped.

use std::process::ExitCode;
use std::sync::Arc;

use jellyfin_adapter::adapter::ADDRESS;
use jellyfin_adapter::credential::Upstream;
use jellyfin_adapter::jellyfin::Jellyfin;
use lemonfiber_adapter_kit::settings::{asked, Asked, Settings};
use lemonfiber_adapter_kit::web::Web;
use lemonfiber_contract::adapter::about_path;

#[tokio::main]
async fn main() -> ExitCode {
    let outcome = match asked(std::env::args().skip(1), ADDRESS) {
        Ok(Asked::Serve(settings)) => serve(&settings).await,
        Ok(Asked::Health(settings)) => health(&settings).await,
        Err(why) => Err(why),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("jellyfin-adapter: {why}");
            ExitCode::FAILURE
        }
    }
}

async fn serve(settings: &Settings) -> Result<(), String> {
    let key = lemonfiber_adapter_kit::key_in(&settings.configuration)
        .map_err(|why| format!("the plugin's key could not be read: {why}"))?;
    if key.is_empty() {
        return Err("the plugin's key is empty".to_owned());
    }
    let web = Web::new().map_err(|why| format!("no HTTP client could be made: {why}"))?;
    let jellyfin = Jellyfin::new(
        Arc::new(web),
        settings.upstream.clone(),
        Arc::new(Upstream::in_directory(&settings.configuration)),
    )
    .trying_beneath(&settings.configuration)
    .inviting_beneath(&settings.configuration);
    let jellyfin = Arc::new(jellyfin);
    tokio::spawn(Arc::clone(&jellyfin).settling());
    tokio::spawn(Arc::clone(&jellyfin).putting_right(Arc::new(Logged)));
    let listener = tokio::net::TcpListener::bind(&settings.listen)
        .await
        .map_err(|why| format!("{} could not be listened on: {why}", settings.listen))?;
    eprintln!("jellyfin-adapter: answering on {}", settings.listen);
    lemonfiber_adapter_kit::serving(
        jellyfin_adapter::adapter::recounting_kit(
            key,
            jellyfin,
            &settings.configuration,
            Arc::new(Logged),
        ),
        listener,
        stopped(),
    )
    .await
    .map_err(|why| format!("serving stopped: {why}"))
}

async fn health(settings: &Settings) -> Result<(), String> {
    let key = lemonfiber_adapter_kit::key_in(&settings.configuration)
        .map_err(|why| format!("the plugin's key could not be read: {why}"))?;
    let port = settings
        .listen
        .rsplit_once(':')
        .map(|(_, port)| port)
        .ok_or_else(|| format!("{} names no port", settings.listen))?;
    let answer = lemonfiber_adapter_kit::web::client_builder()
        .build()
        .map_err(|why| format!("no client could be built: {why}"))?
        .get(format!("http://127.0.0.1:{port}{}", about_path()))
        .bearer_auth(key)
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
        .map_err(|why| format!("nothing answered: {why}"))?;
    if answer.status().is_success() {
        Ok(())
    } else {
        Err(format!("it answered {}", answer.status()))
    }
}

struct Logged;

#[async_trait::async_trait]
impl lemonfiber_ports::narration::Narrator for Logged {
    async fn say(&self, said: &str) {
        eprintln!("jellyfin-adapter: {said}");
    }
}

async fn stopped() {
    let interrupted = tokio::signal::ctrl_c();
    match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(mut terminated) => {
            tokio::select! {
                _ = interrupted => {}
                _ = terminated.recv() => {}
            }
        }
        Err(_) => {
            let _ = interrupted.await;
        }
    }
}
