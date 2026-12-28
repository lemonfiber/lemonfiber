use std::path::PathBuf;

use bollard::models::MountType;

use super::{named, reaching, LABEL, NOTHING};
use lemonfiber_ports::docker::Owner;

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
        let body = reaching(&owner(), &trees, reading);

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

#[test]
fn the_container_is_called_by_its_project_and_service() {
    assert_eq!(named(&owner()), "lemonfiber-files-sonarr");
}
