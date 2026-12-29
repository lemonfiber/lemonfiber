//! Where what is mounted in a container of an image comes to lie, asked of a container that
//! never starts.

#![cfg(unix)]

use super::fake;
use lemonfiber_adapters::Daemon;
use lemonfiber_ports::docker::{Images as _, Led};

/// An image the engine holds, declaring one volume.
const HELD: &str = r#"{"Id":"sha256:client","Config":{"Volumes":{"/kept":{}}}}"#;

/// The container the engine made of it.
const CREATED: &str = r#"{"Id":"c1","Warnings":[]}"#;

/// What the engine says of the path `name`, which leads to `to`, or nowhere where that is
/// nothing.
fn stated(name: &str, to: &str) -> fake::Reply {
    fake::Reply::Stated(format!(
        r#"{{"name":"{name}","size":1,"mode":1,"mtime":"2026-01-01T00:00:00Z","linkTarget":"{to}"}}"#
    ))
}

/// An engine named `name` holding the image and saying `stats` of the paths in it.
fn engine(name: &str, stats: Vec<(&'static str, fake::Reply)>) -> fake::Engine {
    let mut routes = vec![
        (
            "images/client:1/json",
            fake::Reply::Body(200, HELD.to_owned()),
        ),
        (
            "POST /containers/create",
            fake::Reply::Body(201, CREATED.to_owned()),
        ),
        (
            "DELETE /containers/c1",
            fake::Reply::Body(204, String::new()),
        ),
    ];
    routes.extend(stats);
    fake::engine(name, routes)
}

/// `paths`, as they are asked about.
fn asked(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|&path| path.to_owned()).collect()
}

/// Whether the container made for the asking was taken away with its volumes, and never
/// started.
fn gone(engine: &mut fake::Engine) -> bool {
    let asked = engine.asked_for();
    asked
        .iter()
        .any(|path| path.contains("containers/c1?") && path.contains("v=true"))
        && !asked.iter().any(|path| path.contains("/start"))
}

#[tokio::test]
async fn each_step_of_a_path_is_asked_and_a_link_moves_what_is_beneath_it() {
    let mut engine = engine(
        "lying-led",
        vec![
            ("path=%2Fapp%2Fdeep", stated("deep", "")),
            ("path=%2Fapp", stated("app", "/srv/")),
            ("path=%2Fconfig", stated("config", "/lemonfiber")),
            ("path=%2Fkept", stated("kept", "/elsewhere")),
            ("path=%2Fplain", stated("plain", "/plain")),
        ],
    );

    let lying = Daemon::at(&engine.socket)
        .lying(
            "client:1",
            &asked(&["/config", "/app/deep/new", "/plain", "/absent/below"]),
        )
        .await;

    let led = |path: &str, to: &str| Led {
        path: path.to_owned(),
        to: to.to_owned(),
    };
    assert_eq!(
        lying.ok().map(|lying| (lying.volumes, lying.led)),
        Some((
            asked(&["/kept"]),
            vec![
                led("/config", "/lemonfiber"),
                led("/app/deep/new", "/srv/deep/new"),
                led("/kept", "/elsewhere"),
            ]
        ))
    );
    assert!(gone(&mut engine));
    engine.stop().await;
}

#[tokio::test]
async fn a_path_the_engine_does_not_answer_for_is_no_answer_and_its_container_goes() {
    let mut engine = engine(
        "lying-unsaid",
        vec![(
            "path=%2Fconfig",
            fake::Reply::Body(500, r#"{"message":"busy"}"#.to_owned()),
        )],
    );

    let lying = Daemon::at(&engine.socket)
        .lying("client:1", &asked(&["/config"]))
        .await;

    assert!(lying.is_err(), "{lying:?}");
    assert!(gone(&mut engine));
    engine.stop().await;
}

#[tokio::test]
async fn an_image_the_engine_does_not_hold_or_makes_no_container_of_is_no_answer() {
    let without = fake::engine("lying-without", Vec::new());
    let refusing = fake::engine(
        "lying-refused",
        vec![
            (
                "images/client:1/json",
                fake::Reply::Body(200, HELD.to_owned()),
            ),
            (
                "POST /containers/create",
                fake::Reply::Body(500, r#"{"message":"no space left"}"#.to_owned()),
            ),
        ],
    );

    let absent = Daemon::at(&without.socket)
        .lying("client:1", &asked(&["/config"]))
        .await;
    let refused = Daemon::at(&refusing.socket)
        .lying("client:1", &asked(&["/config"]))
        .await;

    assert!(
        absent.is_err_and(|why| why.to_string().contains("holds no image client:1")),
        "an image it does not hold is said to be missing"
    );
    assert!(refused.is_err(), "{refused:?}");
    without.stop().await;
    refusing.stop().await;
}
