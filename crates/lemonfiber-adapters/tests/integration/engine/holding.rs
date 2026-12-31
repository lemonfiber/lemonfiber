//! What the engine holds for a project beside its containers: the networks it made, and
//! the volumes a service kept.

#![cfg(unix)]

use super::fake;
use lemonfiber_adapters::Daemon;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::docker::{
    Endpoint, EngineVolumes, Failure, Images as _, Joining, Networks, Start, Uncopied, VolumeCopy,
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

    let removed = Networks::removed(&Daemon::at(&engine.socket), "lemonfiber_old").await;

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
        Networks::removed(&Daemon::at(&refusing.socket), "lemonfiber_old")
            .await
            .is_err()
    );
    assert!(
        Networks::removed(&Daemon::at(&kept.socket), "lemonfiber_old")
            .await
            .is_err()
    );
    assert!(
        Networks::removed(&Daemon::at(&unknown.socket), "lemonfiber_old")
            .await
            .is_err()
    );
    assert!(Daemon::at(&unknown.socket)
        .networks("lemonfiber")
        .await
        .is_err());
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

/// The proxy's volume copied `into` a directory beneath `within`, its image fetched first
/// where the engine does not hold it.
fn copying<'a>(into: &'a std::path::Path, within: &'a std::path::Path) -> VolumeCopy<'a> {
    VolumeCopy {
        name: "lemonfiber_caddy_data",
        image: "caddy:2",
        into,
        within,
        pull: true,
    }
}

/// The archive the engine hands over for a volume holding one file.
fn archived() -> String {
    let mut out = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_ustar();
    header.set_size(5);
    header.set_mode(0o600);
    header.set_cksum();
    let _ = out.append_data(&mut header, "from/kept.db", "state".as_bytes());
    String::from_utf8(out.into_inner().unwrap_or_default()).unwrap_or_default()
}

