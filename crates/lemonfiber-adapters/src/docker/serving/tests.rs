use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use bollard::models::{
    ContainerConfig, ContainerInspectResponse, ContainerState, EndpointSettings, Health,
    HealthStatusEnum, HealthcheckResult, Ipam, IpamConfig, MountType, NetworkInspect,
    NetworkSettings, PortBinding, SystemInfo,
};
use lemonfiber_ports::program::LEFT_BEHIND;
use lemonfiber_ports::serving::{Bound, Checked, Serve, Standing};

use super::checking::last_checked;
use super::{
    PROOF_LABEL, body, device, inside, left_behind, machine, named, pool, read_off, stood,
};

fn serve() -> Serve {
    Serve {
        reaching: Vec::new(),
        holds: Vec::new(),
        inside: false,
        dns_search: Vec::new(),
        image: "lscr.io/linuxserver/sonarr@sha256:dffc".to_owned(),
        env: vec!["TZ=UTC".to_owned(), "PUID=1000".to_owned()],
        command: Vec::new(),
        user: None,
        security_opt: vec!["no-new-privileges:true".to_owned()],
        cap_drop: vec!["ALL".to_owned()],
        cap_add: vec!["CHOWN".to_owned()],
        pids_limit: 1024,
        read_only: false,
        memory: Some(300 * 1024 * 1024),
        binds: vec![
            Bound {
                source: PathBuf::from("/tmp/copy/config"),
                target: "/config".to_owned(),
                read_only: true,
            },
            Bound {
                source: PathBuf::from("/tmp/copy/data"),
                target: "/data".to_owned(),
                read_only: false,
            },
        ],
        tmpfs: vec!["/run".to_owned()],
        listens: Some(8989),
        contract: None,
        alias: "sonarr".to_owned(),
        devices: Vec::new(),
        checked: None,
    }
}

#[test]
fn a_served_container_is_on_its_own_network_with_its_port_on_loopback_alone() {
    let asked = body(&serve(), "lemonfiber-record-1-2-3");
    assert_eq!(
        asked.image.as_deref(),
        Some("lscr.io/linuxserver/sonarr@sha256:dffc")
    );
    assert_eq!(asked.cmd, None);
    assert_eq!(asked.entrypoint, None);
    let commanded = Serve {
        command: vec!["--upstream".to_owned(), "http://elsewhere:8989".to_owned()],
        ..serve()
    };
    assert_eq!(
        body(&commanded, "lemonfiber-record-1-2-3").cmd,
        Some(commanded.command.clone())
    );
    assert_eq!(
        asked.env,
        Some(vec!["TZ=UTC".to_owned(), "PUID=1000".to_owned()])
    );
    assert_eq!(asked.exposed_ports, Some(vec!["8989/tcp".to_owned()]));
    assert_eq!(
        asked.labels,
        Some(HashMap::from([(
            PROOF_LABEL.to_owned(),
            "record".to_owned()
        )]))
    );
    let host = asked.host_config.unwrap_or_default();
    assert_eq!(
        host.network_mode.as_deref(),
        Some("lemonfiber-record-1-2-3")
    );
    assert_eq!(
        host.port_bindings,
        Some(HashMap::from([(
            "8989/tcp".to_owned(),
            Some(vec![PortBinding {
                host_ip: Some("127.0.0.1".to_owned()),
                host_port: Some(String::new()),
            }])
        )]))
    );
    assert_eq!(host.publish_all_ports, Some(false));
    assert_eq!(host.privileged, Some(false));
    assert_eq!(host.cap_drop, Some(vec!["ALL".to_owned()]));
    assert_eq!(host.cap_add, Some(vec!["CHOWN".to_owned()]));
    assert_eq!(
        host.security_opt,
        Some(vec!["no-new-privileges:true".to_owned()])
    );
    assert_eq!(host.pids_limit, Some(1024));
    assert_eq!(host.readonly_rootfs, Some(false));
    assert_eq!(host.memory, Some(300 * 1024 * 1024));
    assert_eq!(
        host.tmpfs,
        Some(HashMap::from([("/run".to_owned(), "mode=1777".to_owned())]))
    );
    let mounts = host.mounts.unwrap_or_default();
    assert_eq!(
        mounts
            .iter()
            .map(|mount| (mount.typ, mount.source.as_deref(), mount.target.as_deref()))
            .collect::<Vec<_>>(),
        vec![
            (
                Some(MountType::BIND),
                Some("/tmp/copy/config"),
                Some("/config")
            ),
            (Some(MountType::BIND), Some("/tmp/copy/data"), Some("/data")),
        ]
    );
    assert_eq!(
        mounts
            .iter()
            .map(|mount| mount.read_only)
            .collect::<Vec<_>>(),
        vec![Some(true), Some(false)]
    );
    assert_eq!(host.devices, None);
    assert_eq!(host.binds, None);
    assert_eq!(host.extra_hosts, None);
}

