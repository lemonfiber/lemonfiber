//! A container stood up inside another's network.

use super::*;

const HOLDER: &str = r#"{
    "Id": "u1",
    "Config": {"Hostname": "u1short"},
    "State": {"Running": true, "ExitCode": 0},
    "NetworkSettings": {
        "Ports": {"8989/tcp": [{"HostIp": "127.0.0.1", "HostPort": "49160"}]},
        "Networks": {"lemonfiber-record-9-9-9": {"IPAddress": "172.18.0.3"}}
    }
}"#;

fn inside() -> Serve {
    Serve {
        inside: true,
        ..serve()
    }
}

#[tokio::test]
async fn a_container_inside_another_is_read_where_the_other_publishes_its_ports() {
    let mut engine = fake::engine(
        "serving-inside",
        vec![
            (
                "/containers/create",
                fake::Reply::Body(201, r#"{"Id":"s1","Warnings":[]}"#.to_owned()),
            ),
            (
                "/containers/s1/start",
                fake::Reply::Body(204, String::new()),
            ),
            (
                "/containers/u1/json",
                fake::Reply::Body(200, HOLDER.to_owned()),
            ),
        ],
    );
    let beside = Daemon::at(&engine.socket)
        .beside(&served_on("lemonfiber-record-9-9-9"), &inside())
        .await;
    assert!(beside.is_ok(), "{beside:?}");
    let Ok(beside) = beside else {
        return;
    };
    assert_eq!(beside.container, "s1");
    assert_eq!(beside.network, "lemonfiber-record-9-9-9");
    assert_eq!(beside.hostname, "u1short");
    assert_eq!(beside.port, Some(49160));
    assert_eq!(beside.machine, vec!["recording-host".to_owned()]);
    let asked = engine.asked_for();
    assert!(
        !asked
            .iter()
            .any(|path| path.starts_with("/containers/s1/json")
                || path.starts_with("/networks")
                || path.starts_with("/info")),
        "{asked:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn a_container_inside_another_that_will_not_start_is_refused_and_removed() {
    let mut engine = fake::engine(
        "serving-inside-unstarted",
        vec![
            (
                "/containers/create",
                fake::Reply::Body(201, r#"{"Id":"s1","Warnings":[]}"#.to_owned()),
            ),
            (
                "/containers/s1/start",
                fake::Reply::Body(
                    500,
                    r#"{"message":"cannot join network of a non running container"}"#.to_owned(),
                ),
            ),
            ("/containers/s1?", fake::Reply::Body(204, String::new())),
        ],
    );
    let beside = Daemon::at(&engine.socket)
        .beside(&served_on("lemonfiber-record-9-9-9"), &inside())
        .await;
    assert!(
        matches!(&beside, Err(Unran::Refused { reason }) if reason.contains("non running container")),
        "{beside:?}"
    );
    let asked = engine.asked_for();
    assert!(
        asked
            .iter()
            .any(|path| path.starts_with("/containers/s1?") && path.contains("force=true")),
        "{asked:?}"
    );
    assert!(!asked.iter().any(|path| path.starts_with("/containers/u1")));
    engine.stop().await;
}

#[tokio::test]
async fn a_container_inside_another_the_engine_will_not_describe_is_refused_and_removed() {
    let mut engine = fake::engine(
        "serving-inside-undescribed",
        vec![
            (
                "/containers/create",
                fake::Reply::Body(201, r#"{"Id":"s1","Warnings":[]}"#.to_owned()),
            ),
            (
                "/containers/s1/start",
                fake::Reply::Body(204, String::new()),
            ),
            (
                "/containers/u1/json",
                fake::Reply::Body(500, r#"{"message":"no such container"}"#.to_owned()),
            ),
            ("/containers/s1?", fake::Reply::Body(204, String::new())),
        ],
    );
    let beside = Daemon::at(&engine.socket)
        .beside(&served_on("lemonfiber-record-9-9-9"), &inside())
        .await;
    assert!(
        matches!(&beside, Err(Unran::Refused { reason }) if reason.contains("no such container")),
        "{beside:?}"
    );
    let asked = engine.asked_for();
    assert!(
        asked.iter().any(|path| path.starts_with("/containers/s1?")),
        "{asked:?}"
    );
    assert!(
        !asked.iter().any(|path| path.starts_with("/containers/u1?")),
        "the container it was put inside is left running: {asked:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn a_container_inside_another_that_cannot_be_made_starts_nothing() {
    let mut engine = fake::engine(
        "serving-inside-no-image",
        vec![(
            "/containers/create",
            fake::Reply::Body(
                404,
                r#"{"message":"No such image: lscr.io/linuxserver/sonarr@sha256:dffc"}"#.to_owned(),
            ),
        )],
    );
    let beside = Daemon::at(&engine.socket)
        .beside(&served_on("lemonfiber-record-9-9-9"), &inside())
        .await;
    assert_eq!(
        beside,
        Err(Unran::NoImage {
            image: "lscr.io/linuxserver/sonarr@sha256:dffc".to_owned()
        })
    );
    assert!(
        !engine
            .asked_for()
            .iter()
            .any(|path| path.contains("/start") || path.starts_with("/containers/u1"))
    );
    engine.stop().await;
}
