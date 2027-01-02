//! What the engine holds for a project beside its containers: the networks it made, and
//! the volumes a service kept.

#![cfg(unix)]

use super::fake;
use lemonfiber_adapters::Daemon;
use lemonfiber_ports::docker::{
    Endpoint, EngineVolumes as _, Failure, Images as _, Joining, Nameless, Networks as _, Owner,
    Taking, Unmoved,
};

/// Two networks the project made, and one Compose did not name.
const NETWORKS: &str = concat!(
    r#"[{"Name":"lemonfiber_own__sonarr","Labels":{"com.docker.compose.network":"own__sonarr"}},"#,
    r#"{"Name":"lemonfiber_link__a__b","Labels":{"com.docker.compose.network":"link__a__b"}},"#,
    r#"{"Name":"unlabelled","Labels":{}}]"#
);

/// A network one container is still on.
const HELD: &str = r#"{"Name":"lemonfiber_old","Containers":{"c1":{"Name":"sonarr"}}}"#;

#[tokio::test]
async fn the_networks_a_project_made_are_listed_by_the_name_its_file_declares() {
    let engine = fake::engine(
        "networks",
        vec![("networks", fake::Reply::Body(200, NETWORKS.to_owned()))],
    );

    let listed = Daemon::at(&engine.socket).networks("lemonfiber").await;

    assert_eq!(
        listed.ok().map(|networks| networks
            .into_iter()
            .map(|network| (network.name, network.declared))
            .collect::<Vec<_>>()),
        Some(vec![
            (
                "lemonfiber_own__sonarr".to_owned(),
                "own__sonarr".to_owned()
            ),
            ("lemonfiber_link__a__b".to_owned(), "link__a__b".to_owned()),
        ])
    );
    engine.stop().await;
}