#[test]
fn a_container_is_reached_by_its_service_id_on_its_network() {
    let asked = body(&serve(), "lemonfiber-record-1-2-3");
    let aliases = asked
        .networking_config
        .and_then(|config| config.endpoints_config)
        .and_then(|endpoints| endpoints.get("lemonfiber-record-1-2-3").cloned())
        .and_then(|endpoint| endpoint.aliases);
    assert_eq!(aliases, Some(vec!["sonarr".to_owned()]));
}

#[test]
fn each_name_a_container_reaches_this_machine_by_resolves_to_the_engine_host_gateway() {
    let asked = body(
        &Serve {
            reaching: vec!["conformance-download".to_owned(), "indexer".to_owned()],
            ..serve()
        },
        "lemonfiber-record-1-2-3",
    );
    assert_eq!(
        asked.host_config.and_then(|host| host.extra_hosts),
        Some(vec![
            "conformance-download:host-gateway".to_owned(),
            "indexer:host-gateway".to_owned()
        ])
    );
}

#[test]
fn a_service_listening_nowhere_publishes_nothing() {
    let quiet = Serve {
        listens: None,
        ..serve()
    };
    let asked = body(&quiet, "n");
    assert_eq!(asked.exposed_ports, None);
    assert_eq!(asked.host_config.and_then(|host| host.port_bindings), None);
}

#[test]
fn a_contract_port_is_published_on_loopback_beside_its_own_and_read_off_apart() {
    let contracted = Serve {
        contract: Some(8081),
        ..serve()
    };
    let asked = body(&contracted, "n");
    let mut exposed = asked.exposed_ports.clone().unwrap_or_default();
    exposed.sort();
    assert_eq!(exposed, vec!["8081/tcp".to_owned(), "8989/tcp".to_owned()]);
    let bound = asked
        .host_config
        .and_then(|host| host.port_bindings)
        .unwrap_or_default();
    for port in ["8081/tcp", "8989/tcp"] {
        assert!(
            bound
                .get(port)
                .is_some_and(|bindings| bindings.as_ref().is_some_and(|all| all
                    .iter()
                    .all(|one| one.host_ip.as_deref() == Some("127.0.0.1")))),
            "{port}: {bound:?}"
        );
    }
    let mut ports = inspected(vec![PortBinding {
        host_ip: Some("127.0.0.1".to_owned()),
        host_port: Some("49153".to_owned()),
    }]);
    if let Some(held) = ports
        .network_settings
        .as_mut()
        .and_then(|settings| settings.ports.as_mut())
    {
        held.insert(
            "8081/tcp".to_owned(),
            Some(vec![PortBinding {
                host_ip: Some("127.0.0.1".to_owned()),
                host_port: Some("49154".to_owned()),
            }]),
        );
    }
    let served = read_off(&ports, "c", "n", &contracted);
    assert_eq!((served.port, served.contract), (Some(49153), Some(49154)));
    assert_eq!(read_off(&ports, "c", "n", &serve()).contract, None);
}

