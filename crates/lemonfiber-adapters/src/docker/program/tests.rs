use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use bollard::container::LogOutput;
use bollard::models::{ContainerSummary, ContainerWaitResponse, MountType};
use lemonfiber_ports::program::{Bound, Handed, Joined, Run, Source, Unran};

use lemonfiber_ports::program::LEFT_BEHIND;

use super::{body, left_behind, read, status, uncreated, unstarted, PROOF_LABEL, STARTED_WITHIN};

fn run() -> Run {
    Run {
        image: "ghcr.io/recyclarr/recyclarr@sha256:9c6c".to_owned(),
        program: None,
        args: vec!["--version".to_owned()],
        env: vec!["TZ=UTC".to_owned()],
        handed: None,
        user: Some("1000:1000".to_owned()),
        security_opt: vec!["no-new-privileges:true".to_owned()],
        cap_drop: vec!["ALL".to_owned()],
        cap_add: Vec::new(),
        sysctls: std::collections::BTreeMap::new(),
        devices: Vec::new(),
        tmpfs: std::collections::BTreeMap::new(),
        pids_limit: 1024,
        read_only: true,
        memory: Some(256 * 1024 * 1024),
        bound: Some(Bound {
            source: Source::Directory(PathBuf::from("/tmp/copy")),
            target: "/config".to_owned(),
            read_only: false,
        }),
        within: Duration::from_secs(30),
        read_at_most: 8,
        network: Joined::Nothing,
        pull: false,
    }
}

#[test]
fn a_run_handed_a_volume_has_it_made_for_its_project_and_filled_from_the_image() {
    let handed = Run {
        bound: Some(Bound {
            source: Source::Volume {
                name: "lemonfiber_fence-abc".to_owned(),
                project: "lemonfiber".to_owned(),
                declared: "fence".to_owned(),
            },
            target: "/lemonfiber".to_owned(),
            read_only: true,
        }),
        ..run()
    };
    let config = body(&handed).host_config.unwrap_or_default();
    let mounts = config.mounts.unwrap_or_default();
    assert_eq!(mounts.len(), 1);
    let mount = mounts.first().cloned().unwrap_or_default();
    assert_eq!(mount.typ, Some(MountType::VOLUME));
    assert_eq!(mount.source.as_deref(), Some("lemonfiber_fence-abc"));
    assert_eq!(mount.target.as_deref(), Some("/lemonfiber"));
    assert_eq!(mount.read_only, Some(true));
    let options = mount.volume_options.clone().unwrap_or_default();
    assert_eq!(options.no_copy, None);
    let labels = options.labels.unwrap_or_default();
    assert_eq!(
        labels.get("com.docker.compose.project").map(String::as_str),
        Some("lemonfiber")
    );
    assert_eq!(
        labels.get("com.docker.compose.volume").map(String::as_str),
        Some("fence")
    );
}

#[test]
fn a_run_of_another_program_names_it_in_place_of_the_images_own() {
    assert_eq!(body(&run()).entrypoint, None);
    let other = Run {
        program: Some("iptables".to_owned()),
        ..run()
    };
    assert_eq!(body(&other).entrypoint, Some(vec!["iptables".to_owned()]));
}

#[test]
fn a_run_reading_the_hosts_addresses_joins_the_hosts_network_and_nothing_else_changes() {
    let host = Run {
        network: Joined::Host,
        ..run()
    };
    let asked = body(&host);
    assert_eq!(asked.network_disabled, Some(false));
    let config = asked.host_config.unwrap_or_default();
    assert_eq!(config.network_mode.as_deref(), Some("host"));
    assert_eq!(config.cap_drop, Some(vec!["ALL".to_owned()]));
    assert_eq!(config.readonly_rootfs, Some(true));
}

#[test]
fn a_run_reading_where_the_host_is_reached_is_given_its_name_and_no_network() {
    let named = Run {
        network: Joined::HostNamed("host.docker.internal".to_owned()),
        ..run()
    };
    let asked = body(&named);
    assert_eq!(asked.network_disabled, Some(false));
    let config = asked.host_config.unwrap_or_default();
    assert_eq!(config.network_mode.as_deref(), Some("none"));
    assert_eq!(
        config.extra_hosts,
        Some(vec!["host.docker.internal:host-gateway".to_owned()])
    );
    let nothing = body(&run()).host_config.unwrap_or_default();
    assert_eq!(nothing.extra_hosts, None);
}

