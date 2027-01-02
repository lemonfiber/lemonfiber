use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use bollard::models::{ContainerSummary, MountType};

use super::{
    COPIED_WITHIN, GONE, LABEL, Leaving, NOTHING, bound, left_behind, named, reaching, settled,
    writing,
};
use lemonfiber_ports::docker::{Owner, Writing};

fn owner() -> Owner {
    Owner {
        project: "lemonfiber".to_owned(),
        service: "sonarr".to_owned(),
    }
}

#[test]
fn the_container_reaching_a_services_directories_mounts_those_and_can_do_nothing() {
    let trees = [
        PathBuf::from("/srv/config/sonarr"),
        PathBuf::from("/srv/mounts/sonarr"),
    ];
    for reading in [true, false] {
        let body = reaching(&owner(), bound(&trees, reading), reading);

        assert_eq!(body.image.as_deref(), Some(NOTHING));
        assert_eq!(body.network_disabled, Some(true));
        assert_eq!(body.exposed_ports, None);
        assert_eq!(
            body.labels
                .and_then(|labels| labels.get(LABEL).cloned())
                .as_deref(),
            Some("lemonfiber")
        );
        let host = body.host_config.unwrap_or_default();
        assert_eq!(host.network_mode.as_deref(), Some("none"));
        assert_eq!(host.cap_drop, Some(vec!["ALL".to_owned()]));
        assert_eq!(host.cap_add, None);
        assert_eq!(host.binds, None);
        assert_eq!(host.readonly_rootfs, Some(reading));
        let mounted: Vec<_> = host
            .mounts
            .unwrap_or_default()
            .into_iter()
            .map(|mount| (mount.typ, mount.source, mount.target, mount.read_only))
            .collect();
        let at = |place: usize, source: &str| {
            (
                Some(MountType::BIND),
                Some(source.to_owned()),
                Some(format!("/trees/{place}")),
                Some(reading),
            )
        };
        assert_eq!(
            mounted,
            [at(0, "/srv/config/sonarr"), at(1, "/srv/mounts/sonarr")]
        );
    }
}

/// Two readings of one service at once do not take each other's container away.
#[test]
fn every_container_has_a_name_of_its_own_that_says_whose_it_is() {
    let (one, other) = (named(&owner()), named(&owner()));

    assert!(one.starts_with("lemonfiber-files-sonarr-"), "{one}");
    assert_ne!(one, other);
}

#[test]
fn only_a_container_older_than_any_copy_was_left_behind() {
    let now = SystemTime::UNIX_EPOCH + COPIED_WITHIN + Duration::from_secs(100);
    let made = |id: &str, created: Option<i64>| ContainerSummary {
        id: Some(id.to_owned()),
        created,
        ..ContainerSummary::default()
    };
    let listed = [
        made("old", Some(99)),
        made("new", Some(100)),
        made("unsaid", None),
    ];

    assert_eq!(left_behind(&listed, now), ["old"]);
}

/// Work beside the engine's that ended before it was done is said, and never taken for done.
#[tokio::test]
async fn work_beside_the_engine_that_was_stopped_is_a_failure() {
    let working = tokio::spawn(std::future::pending::<std::io::Result<()>>());
    working.abort();

    assert!(settled(working.await).is_err());
    assert!(settled(Ok(Err(std::io::Error::other("cut short")))).is_err());
    assert!(settled(Ok(Ok(()))).is_ok());
}

/// An archive nobody takes any more stops the one that writes it.
#[test]
fn writing_to_an_engine_that_takes_no_more_is_a_failure() {
    use std::io::Write as _;

    let (pieces, taken) = tokio::sync::mpsc::channel(1);
    drop(taken);
    let mut leaving = Leaving::from(pieces);
    assert!(leaving.write_all(b"rows").is_ok());

    let refused = leaving.flush().err().map(|why| why.to_string());

    assert_eq!(refused.as_deref(), Some(GONE));
}

/// One entry of the engine's list, as it writes it.
fn listed(text: &str) -> bollard::models::ContainerSummary {
    serde_json::from_str(text).unwrap_or_default()
}

/// Whatever is not stopped counts, by what it may write: a mount called read-only is none of that.
#[test]
fn a_container_that_is_not_stopped_is_answered_with_what_it_may_write() {
    let mounts = r#"[{"Source":"/srv/config","RW":true},{"Source":"/srv/media","RW":false}]"#;
    let labels =
        r#"{"com.docker.compose.project":"lemonfiber","com.docker.compose.service":"sonarr"}"#;
    for state in ["running", "paused", "restarting", "removing"] {
        let one = listed(&format!(
            r#"{{"Names":["/sonarr-1"],"State":"{state}","Labels":{labels},"Mounts":{mounts}}}"#
        ));
        let expected = Writing {
            name: "sonarr-1".to_owned(),
            project: "lemonfiber".to_owned(),
            service: "sonarr".to_owned(),
            sources: vec![PathBuf::from("/srv/config")],
        };
        assert_eq!(writing(one), Some(expected.clone()), "{state}");
        assert!(owner().runs(&expected) && !owner().runs(&Writing::default()));
    }
    for state in ["created", "exited", "dead"] {
        let one = listed(&format!(r#"{{"State":"{state}","Mounts":{mounts}}}"#));
        assert_eq!(writing(one), None, "{state}");
    }
}