#[test]
fn a_container_publishes_each_port_of_those_inside_it_on_loopback_alone() {
    let holding = Serve {
        holds: vec![8080],
        ..serve()
    };
    let asked = body(&holding, "n");
    let mut exposed = asked.exposed_ports.clone().unwrap_or_default();
    exposed.sort();
    assert_eq!(exposed, vec!["8080/tcp".to_owned(), "8989/tcp".to_owned()]);
    assert!(
        asked
            .host_config
            .and_then(|host| host.port_bindings)
            .and_then(|bound| bound.get("8080/tcp").cloned().flatten())
            .is_some_and(|all| all
                .iter()
                .all(|one| one.host_ip.as_deref() == Some("127.0.0.1")))
    );
}

#[test]
fn a_container_inside_another_joins_its_namespace_with_nothing_of_its_own() {
    let asked = inside(
        body(
            &Serve {
                reaching: vec!["indexer".to_owned()],
                inside: true,
                dns_search: vec![".".to_owned()],
                ..serve()
            },
            "lemonfiber-record-1-2-3",
        ),
        "holder",
    );
    assert_eq!(asked.networking_config, None);
    assert_eq!(asked.exposed_ports, None);
    let host = asked.host_config.unwrap_or_default();
    assert_eq!(host.network_mode.as_deref(), Some("container:holder"));
    assert_eq!(host.port_bindings, None);
    assert_eq!(host.extra_hosts, None);
    assert_eq!(host.dns_search, None);
    assert_eq!(host.cap_drop, Some(vec!["ALL".to_owned()]));
}

#[test]
fn a_container_resolves_names_under_each_search_domain_it_names_and_the_engine_s_otherwise() {
    let searched = body(
        &Serve {
            dns_search: vec![".".to_owned()],
            ..serve()
        },
        "n",
    );
    assert_eq!(
        searched.host_config.and_then(|host| host.dns_search),
        Some(vec![".".to_owned()])
    );
    let own = body(&serve(), "n");
    assert_eq!(own.host_config.and_then(|host| host.dns_search), None);
}

#[test]
fn a_network_is_read_as_the_first_pool_naming_both_a_subnet_and_a_gateway() {
    let pooled = |configs: Vec<IpamConfig>| NetworkInspect {
        ipam: Some(Ipam {
            config: Some(configs),
            ..Ipam::default()
        }),
        ..NetworkInspect::default()
    };
    let config = |subnet: &str, gateway: &str| IpamConfig {
        subnet: Some(subnet.to_owned()),
        gateway: Some(gateway.to_owned()),
        ..IpamConfig::default()
    };
    assert_eq!(
        pool(&pooled(vec![
            config("", "172.18.0.1"),
            config("172.19.0.0/16", "172.19.0.1"),
        ])),
        Some(("172.19.0.0/16".to_owned(), "172.19.0.1".to_owned()))
    );
    assert_eq!(pool(&pooled(vec![config("172.18.0.0/16", "")])), None);
    assert_eq!(pool(&NetworkInspect::default()), None);
}

fn inspected(ports: Vec<PortBinding>) -> ContainerInspectResponse {
    ContainerInspectResponse {
        config: Some(ContainerConfig {
            hostname: Some("4f1c2d3e5a6b".to_owned()),
            ..ContainerConfig::default()
        }),
        network_settings: Some(NetworkSettings {
            ports: Some(HashMap::from([("8989/tcp".to_owned(), Some(ports))])),
            networks: Some(HashMap::from([(
                "lemonfiber-record-1".to_owned(),
                EndpointSettings {
                    ip_address: Some("172.18.0.2".to_owned()),
                    global_ipv6_address: Some(String::new()),
                    mac_address: Some("02:42:ac:12:00:02".to_owned()),
                    ..EndpointSettings::default()
                },
            )])),
            ..NetworkSettings::default()
        }),
        ..ContainerInspectResponse::default()
    }
}

