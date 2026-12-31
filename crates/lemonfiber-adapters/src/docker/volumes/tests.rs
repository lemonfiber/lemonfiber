use std::path::PathBuf;

use bollard::models::{ContainerInspectResponse, ImageConfig, ImageInspect, MountPoint};

use super::{had, volumes_of, Nameless};

/// A mount of the kind `typ`, called `name`, at `at`.
fn mount(typ: &str, name: Option<&str>, at: Option<&str>) -> MountPoint {
    MountPoint {
        typ: Some(typ.to_owned()),
        name: name.map(str::to_owned),
        destination: at.map(str::to_owned),
        ..MountPoint::default()
    }
}

#[test]
fn only_a_volume_the_engine_named_itself_is_one_nobody_named() {
    let given = "0a".repeat(32);
    let described = ContainerInspectResponse {
        mounts: Some(vec![
            mount("volume", Some(&given), Some("/library")),
            mount("volume", Some("lemonfiber_caddy_data"), Some("/data")),
            mount("volume", Some(&"0A".repeat(32)), Some("/upper")),
            mount("volume", Some(&"0a".repeat(31)), Some("/short")),
            mount("bind", Some(&given), Some("/config")),
            mount("volume", None, Some("/unnamed")),
            mount("volume", Some(&given), Some("")),
            mount("volume", Some(&given), None),
        ]),
        ..ContainerInspectResponse::default()
    };

    assert_eq!(
        had(described),
        [Nameless {
            volume: given,
            at: PathBuf::from("/library"),
        }]
    );
    assert_eq!(had(ContainerInspectResponse::default()), []);
}

#[test]
fn an_image_declares_a_volume_at_each_path_it_names_and_none_where_it_names_none() {
    let described = ImageInspect {
        config: Some(ImageConfig {
            volumes: Some(vec!["/library".to_owned()]),
            ..ImageConfig::default()
        }),
        ..ImageInspect::default()
    };

    assert_eq!(volumes_of(described), [PathBuf::from("/library")]);
    assert!(volumes_of(ImageInspect::default()).is_empty());
}
