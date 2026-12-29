use super::super::{Mount, Network, Posture, DATA};
use super::{plain, wrong, NONE};

/// A mount landing at `to`, read-only where `ro`.
fn mount(from: &str, to: &str, ro: bool) -> Mount {
    Mount {
        from: from.to_owned(),
        to: to.to_owned(),
        ro,
    }
}

/// A network inside the guard's.
fn guarded() -> Network {
    Network {
        via: Some("network.egress-guard".to_owned()),
        ..Network::default()
    }
}

/// A network behind a fence of its own.
fn fenced() -> Network {
    Network {
        fenced: true,
        ..Network::default()
    }
}

/// What is said of a mount beneath one the service writes to.
const COVERING: &str = "could take the place of the program that holds it back";

#[test]
fn a_mount_beneath_one_it_writes_to_is_refused_inside_a_guard_and_behind_a_fence() {
    let none = NONE;
    let beneath = [mount("cache", "/config/cache", false)];
    let held = [
        guarded(),
        fenced(),
        Network {
            internal: true,
            ..Network::default()
        },
        Network {
            fronted: true,
            ..Network::default()
        },
    ];
    for network in &held {
        let mut service = plain(&none);
        service.network = Some(network);
        service.mounts = &beneath;
        let said = wrong(&service);
        assert!(
            said.iter().any(|line| line.contains(COVERING)
                && line.contains("mount /config/cache: /config/cache lies inside /config")),
            "{network:?}: {said:?}"
        );
    }

    let mut confined = plain(&none);
    confined.posture = Posture::Confined;
    confined.mounts = &beneath;
    assert!(wrong(&confined).iter().any(|line| line.contains(COVERING)));
}

#[test]
fn a_mount_beneath_one_is_left_where_nothing_can_come_of_it() {
    let none = NONE;
    let beneath = [mount("cache", "/config/cache", false)];
    let mut apart = plain(&none);
    apart.mounts = &beneath;

    let network = guarded();
    let mut unwritten = plain(&none);
    unwritten.network = Some(&network);
    unwritten.config_ro = true;
    unwritten.mounts = &beneath;

    let aside = [
        mount("cache", "/config-cache", false),
        mount("fixed", "/fixed", true),
        mount("deep", "/fixed/deep", false),
    ];
    let mut beside = plain(&none);
    beside.network = Some(&network);
    beside.mounts = &aside;

    for service in [apart, unwritten, beside] {
        let said = wrong(&service);
        assert!(!said.iter().any(|line| line.contains(COVERING)), "{said:?}");
    }
}

#[test]
fn every_way_something_is_mounted_beneath_one_it_writes_to_is_named_by_its_field() {
    let none = NONE;
    let network = fenced();
    let mounts = [mount("state", "/state", false)];
    let scratch = ["/state/scratch".to_owned()];
    let rehearsal = super::super::Rehearsal {
        service: "sibling".to_owned(),
        at: "/upstream/rehearsal".to_owned(),
    };
    let mut service = plain(&none);
    service.network = Some(&network);
    service.takes_data = false;
    service.config_path = Some("/state/config");
    service.mounts = &mounts;
    service.pictures = Some("/state/pictures");
    service.tmpfs = &scratch;
    service.shares_config = Some("/upstream");
    service.rehearsal = Some(&rehearsal);

    let said = wrong(&service);
    for field in [
        "config_path",
        "pictures",
        "tmpfs /state/scratch",
        "rehearsal",
    ] {
        assert!(
            said.iter()
                .any(|line| line.contains(field) && line.contains(COVERING)),
            "{field}: {said:?}"
        );
    }

    let within = format!("{DATA}/config");
    let mut data = plain(&none);
    data.network = Some(&network);
    data.config_path = Some(&within);
    assert!(wrong(&data).iter().any(|line| line.contains(COVERING)));
}