#[test]
fn what_a_started_container_is_known_by_and_where_loopback_reaches_it_is_read_off() {
    let served = read_off(
        &inspected(vec![
            PortBinding {
                host_ip: Some("0.0.0.0".to_owned()),
                host_port: Some("40000".to_owned()),
            },
            PortBinding {
                host_ip: Some("127.0.0.1".to_owned()),
                host_port: Some("49153".to_owned()),
            },
        ]),
        "4f1c2d3e5a6b7c8d",
        "lemonfiber-record-1",
        &serve(),
    );
    assert_eq!(served.container, "4f1c2d3e5a6b7c8d");
    assert_eq!(served.network, "lemonfiber-record-1");
    assert_eq!(served.hostname, "4f1c2d3e5a6b");
    assert_eq!(
        served.addresses,
        vec!["172.18.0.2".to_owned(), "02:42:ac:12:00:02".to_owned()]
    );
    assert_eq!(served.port, Some(49153));
    let unpublished = read_off(&inspected(Vec::new()), "c", "n", &serve());
    assert_eq!(unpublished.port, None);
    let wide_only = read_off(
        &inspected(vec![PortBinding {
            host_ip: Some("0.0.0.0".to_owned()),
            host_port: Some("40000".to_owned()),
        }]),
        "c",
        "n",
        &serve(),
    );
    assert_eq!(wide_only.port, None, "only the loopback interface is asked");
}

fn state(running: bool, health: Option<HealthStatusEnum>, exit: i64) -> ContainerInspectResponse {
    ContainerInspectResponse {
        state: Some(ContainerState {
            running: Some(running),
            exit_code: Some(exit),
            health: health.map(|status| Health {
                status: Some(status),
                ..Health::default()
            }),
            ..ContainerState::default()
        }),
        ..ContainerInspectResponse::default()
    }
}

#[test]
fn how_a_container_stands_is_its_own_health_where_it_has_one() {
    assert_eq!(stood(&state(true, None, 0)), Standing::Running);
    assert_eq!(
        stood(&state(true, Some(HealthStatusEnum::NONE), 0)),
        Standing::Running
    );
    assert_eq!(
        stood(&state(true, Some(HealthStatusEnum::STARTING), 0)),
        Standing::Starting
    );
    assert_eq!(
        stood(&state(true, Some(HealthStatusEnum::HEALTHY), 0)),
        Standing::Healthy
    );
    assert_eq!(
        stood(&state(true, Some(HealthStatusEnum::UNHEALTHY), 0)),
        Standing::Unhealthy
    );
    assert_eq!(
        stood(&state(false, Some(HealthStatusEnum::HEALTHY), 3)),
        Standing::Exited(3)
    );
    assert_eq!(
        stood(&ContainerInspectResponse::default()),
        Standing::Exited(-1)
    );
}

#[test]
fn only_a_network_named_as_these_are_and_older_than_any_recording_is_left_behind() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
    let fresh = named(now);
    assert!(fresh.starts_with("lemonfiber-record-10000-"), "{fresh}");
    let old = named(now - LEFT_BEHIND - Duration::from_secs(1));
    let edge = named(now - LEFT_BEHIND);
    let names = vec![
        fresh,
        old.clone(),
        edge,
        "lemonfiber-record-x-1-1".to_owned(),
        "bridge".to_owned(),
        "media_default".to_owned(),
    ];
    assert_eq!(left_behind(&names, now), vec![old]);
    assert!(left_behind(&names, SystemTime::UNIX_EPOCH).is_empty());
    let before = SystemTime::UNIX_EPOCH.checked_sub(Duration::from_secs(1));
    assert!(before.is_none_or(|before| left_behind(&names, before).is_empty()));
}

#[test]
fn the_machine_is_known_by_each_of_its_name_kernel_and_system_the_engine_names() {
    let info = SystemInfo {
        name: Some("orbstack".to_owned()),
        kernel_version: Some("7.0.14-orbstack".to_owned()),
        operating_system: Some(String::new()),
        ncpu: Some(8),
        ..SystemInfo::default()
    };
    assert_eq!(
        machine(&info),
        vec!["orbstack".to_owned(), "7.0.14-orbstack".to_owned()]
    );
    assert!(machine(&SystemInfo::default()).is_empty());
}

