//! What a run started before setup answers once setup was walked through it.
//!
//! One router over one run, as a browser on a fresh machine has it: the run was started
//! with nothing set up, setup is walked and applied through it, and the same run then
//! answers from what setup wrote.

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{header, Request};
use axum::Router;
use lemonfiber_api::events::live::Live;
use lemonfiber_api::events::Streaming;
use lemonfiber_api::guard::{Binding, Token, TOKEN_HEADER};
use lemonfiber_api::jobs::Jobs;
use lemonfiber_api::router::Serving;
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::{Settings, Surroundings};
use lemonfiber_error::codes::space::NOWHERE_TO_MEASURE;
use lemonfiber_fixtures::http::Fake;
use lemonfiber_fixtures::ports::{Chance, Idle, Stopped};
use lemonfiber_fixtures::scratch::Scratch;
use tower::ServiceExt as _;

/// One run's whole surface, and the token it admits.
struct Run {
    /// Its routes.
    surface: Router,
    /// Its token.
    token: String,
}

impl Run {
    /// A run started on a machine keeping its files beneath `paths`, with nothing set up.
    fn started(paths: &Paths) -> Option<Self> {
        let around = Surroundings {
            paths: Some(paths.clone()),
            ..Surroundings::default()
        };
        let ctx = Arc::new(
            lemonfiber_testing::a_context()
                .runner(Arc::new(Idle))
                .clock(Arc::new(lemonfiber_adapters::System))
                .settings(Settings::read(None, &around))
                .build()
                .with_http(Fake::silent())
                .surrounded_by(around),
        );
        let token = Arc::new(Token::mint(&Chance::cycling())?);
        let serving = Serving {
            own: crate::own(&ctx),
            ctx: Arc::clone(&ctx),
            token: Arc::clone(&token),
            bound: Binding::here(8471),
            jobs: Jobs::default(),
            live: Arc::new(Live::opening(Stopped::at(0))),
            kept: Arc::default(),
            answered: Arc::default(),
        };
        let streaming = Arc::new(Streaming {
            token: Arc::clone(&token),
            bound: Binding::here(8471),
            live: Arc::new(Live::opening(Stopped::at(0))),
            reading: ctx,
        });
        Some(Self {
            surface: lemonfiber_api::router::routes(serving, streaming),
            token: token.as_str().to_owned(),
        })
    }

    /// What this run answers `path` with, asked with `method` and `body`.
    async fn asked(&self, method: &str, path: &str, body: &str) -> String {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "127.0.0.1:8471")
            .header(header::CONTENT_TYPE, "application/json")
            .header(TOKEN_HEADER, &self.token)
            .body(Body::from(body.to_owned()));
        let Ok(request) = request else {
            return String::new();
        };
        let Ok(response) = self.surface.clone().oneshot(request).await;
        to_bytes(response.into_body(), usize::MAX)
            .await
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .unwrap_or_default()
    }
}

#[tokio::test]
async fn a_run_started_before_setup_answers_from_what_setup_wrote() {
    let scratch = Scratch::unmade("run-reads-after-setup");
    let paths = Paths::rooted(&scratch.join("config"), &scratch.join("data"));
    let root = paths.data_dir().join("media");
    let Some(run) = Run::started(&paths) else {
        unreachable!("cycling letters always supply bytes")
    };
    let nowhere = NOWHERE_TO_MEASURE.to_string();
    let before = run.asked("GET", "/api/space", "").await;
    assert!(before.contains(&nowhere), "{before}");

    let location = serde_json::to_string(&root).unwrap_or_default();
    for answer in [
        r#"{"protocols":{"usenet":true,"torrent":true}}"#.to_owned(),
        r#"{"vpn":"absent"}"#.to_owned(),
        format!(r#"{{"data-location":{location}}}"#),
        r#"{"credentials":null}"#.to_owned(),
        r#"{"provider":null}"#.to_owned(),
        r#"{"library":"none"}"#.to_owned(),
        r#"{"household":false}"#.to_owned(),
        r#"{"notifications":"problems-only"}"#.to_owned(),
        r#"{"autostart":false}"#.to_owned(),
        r#"{"watch":false}"#.to_owned(),
    ] {
        run.asked("POST", "/api/setup/answer", &answer).await;
    }
    let applied = run.asked("POST", "/api/setup/apply", "").await;
    assert!(applied.contains(r#""phase":"applied""#), "{applied}");

    let after = run.asked("GET", "/api/space", "").await;
    assert!(!after.contains(&nowhere), "{after}");
}