#[tokio::test]
async fn a_volume_is_copied_out_through_a_container_that_is_removed_after() {
    let dir = Scratch::new("engine-copied");
    let within = dir.join("stack");
    let into = within.join("mounts").join("caddy").join("data");
    let _ = std::fs::create_dir_all(&within);
    let mut engine = fake::engine(
        "copied",
        vec![
            ("/archive", fake::Reply::Body(200, archived())),
            (
                "containers/create",
                fake::Reply::Body(201, r#"{"Id":"c1","Warnings":[]}"#.to_owned()),
            ),
            ("containers/c1", fake::Reply::Body(204, String::new())),
        ],
    );

    let copied = Daemon::at(&engine.socket)
        .copied(&copying(&into, &within))
        .await;

    assert!(copied.is_ok(), "{copied:?}");
    assert_eq!(
        std::fs::read_to_string(into.join("kept.db"))
            .ok()
            .as_deref(),
        Some("state")
    );
    let asked = engine.asked_for();
    assert!(
        asked.iter().any(|path| path.contains("containers/c1?")),
        "removed: {asked:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn an_image_the_engine_has_not_got_is_pulled_before_the_container_is_made_again() {
    let dir = Scratch::new("engine-pulled");
    let within = dir.join("stack");
    let _ = std::fs::create_dir_all(&within);
    let mut engine = fake::engine(
        "pulled",
        vec![
            (
                "containers/create",
                fake::Reply::Body(404, r#"{"message":"No such image"}"#.to_owned()),
            ),
            (
                "images/create",
                fake::Reply::Body(200, r#"{"status":"pulled"}"#.to_owned()),
            ),
        ],
    );

    let copied = Daemon::at(&engine.socket)
        .copied(&copying(&within.join("data"), &within))
        .await;

    assert!(copied.is_err());
    let asked = engine.asked_for();
    assert!(
        asked.iter().any(|path| path.contains("images/create")),
        "{asked:?}"
    );
    assert_eq!(
        asked
            .iter()
            .filter(|path| path.contains("containers/create"))
            .count(),
        2,
        "{asked:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn an_archive_that_cannot_be_written_where_it_goes_is_refused() {
    let dir = Scratch::new("engine-unwritten");
    let within = dir.join("stack");
    let _ = std::fs::create_dir_all(&within);
    let engine = fake::engine(
        "unwritten",
        vec![
            ("/archive", fake::Reply::Body(200, archived())),
            (
                "containers/create",
                fake::Reply::Body(201, r#"{"Id":"c1","Warnings":[]}"#.to_owned()),
            ),
            ("containers/c1", fake::Reply::Body(204, String::new())),
        ],
    );

    let copied = Daemon::at(&engine.socket)
        .copied(&copying(&dir.join("elsewhere"), &within))
        .await;

    assert!(copied.is_err());
    engine.stop().await;
}

#[tokio::test]
async fn an_image_that_cannot_be_pulled_is_refused_without_a_second_container() {
    let dir = Scratch::new("engine-unpulled");
    let within = dir.join("stack");
    let _ = std::fs::create_dir_all(&within);
    let mut engine = fake::engine(
        "unpulled",
        vec![
            (
                "containers/create",
                fake::Reply::Body(404, r#"{"message":"No such image"}"#.to_owned()),
            ),
            (
                "images/create",
                fake::Reply::Body(500, r#"{"message":"registry down"}"#.to_owned()),
            ),
        ],
    );

    let copied = Daemon::at(&engine.socket)
        .copied(&copying(&within.join("data"), &within))
        .await;

    assert!(
        matches!(&copied, Err(Uncopied::Unfetched { reason }) if reason.contains("registry down")),
        "{copied:?}"
    );
    let asked = engine.asked_for();
    assert_eq!(
        asked
            .iter()
            .filter(|path| path.contains("containers/create"))
            .count(),
        1,
        "{asked:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn an_image_that_may_not_be_fetched_is_named_and_asked_of_no_registry() {
    let dir = Scratch::new("engine-unpulling");
    let within = dir.join("stack");
    let _ = std::fs::create_dir_all(&within);
    let mut engine = fake::engine(
        "unpulling",
        vec![(
            "containers/create",
            fake::Reply::Body(404, r#"{"message":"No such image"}"#.to_owned()),
        )],
    );

    let copied = Daemon::at(&engine.socket)
        .copied(&VolumeCopy {
            pull: false,
            ..copying(&within.join("data"), &within)
        })
        .await;

    assert!(
        matches!(&copied, Err(Uncopied::NoImage { image }) if image == "caddy:2"),
        "{copied:?}"
    );
    let asked = engine.asked_for();
    assert!(
        !asked.iter().any(|path| path.contains("images/create")),
        "{asked:?}"
    );
    engine.stop().await;
}

#[tokio::test]
async fn an_archive_cut_off_half_way_is_refused_and_its_container_removed() {
    let dir = Scratch::new("engine-cut");
    let within = dir.join("stack");
    let into = within.join("mounts").join("caddy").join("data");
    let _ = std::fs::create_dir_all(&within);
    let mut engine = fake::engine(
        "cut",
        vec![
            ("/archive", fake::Reply::Short(archived())),
            (
                "containers/create",
                fake::Reply::Body(201, r#"{"Id":"c1","Warnings":[]}"#.to_owned()),
            ),
            ("containers/c1", fake::Reply::Body(204, String::new())),
        ],
    );

    let copied = Daemon::at(&engine.socket)
        .copied(&copying(&into, &within))
        .await;

    assert!(copied.is_err(), "{copied:?}");
    assert!(!into.join("kept.db").exists());
    let asked = engine.asked_for();
    assert!(
        asked.iter().any(|path| path.contains("containers/c1?")),
        "removed: {asked:?}"
    );
    engine.stop().await;
}

/// An image the engine holds, as it inspects it.
const STARTING: &str = r#"{"Id":"sha256:client","Config":{"Entrypoint":["/init"],"Cmd":["run"]}}"#;

/// What the engine says of an image it does not hold.
const UNHELD: &str = r#"{"message":"No such image: client:1"}"#;

#[tokio::test]
async fn how_an_image_starts_is_told_and_one_it_holds_none_of_is_fetched_only_where_it_may() {
    let holding = fake::engine(
        "image-started",
        vec![(
            "images/client:1/json",
            fake::Reply::Body(200, STARTING.to_owned()),
        )],
    );
    let lacking = |name: &str, fetching: fake::Reply| {
        fake::engine(
            name,
            vec![
                (
                    "images/client:1/json",
                    fake::Reply::Body(404, UNHELD.to_owned()),
                ),
                ("images/create", fetching),
            ],
        )
    };
    let mut fetched = lacking(
        "image-fetched",
        fake::Reply::Body(200, r#"{"status":"pulled"}"#.to_owned()),
    );
    let cut_off = lacking(
        "image-cut-off",
        fake::Reply::Body(500, r#"{"message":"registry down"}"#.to_owned()),
    );

    let told = Daemon::at(&holding.socket).started("client:1", false).await;
    let kept_out = Daemon::at(&fetched.socket).started("client:1", false).await;
    let before = fetched.asked_for();
    let still = Daemon::at(&fetched.socket).started("client:1", true).await;
    let after = fetched.asked_for();
    let refused = Daemon::at(&cut_off.socket).started("client:1", true).await;

    assert_eq!(
        told.ok().flatten(),
        Some(Start {
            entrypoint: vec!["/init".to_owned()],
            command: vec!["run".to_owned()],
        })
    );
    let pulls = |asked: &[String]| asked.iter().any(|path| path.contains("images/create"));
    assert_eq!(kept_out.ok(), Some(None));
    assert!(!pulls(&before), "{before:?}");
    assert_eq!(still.ok(), Some(None));
    assert!(pulls(&after), "{after:?}");
    assert!(refused.is_err(), "{refused:?}");
    holding.stop().await;
    fetched.stop().await;
    cut_off.stop().await;
}

#[tokio::test]
async fn volumes_are_listed_by_what_their_names_start_with_and_taken_away_by_name() {
    let volume = |name: &str| {
        format!(
            r#"{{"Name":"{name}","Driver":"local","Mountpoint":"/v/{name}","Labels":{{}},"Scope":"local","Options":{{}}}}"#
        )
    };
    let listed = format!(
        r#"{{"Volumes":[{},{},{}]}}"#,
        volume("lemonfiber_fence-b"),
        volume("lemonfiber_data"),
        volume("lemonfiber_fence-a")
    );
    let mut engine = fake::engine(
        "volumes-listed",
        vec![
            (
                "volumes/lemonfiber_fence-a",
                fake::Reply::Body(204, String::new()),
            ),
            ("volumes", fake::Reply::Body(200, listed)),
        ],
    );
    let refusing = fake::engine(
        "volumes-refused",
        vec![(
            "volumes",
            fake::Reply::Body(500, r#"{"message":"volume is in use"}"#.to_owned()),
        )],
    );

    let found = Daemon::at(&engine.socket)
        .starting("lemonfiber_fence-")
        .await;
    let gone = EngineVolumes::removed(&Daemon::at(&engine.socket), "lemonfiber_fence-a").await;
    let unlisted = Daemon::at(&refusing.socket).starting("lemonfiber_").await;
    let kept = EngineVolumes::removed(&Daemon::at(&refusing.socket), "lemonfiber_fence-a").await;

    assert_eq!(
        found.ok(),
        Some(vec![
            "lemonfiber_fence-a".to_owned(),
            "lemonfiber_fence-b".to_owned()
        ])
    );
    assert!(gone.is_ok(), "{gone:?}");
    assert!(engine
        .asked_for()
        .iter()
        .any(|path| path.ends_with("volumes/lemonfiber_fence-a")),);
    assert!(unlisted.is_err(), "{unlisted:?}");
    assert!(kept.is_err(), "{kept:?}");
    engine.stop().await;
    refusing.stop().await;
}