#[test]
fn a_device_passed_in_is_mapped_as_written_and_one_written_otherwise_is_not() {
    let mapped = device("/dev/net/tun:/dev/net/tun");
    assert_eq!(
        mapped.as_ref().and_then(|one| one.path_on_host.as_deref()),
        Some("/dev/net/tun")
    );
    assert_eq!(
        mapped
            .as_ref()
            .and_then(|one| one.path_in_container.as_deref()),
        Some("/dev/net/tun")
    );
    assert_eq!(
        mapped.and_then(|one| one.cgroup_permissions),
        Some("rwm".to_owned())
    );
    assert!(device("/dev/net/tun").is_none());
}

#[test]
fn a_container_is_given_each_device_written_as_the_engine_maps_it() {
    let asked = body(
        &Serve {
            devices: vec![
                "/dev/net/tun:/dev/net/tun".to_owned(),
                "/dev/dri".to_owned(),
            ],
            ..serve()
        },
        "lemonfiber-record-1-2-3",
    );

    let devices = asked
        .host_config
        .and_then(|host| host.devices)
        .unwrap_or_default();
    assert_eq!(
        devices
            .iter()
            .map(|one| (
                one.path_on_host.as_deref(),
                one.path_in_container.as_deref()
            ))
            .collect::<Vec<_>>(),
        vec![(Some("/dev/net/tun"), Some("/dev/net/tun"))]
    );
}

#[test]
fn a_command_health_is_the_containers_own_check_run_as_written_with_nothing_added() {
    let plain = body(&serve(), "lemonfiber-record-1-2-3");
    assert_eq!(plain.healthcheck, None);
    let checked = Serve {
        checked: Some(Checked {
            command: vec![
                "pg_isready".to_owned(),
                "-U".to_owned(),
                "trackarr".to_owned(),
            ],
            start_s: 120,
        }),
        ..serve()
    };
    let asked = body(&checked, "lemonfiber-record-1-2-3");
    let check = asked.healthcheck.clone().unwrap_or_default();

    assert_eq!(
        check.test,
        Some(vec![
            "CMD".to_owned(),
            "pg_isready".to_owned(),
            "-U".to_owned(),
            "trackarr".to_owned(),
        ]),
        "exec form: the engine starts the program itself, no shell"
    );
    assert_eq!(check.interval, Some(2_000_000_000));
    assert_eq!(check.timeout, Some(5_000_000_000));
    assert_eq!(check.retries, Some(3));
    assert_eq!(check.start_period, Some(120_000_000_000));
    assert_eq!(asked.env, plain.env, "the check is handed no environment");
    assert_eq!(asked.user, plain.user);
    assert_eq!(asked.cmd, plain.cmd);
}

fn checked_with(log: Option<Vec<HealthcheckResult>>) -> ContainerInspectResponse {
    ContainerInspectResponse {
        state: Some(ContainerState {
            running: Some(true),
            health: Some(Health {
                status: Some(HealthStatusEnum::UNHEALTHY),
                log,
                ..Health::default()
            }),
            ..ContainerState::default()
        }),
        ..ContainerInspectResponse::default()
    }
}

#[test]
fn what_the_last_run_of_its_own_check_wrote_is_said_with_how_it_exited() {
    let run = |exit_code: i64, output: &str| HealthcheckResult {
        exit_code: Some(exit_code),
        output: Some(output.to_owned()),
        ..HealthcheckResult::default()
    };
    let log = vec![
        run(2, "/var/run/postgresql:5432 - no response\n"),
        run(1, "/var/run/postgresql:5432 - rejecting connections\n"),
    ];

    assert_eq!(
        last_checked(&checked_with(Some(log))),
        "exited 1: /var/run/postgresql:5432 - rejecting connections"
    );
    assert_eq!(last_checked(&checked_with(None)), "");
    assert_eq!(last_checked(&checked_with(Some(Vec::new()))), "");
    assert_eq!(last_checked(&ContainerInspectResponse::default()), "");
    let unexited = HealthcheckResult {
        output: Some("timed out\n".to_owned()),
        ..HealthcheckResult::default()
    };
    assert_eq!(
        last_checked(&checked_with(Some(vec![unexited]))),
        "timed out"
    );
}