#[tokio::test]
async fn a_network_is_taken_away_after_every_container_on_it_is_disconnected() {
    let mut engine = fake::engine(
        "network-removed",
        vec![
            ("disconnect", fake::Reply::Body(200, String::new())),
            (
                "networks/lemonfiber_old",
                fake::Reply::Body(200, HELD.to_owned()),
            ),
        ],
    );

    let removed = Daemon::at(&engine.socket).removed("lemonfiber_old").await;

    assert!(removed.is_ok(), "{removed:?}");
    let asked = engine.asked_for();
    assert!(
        asked.iter().any(|path| path.contains("disconnect")),
        "{asked:?}"
    );
    assert!(
        asked
            .iter()
            .filter(|path| path.ends_with("networks/lemonfiber_old"))
            .count()
            == 2,
        "inspected, then removed: {asked:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn a_network_the_engine_will_not_let_go_of_is_said_to_be_refused() {
    let refusing = fake::engine(
        "network-refused",
        vec![
            (
                "disconnect",
                fake::Reply::Body(500, r#"{"message":"busy"}"#.to_owned()),
            ),
            (
                "networks/lemonfiber_old",
                fake::Reply::Body(200, HELD.to_owned()),
            ),
        ],
    );
    let unknown = fake::engine(
        "network-unknown",
        vec![(
            "networks",
            fake::Reply::Body(500, r#"{"message":"down"}"#.to_owned()),
        )],
    );

    let kept = fake::engine(
        "network-kept",
        vec![
            ("disconnect", fake::Reply::Body(200, String::new())),
            (
                "DELETE /",
                fake::Reply::Body(500, r#"{"message":"in use"}"#.to_owned()),
            ),
            (
                "networks/lemonfiber_old",
                fake::Reply::Body(200, HELD.to_owned()),
            ),
        ],
    );

    assert!(
        Daemon::at(&refusing.socket)
            .removed("lemonfiber_old")
            .await
            .is_err()
    );
    assert!(
        Daemon::at(&kept.socket)
            .removed("lemonfiber_old")
            .await
            .is_err()
    );
    assert!(
        Daemon::at(&unknown.socket)
            .removed("lemonfiber_old")
            .await
            .is_err()
    );
    assert!(
        Daemon::at(&unknown.socket)
            .networks("lemonfiber")
            .await
            .is_err()
    );
    refusing.stop().await;
    kept.stop().await;
    unknown.stop().await;
}

#[tokio::test]
async fn a_network_is_created_and_one_the_engine_will_not_create_is_said_to_be_refused() {
    let shape = lemonfiber_ports::docker::Shape {
        subnet: Some("10.80.0.8/29".to_owned()),
        ip_range: None,
        internal: true,
        masquerade: true,
    };
    let wanted = || lemonfiber_ports::docker::Wanted {
        name: "lemonfiber_own__sonarr",
        project: "lemonfiber",
        declared: "own__sonarr",
        shape: &shape,
    };
    let making = fake::engine(
        "network-made",
        vec![(
            "networks/create",
            fake::Reply::Body(201, r#"{"Id":"n1","Warning":""}"#.to_owned()),
        )],
    );
    let refusing = fake::engine(
        "network-unmade",
        vec![(
            "networks/create",
            fake::Reply::Body(
                403,
                r#"{"message":"Pool overlaps with other one on this address space"}"#.to_owned(),
            ),
        )],
    );

    let made = Daemon::at(&making.socket).created(wanted()).await;
    let refused = Daemon::at(&refusing.socket).created(wanted()).await;

    assert!(made.is_ok(), "{made:?}");
    assert!(refused.is_err(), "{refused:?}");
    making.stop().await;
    refusing.stop().await;
}

#[tokio::test]
async fn a_container_is_connected_and_disconnected_and_a_refusal_is_said() {
    let aliases = ["sonarr".to_owned(), "shows".to_owned()];
    let joining = Joining {
        network: "lemonfiber_own__sonarr",
        container: "c1",
        aliases: &aliases,
        address: Some("10.80.0.4"),
    };
    let mut joined = fake::engine(
        "network-joined",
        vec![
            ("connect", fake::Reply::Body(200, String::new())),
            ("disconnect", fake::Reply::Body(200, String::new())),
        ],
    );
    let refusing = fake::engine(
        "network-unjoined",
        vec![
            (
                "connect",
                fake::Reply::Body(500, r#"{"message":"no such container"}"#.to_owned()),
            ),
            (
                "disconnect",
                fake::Reply::Body(500, r#"{"message":"no such container"}"#.to_owned()),
            ),
        ],
    );

    let connected = Daemon::at(&joined.socket).connected(joining).await;
    let disconnected = Daemon::at(&joined.socket)
        .disconnected("lemonfiber_own__sonarr", "c1")
        .await;
    let refused = Daemon::at(&refusing.socket).connected(joining).await;
    let unrefused = Daemon::at(&refusing.socket)
        .disconnected("lemonfiber_own__sonarr", "c1")
        .await;

    assert!(connected.is_ok(), "{connected:?}");
    assert!(disconnected.is_ok(), "{disconnected:?}");
    assert!(refused.is_err(), "{refused:?}");
    assert!(unrefused.is_err(), "{unrefused:?}");
    let asked = joined.asked_for();
    assert!(
        asked
            .iter()
            .any(|path| path.ends_with("networks/lemonfiber_own__sonarr/connect")),
        "{asked:?}"
    );
    joined.stop().await;
    refusing.stop().await;
}

/// A container on two networks, as the engine inspects it.
const INSPECTED: &str = concat!(
    r#"{"Id":"c1abcdef0123456789","Name":"/lemonfiber-web-1","HostConfig":{"NetworkMode":"lemonfiber_gone"},"NetworkSettings":{"Networks":{"#,
    r#""lemonfiber_a":{"NetworkID":"n1","IPAMConfig":{"IPv4Address":"10.80.0.5"},"#,
    r#""Aliases":["lemonfiber-web-1","web","site","c1abcdef0123"]},"#,
    r#""lemonfiber_b":{"IPAMConfig":{"IPv4Address":""},"Aliases":null}}}}"#
);

#[tokio::test]
async fn how_a_container_stands_on_each_network_is_read_apart_from_its_own_names() {
    let holding = fake::engine(
        "endpoints-read",
        vec![(
            "containers/c1/json",
            fake::Reply::Body(200, INSPECTED.to_owned()),
        )],
    );
    let refusing = fake::engine(
        "endpoints-refused",
        vec![(
            "containers/c1/json",
            fake::Reply::Body(404, r#"{"message":"No such container: c1"}"#.to_owned()),
        )],
    );

    let read = Daemon::at(&holding.socket).footing("c1").await;
    let refused = Daemon::at(&refusing.socket).footing("c1").await;

    let footing = read.unwrap_or_default();
    assert_eq!(
        footing.starts_on, "lemonfiber_gone",
        "named though the container is on it no more"
    );
    let mut read = footing.endpoints;
    read.sort_by(|one, other| one.network.cmp(&other.network));
    assert_eq!(
        read,
        [
            Endpoint {
                network: "lemonfiber_a".to_owned(),
                id: "n1".to_owned(),
                address: Some("10.80.0.5".to_owned()),
                aliases: vec!["web".to_owned(), "site".to_owned()],
            },
            Endpoint {
                network: "lemonfiber_b".to_owned(),
                id: String::new(),
                address: None,
                aliases: Vec::new(),
            },
        ]
    );
    assert!(refused.is_err(), "{refused:?}");
    holding.stop().await;
    refusing.stop().await;
}

#[tokio::test]
async fn an_image_a_reference_names_is_identified_and_one_it_names_none_of_is_none() {
    let holding = fake::engine(
        "image-identified",
        vec![(
            "images/sonarr:4/json",
            fake::Reply::Body(200, r#"{"Id":"sha256:sonarr"}"#.to_owned()),
        )],
    );
    let lacking = fake::engine(
        "image-absent",
        vec![(
            "images/sonarr:4/json",
            fake::Reply::Body(404, r#"{"message":"No such image: sonarr:4"}"#.to_owned()),
        )],
    );
    let refusing = fake::engine(
        "image-refused",
        vec![(
            "images/sonarr:4/json",
            fake::Reply::Body(500, r#"{"message":"engine is busy"}"#.to_owned()),
        )],
    );

    let identified = Daemon::at(&holding.socket).identified("sonarr:4").await;
    let absent = Daemon::at(&lacking.socket).identified("sonarr:4").await;
    let refused = Daemon::at(&refusing.socket).identified("sonarr:4").await;

    assert_eq!(identified.ok(), Some(Some("sha256:sonarr".to_owned())));
    assert_eq!(absent.ok(), Some(None));
    assert!(refused.is_err(), "{refused:?}");
    holding.stop().await;
    lacking.stop().await;
    refusing.stop().await;
}

#[tokio::test]
async fn where_the_engine_keeps_its_images_is_what_it_says_and_nothing_where_it_says_none() {
    let saying = fake::engine(
        "image-root",
        vec![(
            "info",
            fake::Reply::Body(200, r#"{"DockerRootDir":"/var/lib/docker"}"#.to_owned()),
        )],
    );
    let silent = fake::engine(
        "image-root-unsaid",
        vec![(
            "info",
            fake::Reply::Body(200, r#"{"DockerRootDir":""}"#.to_owned()),
        )],
    );
    let refusing = fake::engine(
        "image-root-refused",
        vec![(
            "info",
            fake::Reply::Body(500, r#"{"message":"engine is busy"}"#.to_owned()),
        )],
    );

    let said = Daemon::at(&saying.socket).kept_at().await;
    let unsaid = Daemon::at(&silent.socket).kept_at().await;
    let refused = Daemon::at(&refusing.socket).kept_at().await;

    assert_eq!(said.ok(), Some(Some("/var/lib/docker".to_owned())));
    assert_eq!(unsaid.ok(), Some(None));
    assert!(refused.is_err(), "{refused:?}");
    saying.stop().await;
    silent.stop().await;
    refusing.stop().await;
}

/// A volume as the engine describes one.
const VOLUME: &str = concat!(
    r#"{"Name":"lemonfiber_caddy_data","Driver":"local","Mountpoint":"/var/lib/docker/v","#,
    r#""Labels":{},"Scope":"local","Options":{}}"#
);

#[tokio::test]
async fn whether_a_volume_is_kept_is_answered_and_an_engine_that_fails_says_so() {
    let engine = fake::engine(
        "volumes",
        vec![
            ("volumes/kept", fake::Reply::Body(200, VOLUME.to_owned())),
            (
                "volumes/broken",
                fake::Reply::Body(500, r#"{"message":"down"}"#.to_owned()),
            ),
        ],
    );
    let daemon = Daemon::at(&engine.socket);

    assert!(matches!(daemon.kept("kept").await, Ok(true)));
    assert!(matches!(daemon.kept("absent").await, Ok(false)));
    assert!(matches!(
        daemon.kept("broken").await,
        Err(Failure::Unreachable { .. })
    ));
    engine.stop().await;
}

/// The name the engine gave a volume nobody named.
fn given() -> String {
    "0a".repeat(32)
}

/// What a container with a volume nobody named, one the project named and a directory of this
/// machine is described as.
fn with_a_nameless_volume() -> String {
    format!(
        concat!(
            r#"{{"Id":"c1","Mounts":["#,
            r#"{{"Type":"volume","Name":"{}","Source":"/v/_data","Destination":"/library"}},"#,
            r#"{{"Type":"volume","Name":"lemonfiber_caddy_data","Destination":"/data"}},"#,
            r#"{{"Type":"bind","Source":"/srv/config","Destination":"/config"}}]}}"#
        ),
        given()
    )
}

#[tokio::test]
async fn the_volumes_nobody_named_are_read_off_the_container_that_has_them() {
    let engine = fake::engine(
        "nameless",
        vec![
            (
                "containers/c1/json",
                fake::Reply::Body(200, with_a_nameless_volume()),
            ),
            (
                "containers/broken/json",
                fake::Reply::Body(500, r#"{"message":"down"}"#.to_owned()),
            ),
        ],
    );
    let daemon = Daemon::at(&engine.socket);

    assert_eq!(
        daemon.nameless("c1").await.ok(),
        Some(vec![Nameless {
            volume: given(),
            at: "/library".into(),
        }])
    );
    assert_eq!(daemon.nameless("gone").await.ok(), Some(Vec::new()));
    assert!(matches!(
        daemon.nameless("broken").await,
        Err(Failure::Unreachable { .. })
    ));
    engine.stop().await;
}

#[tokio::test]
async fn the_volumes_no_container_has_are_listed_where_nobody_named_them() {
    let volume = |name: &str| {
        format!(
            r#"{{"Name":"{name}","Driver":"local","Mountpoint":"/v","Labels":{{}},"Options":{{}},"Scope":"local"}}"#
        )
    };
    let listed = format!(
        r#"{{"Volumes":[{},{}],"Warnings":[]}}"#,
        volume(&given()),
        volume("lemonfiber_caddy_data")
    );
    let mut engine = fake::engine("adrift", vec![("volumes?", fake::Reply::Body(200, listed))]);

    let adrift = Daemon::at(&engine.socket).adrift().await;

    assert_eq!(adrift.ok(), Some(vec![given()]));
    let asked = engine.asked_for();
    assert!(
        asked.iter().any(|path| path.contains("dangling")),
        "{asked:?}"
    );
    engine.stop().await;

    let broken = fake::engine(
        "adrift-broken",
        vec![(
            "volumes?",
            fake::Reply::Body(500, r#"{"message":"down"}"#.to_owned()),
        )],
    );
    assert!(Daemon::at(&broken.socket).adrift().await.is_err());
    broken.stop().await;
}

/// The service whose volume is read.
fn owner() -> Owner {
    Owner {
        project: "lemonfiber".to_owned(),
        service: "books".to_owned(),
    }
}

#[tokio::test]
async fn a_volume_is_read_through_a_container_never_started_that_is_removed_after() {
    let mut engine = fake::engine(
        "volume-read",
        vec![
            ("volumes/kept", fake::Reply::Body(200, VOLUME.to_owned())),
            ("/archive", fake::Reply::Body(200, "an archive".to_owned())),
            (
                "containers/create",
                fake::Reply::Body(201, r#"{"Id":"c1","Warnings":[]}"#.to_owned()),
            ),
            ("containers/c1", fake::Reply::Body(204, String::new())),
        ],
    );
    let read = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let into = std::sync::Arc::clone(&read);
    let taking: Taking = Box::new(move |archive| {
        let mut text = String::new();
        archive.read_to_string(&mut text)?;
        let _ = into.lock().map(|mut into| *into = text);
        Ok(())
    });

    let taken = Daemon::at(&engine.socket)
        .read(&owner(), "kept", taking)
        .await;

    assert!(taken.is_ok(), "{taken:?}");
    assert_eq!(
        read.lock().map(|read| read.clone()).ok().as_deref(),
        Some("an archive")
    );
    let bodies: Vec<String> = engine
        .sent()
        .into_iter()
        .map(|body| String::from_utf8_lossy(&body).into_owned())
        .collect();
    assert!(
        bodies.iter().any(|body| body.contains(r#""Source":"kept""#)
            && body.contains(r#""Target":"/trees/0""#)
            && body.contains(r#""ReadOnly":true"#)),
        "{bodies:?}"
    );
    let asked = engine.asked_for();
    assert!(!asked.iter().any(|path| path.contains("/start")));
    assert!(
        asked
            .iter()
            .any(|path| path.contains("name=lemonfiber-files-books.volume")),
        "{asked:?}"
    );
    assert!(
        asked.iter().any(|path| path.contains("containers/c1?")),
        "removed: {asked:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn a_volume_the_engine_has_not_got_is_refused_and_not_made() {
    let mut engine = fake::engine("volume-gone", Vec::new());

    let taken = Daemon::at(&engine.socket)
        .read(&owner(), "gone", Box::new(|_| Ok(())))
        .await;

    assert!(
        matches!(&taken, Err(Unmoved::Here { reason }) if reason.contains("gone")),
        "{taken:?}"
    );
    let asked = engine.asked_for();
    assert!(
        !asked.iter().any(|path| path.contains("containers/create")),
        "{asked:?}"
    );
    engine.stop().await;
}