#[test]
fn a_run_asking_a_service_inside_its_network_joins_that_containers_namespace_alone() {
    let inside = Run {
        network: Joined::Namespace("0f1e2d".to_owned()),
        ..run()
    };
    let asked = body(&inside);
    assert_eq!(asked.network_disabled, Some(false));
    let config = asked.host_config.unwrap_or_default();
    assert_eq!(config.network_mode.as_deref(), Some("container:0f1e2d"));
    assert_eq!(config.cap_drop, Some(vec!["ALL".to_owned()]));
    assert_eq!(config.readonly_rootfs, Some(true));
}

#[test]
fn a_proofs_container_has_no_network_no_shell_and_only_what_the_run_settled() {
    let asked = body(&run());
    assert_eq!(
        asked.image.as_deref(),
        Some("ghcr.io/recyclarr/recyclarr@sha256:9c6c")
    );
    assert_eq!(asked.cmd, Some(vec!["--version".to_owned()]));
    assert_eq!(asked.entrypoint, None);
    assert_eq!(asked.env, Some(vec!["TZ=UTC".to_owned()]));
    assert_eq!(asked.user.as_deref(), Some("1000:1000"));
    assert_eq!(asked.network_disabled, Some(true));
    assert_eq!(asked.tty, Some(false));
    assert_eq!(asked.open_stdin, Some(false));
    assert_eq!(asked.attach_stdin, Some(false));
    assert_eq!(asked.attach_stdout, Some(true));
    assert_eq!(asked.attach_stderr, Some(false));
    assert_eq!(
        asked.labels,
        Some(HashMap::from([(PROOF_LABEL.to_owned(), "run".to_owned())]))
    );
    assert!(asked
        .labels
        .iter()
        .flatten()
        .all(|(name, _)| !name.starts_with("com.docker.compose")));
    let host = asked.host_config.unwrap_or_default();
    assert_eq!(host.network_mode.as_deref(), Some("none"));
    assert_eq!(host.cap_drop, Some(vec!["ALL".to_owned()]));
    assert_eq!(host.cap_add, Some(Vec::new()));
    assert_eq!(
        host.security_opt,
        Some(vec!["no-new-privileges:true".to_owned()])
    );
    assert_eq!(host.pids_limit, Some(1024));
    assert_eq!(host.sysctls, Some(HashMap::new()));
    assert_eq!(host.readonly_rootfs, Some(true));
    assert_eq!(host.memory, Some(256 * 1024 * 1024));
    assert_eq!(host.privileged, Some(false));
    assert_eq!(
        host.log_config.and_then(|logs| logs.typ).as_deref(),
        Some("none")
    );
    assert_eq!(host.binds, None);
    assert_eq!(host.devices, None);
    assert_eq!(host.tmpfs, None);
    let mounts = host.mounts.unwrap_or_default();
    assert_eq!(mounts.len(), 1);
    let mount = mounts.into_iter().next().unwrap_or_default();
    assert_eq!(mount.typ, Some(MountType::BIND));
    assert_eq!(mount.source.as_deref(), Some("/tmp/copy"));
    assert_eq!(mount.target.as_deref(), Some("/config"));
    assert_eq!(mount.bind_options, None);
}

#[test]
fn what_a_run_is_handed_opens_its_standard_input_once_and_is_in_nothing_the_engine_is_asked() {
    let asked = body(&Run {
        handed: Some(Handed::of(b"a-secret".to_vec())),
        ..run()
    });
    assert_eq!(asked.attach_stdin, Some(true));
    assert_eq!(asked.open_stdin, Some(true));
    assert_eq!(asked.stdin_once, Some(true));
    assert!(!format!("{asked:?}").contains("a-secret"));
}

#[test]
fn a_run_that_reaches_outside_has_its_devices_and_what_it_holds_in_memory() {
    let asked = body(&Run {
        devices: vec!["/dev/net/tun:/dev/net/tun".to_owned()],
        tmpfs: [("/run".to_owned(), "exec".to_owned())].into(),
        network: Joined::Outside,
        ..run()
    });
    assert_eq!(asked.network_disabled, Some(false));
    let host = asked.host_config.unwrap_or_default();
    assert_eq!(host.network_mode.as_deref(), Some("bridge"));
    assert_eq!(host.extra_hosts, None);
    assert_eq!(
        host.tmpfs,
        Some(HashMap::from([("/run".to_owned(), "exec".to_owned())]))
    );
    let device = host.devices.unwrap_or_default().into_iter().next();
    assert_eq!(
        device
            .and_then(|device| device.path_in_container)
            .as_deref(),
        Some("/dev/net/tun")
    );
}

#[test]
fn a_run_starts_its_network_with_the_kernel_settings_it_is_given() {
    let setting = ("net.ipv4.ip_default_ttl".to_owned(), "1".to_owned());
    let asked = body(&Run {
        sysctls: std::iter::once(setting.clone()).collect(),
        ..run()
    });
    let host = asked.host_config.unwrap_or_default();
    assert_eq!(host.sysctls, Some(std::iter::once(setting).collect()));
}

#[test]
fn a_run_with_no_directory_mounts_nothing() {
    let bare = Run {
        bound: None,
        user: None,
        memory: None,
        ..run()
    };
    let asked = body(&bare);
    assert_eq!(asked.user, None);
    let host = asked.host_config.unwrap_or_default();
    assert_eq!(host.mounts, Some(Vec::new()));
    assert_eq!(host.memory, None);
}

fn refusal(status_code: u16, message: &str) -> bollard::errors::Error {
    bollard::errors::Error::DockerResponseServerError {
        status_code,
        message: message.to_owned(),
    }
}

#[test]
fn an_image_the_engine_does_not_hold_is_named_and_never_pulled() {
    assert_eq!(
        uncreated(&refusal(404, "No such image"), "a@sha256:b"),
        Unran::NoImage {
            image: "a@sha256:b".to_owned()
        }
    );
    assert_eq!(
        uncreated(&refusal(400, "bind source path does not exist"), "a"),
        Unran::Refused {
            reason: "bind source path does not exist".to_owned()
        }
    );
    assert!(matches!(
        uncreated(&bollard::errors::Error::RequestTimeoutError, "a"),
        Unran::Unreachable { .. }
    ));
}

#[test]
fn how_a_run_ended_is_read_whether_the_client_calls_it_a_failure_or_not() {
    assert_eq!(
        status(Ok(ContainerWaitResponse {
            status_code: 0,
            error: None
        })),
        Ok(0)
    );
    assert_eq!(
        status(Err(bollard::errors::Error::DockerContainerWaitError {
            error: String::new(),
            code: 2
        })),
        Ok(2)
    );
    assert!(matches!(
        status(Err(refusal(500, "gone"))),
        Err(Unran::Refused { reason }) if reason == "gone"
    ));
}

fn stdout(text: &str) -> LogOutput {
    LogOutput::StdOut {
        message: text.as_bytes().to_vec().into(),
    }
}

#[tokio::test]
async fn what_is_read_stops_at_the_bound_and_never_takes_standard_error() {
    let chunks = tokio_stream::iter(
        [
            stdout("v8.7"),
            LogOutput::StdErr {
                message: b"warning".to_vec().into(),
            },
            stdout(".3 (Branch)"),
            stdout("more"),
        ]
        .map(Ok::<_, bollard::errors::Error>),
    );
    let mut kept = Vec::new();
    read(chunks, &mut kept, 8).await;
    assert_eq!(kept, b"v8.7.3 (".to_vec());
}

fn summary(id: &str, created: i64, labelled: bool) -> ContainerSummary {
    let label = if labelled {
        PROOF_LABEL
    } else {
        "com.docker.compose.project"
    };
    ContainerSummary {
        id: Some(id.to_owned()),
        created: Some(created),
        labels: Some(HashMap::from([(label.to_owned(), "run".to_owned())])),
        ..ContainerSummary::default()
    }
}

#[test]
fn only_a_proofs_container_older_than_any_run_is_taken_for_one_left_behind() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10_000);
    let old = 10_000 - i64::try_from(LEFT_BEHIND.as_secs()).unwrap_or_default() - 1;
    let edge = 10_000 - i64::try_from(LEFT_BEHIND.as_secs()).unwrap_or_default();
    let listed = vec![
        summary("old", old, true),
        summary("running", 9_990, true),
        summary("edge", edge, true),
        summary("theirs", old, false),
    ];
    assert_eq!(left_behind(&listed, now), vec!["old".to_owned()]);
    assert_eq!(
        left_behind(&listed, SystemTime::UNIX_EPOCH - Duration::from_secs(1)),
        Vec::<String>::new()
    );
}

#[test]
fn a_start_the_engine_did_not_finish_in_time_is_said_as_one_and_not_as_a_refusal() {
    assert_eq!(
        unstarted(bollard::errors::Error::RequestTimeoutError),
        Unran::Unstarted {
            seconds: STARTED_WITHIN.as_secs()
        }
    );
    assert_eq!(
        Unran::Unstarted { seconds: 120 }.to_string(),
        "the container engine did not start the container within 120 seconds"
    );
    assert!(matches!(
        unstarted(bollard::errors::Error::DockerResponseServerError {
            status_code: 500,
            message: "no such network".to_owned(),
        }),
        Unran::Refused { reason } if reason.contains("no such network")
    ));
}
