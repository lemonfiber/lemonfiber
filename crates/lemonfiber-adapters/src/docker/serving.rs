//! Serving an image as its service runs, through the engine API: a network of its own,
//! a container on it with its one port on the loopback interface, read, and removed.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use bollard::container::LogOutput;
use bollard::models::{
    ContainerCreateBody, ContainerInspectResponse, DeviceMapping, EndpointSettings,
    HealthStatusEnum, HostConfig, Mount, MountType, NetworkCreateRequest, NetworkingConfig,
    PortBinding, SystemInfo,
};
use bollard::query_parameters::{
    ListNetworksOptionsBuilder, LogsOptionsBuilder, RemoveContainerOptionsBuilder,
};
use bollard::Docker;
use tokio_stream::StreamExt as _;

use lemonfiber_ports::program::{Unran, LEFT_BEHIND};
use lemonfiber_ports::serving::{Network, Serve, Served, Standing, SCRATCH};

use super::program::{launched, refused, uncreated, PROOF_LABEL};
use super::Daemon;
pub(super) use checking::checked;
use checking::health_check;

/// What every network this starts is named beginning with, before the moment it was made.
const NAMED: &str = "lemonfiber-record-";

/// The interface the one port is published on.
const LOOPBACK: &str = "127.0.0.1";

/// What the engine resolves to the machine it runs containers for.
const HOST_GATEWAY: &str = "host-gateway";

/// Told apart across the networks one process makes.
static COUNTED: AtomicU64 = AtomicU64::new(0);

/// Make a network and serve `serve` on it, removing both where the container cannot start.
pub(super) async fn served(daemon: &Daemon, serve: &Serve) -> Result<Served, Unran> {
    let network = networked(daemon).await?;
    let started = on(daemon, &network, serve).await;
    if started.is_err() {
        network_removed(daemon, &network).await;
    }
    started
}

/// What the engine says of the machine it runs on, as [`machine`] reads it.
pub(super) async fn beneath(daemon: &Daemon) -> Result<Vec<String>, Unran> {
    let said = engine(daemon).await?.info().await;
    said.map(|info| machine(&info))
        .map_err(|error| refused(&error))
}

/// Make a network of its own, with nothing on it, read back as the engine made it, or
/// removed again where the engine names no subnet and gateway for it.
pub(super) async fn networked(daemon: &Daemon) -> Result<Network, Unran> {
    let docker = engine(daemon).await?;
    let machine = beneath(daemon).await?;
    super::program::swept(docker).await;
    swept(docker, SystemTime::now()).await;
    let name = named(SystemTime::now());
    docker
        .create_network(NetworkCreateRequest {
            name: name.clone(),
            driver: Some("bridge".to_owned()),
            internal: Some(false),
            attachable: Some(false),
            labels: Some(labelled()),
            ..NetworkCreateRequest::default()
        })
        .await
        .map_err(|error| refused(&error))?;
    let addressed = docker
        .inspect_network(&name, None)
        .await
        .map_err(|error| refused(&error))
        .and_then(|inspected| {
            pool(&inspected).ok_or_else(|| Unran::Refused {
                reason: format!("the engine named no subnet and gateway for network {name}"),
            })
        });
    match addressed {
        Ok((subnet, gateway)) => Ok(Network {
            name,
            subnet,
            gateway,
            machine,
        }),
        Err(unran) => {
            let _ = docker.remove_network(&name).await;
            Err(unran)
        }
    }
}

/// The subnet and gateway of the first address pool the engine names for `inspected`,
/// where it names both.
pub(super) fn pool(inspected: &bollard::models::NetworkInspect) -> Option<(String, String)> {
    inspected
        .ipam
        .as_ref()
        .and_then(|ipam| ipam.config.as_ref())
        .into_iter()
        .flatten()
        .find_map(|config| {
            config
                .subnet
                .clone()
                .zip(config.gateway.clone())
                .filter(|(subnet, gateway)| !subnet.is_empty() && !gateway.is_empty())
        })
}

/// Serve `serve` on `network`, made by [`networked`].
pub(super) async fn on(daemon: &Daemon, network: &Network, serve: &Serve) -> Result<Served, Unran> {
    let docker = engine(daemon).await?;
    started(docker, serve, &network.name, network.machine.clone()).await
}

/// Take `network` off the engine, once nothing is on it.
pub(super) async fn network_removed(daemon: &Daemon, network: &Network) {
    if let Ok(docker) = engine(daemon).await {
        let _ = docker.remove_network(&network.name).await;
    }
}

/// Serve `serve` on the network `served` is on, or inside `served`'s network namespace
/// where it runs inside, read where `served` publishes its ports.
pub(super) async fn beside(
    daemon: &Daemon,
    served: &Served,
    serve: &Serve,
) -> Result<Served, Unran> {
    let docker = engine(daemon).await?;
    if !serve.inside {
        return started(docker, serve, &served.network, served.machine.clone()).await;
    }
    let container = docker
        .create_container(
            None,
            inside(body(serve, &served.network), &served.container),
        )
        .await
        .map_err(|error| uncreated(&error, &serve.image))?
        .id;
    let holder = match launched(docker, &container).await {
        Ok(()) => docker
            .inspect_container(&served.container, None)
            .await
            .map_err(|error| refused(&error)),
        Err(unstarted) => Err(unstarted),
    };
    match holder {
        Ok(holder) => Ok(Served {
            machine: served.machine.clone(),
            ..read_off(&holder, &container, &served.network, serve)
        }),
        Err(unran) => {
            let options = RemoveContainerOptionsBuilder::default()
                .force(true)
                .v(true)
                .build();
            let _ = docker.remove_container(&container, Some(options)).await;
            Err(unran)
        }
    }
}

/// `body` run inside `holder`'s network namespace: no network, published port or name of
/// its own, which the engine refuses beside a namespace it joins.
pub(super) fn inside(body: ContainerCreateBody, holder: &str) -> ContainerCreateBody {
    ContainerCreateBody {
        networking_config: None,
        exposed_ports: None,
        host_config: body.host_config.map(|host| HostConfig {
            network_mode: Some(format!("container:{holder}")),
            port_bindings: None,
            extra_hosts: None,
            dns_search: None,
            ..host
        }),
        ..body
    }
}

/// One container for `serve` on `network`, started and read, or removed where it could
/// not be.
async fn started(
    docker: &Docker,
    serve: &Serve,
    network: &str,
    machine: Vec<String>,
) -> Result<Served, Unran> {
    let container = docker
        .create_container(None, body(serve, network))
        .await
        .map_err(|error| uncreated(&error, &serve.image))?
        .id;
    let inspected = match launched(docker, &container).await {
        Ok(()) => docker
            .inspect_container(&container, None)
            .await
            .map_err(|error| refused(&error)),
        Err(unstarted) => Err(unstarted),
    };
    match inspected {
        Ok(inspected) => Ok(Served {
            machine,
            ..read_off(&inspected, &container, network, serve)
        }),
        Err(unran) => {
            gone(docker, &container, network).await;
            Err(unran)
        }
    }
}

/// How the container stands now.
pub(super) async fn standing(daemon: &Daemon, served: &Served) -> Result<Standing, Unran> {
    let docker = engine(daemon).await?;
    let inspected = docker
        .inspect_container(&served.container, None)
        .await
        .map_err(|error| refused(&error))?;
    Ok(stood(&inspected))
}

/// The last `lines` lines the container wrote, both streams together.
pub(super) async fn logged(daemon: &Daemon, served: &Served, lines: usize) -> String {
    let Ok(docker) = engine(daemon).await else {
        return String::new();
    };
    let options = LogsOptionsBuilder::default()
        .stdout(true)
        .stderr(true)
        .follow(false)
        .tail(&lines.to_string())
        .build();
    let mut stream = docker.logs(&served.container, Some(options));
    let mut text = Vec::new();
    while let Some(Ok(chunk)) = stream.next().await {
        if let LogOutput::StdOut { message } | LogOutput::StdErr { message } = chunk {
            text.extend_from_slice(&message);
        }
    }
    String::from_utf8_lossy(&text).into_owned()
}

/// Take the container off the engine, and its network once nothing else is on it.
pub(super) async fn removed(daemon: &Daemon, served: &Served) {
    if let Ok(docker) = engine(daemon).await {
        gone(docker, &served.container, &served.network).await;
    }
}

/// The engine's client, or why it could not be reached.
async fn engine(daemon: &Daemon) -> Result<&Docker, Unran> {
    daemon.client().await.map_err(|failure| Unran::Unreachable {
        reason: failure.to_string(),
    })
}

/// The labels every network and container this starts carries.
fn labelled() -> HashMap<String, String> {
    HashMap::from([(PROOF_LABEL.to_owned(), "record".to_owned())])
}

/// A fresh network's name, carrying the moment it was made.
pub(super) fn named(now: SystemTime) -> String {
    let since = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    format!(
        "{NAMED}{since}-{}-{}",
        std::process::id(),
        COUNTED.fetch_add(1, Ordering::Relaxed)
    )
}

/// The port as the engine keys it.
fn keyed(listens: u16) -> String {
    format!("{listens}/tcp")
}

/// What the engine is asked to create for `serve`, on `network`.
pub(super) fn body(serve: &Serve, network: &str) -> ContainerCreateBody {
    let ports: Vec<u16> = serve
        .listens
        .into_iter()
        .chain(serve.contract)
        .chain(serve.holds.iter().copied())
        .collect();
    let published = (!ports.is_empty()).then(|| {
        ports
            .iter()
            .map(|port| {
                (
                    keyed(*port),
                    Some(vec![PortBinding {
                        host_ip: Some(LOOPBACK.to_owned()),
                        host_port: Some(String::new()),
                    }]),
                )
            })
            .collect::<HashMap<_, _>>()
    });
    ContainerCreateBody {
        networking_config: Some(NetworkingConfig {
            endpoints_config: Some(HashMap::from([(
                network.to_owned(),
                EndpointSettings {
                    aliases: Some(vec![serve.alias.clone()]),
                    ..EndpointSettings::default()
                },
            )])),
        }),
        image: Some(serve.image.clone()),
        env: Some(serve.env.clone()),
        cmd: (!serve.command.is_empty()).then(|| serve.command.clone()),
        healthcheck: serve.checked.as_ref().map(health_check),
        user: serve.user.clone(),
        attach_stdin: Some(false),
        tty: Some(false),
        open_stdin: Some(false),
        exposed_ports: (!ports.is_empty()).then(|| ports.iter().map(|port| keyed(*port)).collect()),
        labels: Some(labelled()),
        host_config: Some(HostConfig {
            network_mode: Some(network.to_owned()),
            port_bindings: published,
            extra_hosts: (!serve.reaching.is_empty()).then(|| {
                serve
                    .reaching
                    .iter()
                    .map(|name| format!("{name}:{HOST_GATEWAY}"))
                    .collect()
            }),
            dns_search: (!serve.dns_search.is_empty()).then(|| serve.dns_search.clone()),
            security_opt: Some(serve.security_opt.clone()),
            cap_drop: Some(serve.cap_drop.clone()),
            cap_add: Some(serve.cap_add.clone()),
            pids_limit: Some(serve.pids_limit),
            readonly_rootfs: Some(serve.read_only),
            memory: serve.memory,
            devices: (!serve.devices.is_empty())
                .then(|| serve.devices.iter().filter_map(|one| device(one)).collect()),
            privileged: Some(false),
            publish_all_ports: Some(false),
            tmpfs: Some(
                serve
                    .tmpfs
                    .iter()
                    .map(|path| (path.clone(), SCRATCH.to_owned()))
                    .collect(),
            ),
            mounts: Some(
                serve
                    .binds
                    .iter()
                    .map(|bound| Mount {
                        typ: Some(MountType::BIND),
                        source: Some(bound.source.display().to_string()),
                        target: Some(bound.target.clone()),
                        read_only: Some(bound.read_only),
                        ..Mount::default()
                    })
                    .collect(),
            ),
            ..HostConfig::default()
        }),
        ..ContainerCreateBody::default()
    }
}

/// What the engine says of a started container: its name, its addresses and where the
/// loopback interface reaches its port and its contract port.
pub(super) fn read_off(
    inspected: &ContainerInspectResponse,
    container: &str,
    network: &str,
    serve: &Serve,
) -> Served {
    let settings = inspected.network_settings.as_ref();
    let addresses = settings
        .and_then(|settings| settings.networks.as_ref())
        .map(|networks| {
            networks
                .values()
                .flat_map(|endpoint| {
                    [
                        &endpoint.ip_address,
                        &endpoint.global_ipv6_address,
                        &endpoint.mac_address,
                    ]
                })
                .flatten()
                .filter(|address| !address.is_empty())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let on_loopback = |inside: u16| {
        settings
            .and_then(|settings| settings.ports.as_ref())
            .and_then(|ports| ports.get(&keyed(inside)))
            .and_then(Option::as_ref)
            .and_then(|bindings| {
                bindings
                    .iter()
                    .filter(|binding| binding.host_ip.as_deref() == Some(LOOPBACK))
                    .find_map(|binding| binding.host_port.as_deref()?.parse().ok())
            })
    };
    let port = serve.listens.and_then(on_loopback);
    let contract = serve.contract.and_then(on_loopback);
    Served {
        container: container.to_owned(),
        network: network.to_owned(),
        hostname: inspected
            .config
            .as_ref()
            .and_then(|config| config.hostname.clone())
            .unwrap_or_default(),
        addresses,
        machine: Vec::new(),
        port,
        contract,
    }
}

/// What the engine says of the machine it runs on: its name, kernel version and operating
/// system, each that it names.
pub(super) fn machine(info: &SystemInfo) -> Vec<String> {
    [&info.name, &info.kernel_version, &info.operating_system]
        .into_iter()
        .flatten()
        .filter(|said| !said.is_empty())
        .cloned()
        .collect()
}

/// How an inspected container stands.
pub(super) fn stood(inspected: &ContainerInspectResponse) -> Standing {
    let Some(state) = inspected.state.as_ref() else {
        return Standing::Exited(-1);
    };
    if state.running != Some(true) {
        return Standing::Exited(state.exit_code.unwrap_or(-1));
    }
    match state.health.as_ref().and_then(|health| health.status) {
        Some(HealthStatusEnum::STARTING) => Standing::Starting,
        Some(HealthStatusEnum::HEALTHY) => Standing::Healthy,
        Some(HealthStatusEnum::UNHEALTHY) => Standing::Unhealthy,
        _ => Standing::Running,
    }
}

/// Take a container off the engine, and its network once nothing else is on it.
async fn gone(docker: &Docker, container: &str, network: &str) {
    let options = RemoveContainerOptionsBuilder::default()
        .force(true)
        .v(true)
        .build();
    let _ = docker.remove_container(container, Some(options)).await;
    let _ = docker.remove_network(network).await;
}

/// Remove every network a recording before this one left behind; their containers go
/// with the sweep every proof's run makes.
async fn swept(docker: &Docker, now: SystemTime) {
    let filters = HashMap::from([("label".to_owned(), vec![PROOF_LABEL.to_owned()])]);
    let options = ListNetworksOptionsBuilder::default()
        .filters(&filters)
        .build();
    let Ok(listed) = docker.list_networks(Some(options)).await else {
        return;
    };
    let names: Vec<String> = listed
        .into_iter()
        .filter_map(|network| network.name)
        .collect();
    for name in left_behind(&names, now) {
        let _ = docker.remove_network(&name).await;
    }
}

/// Every network named as this names them, made longer ago than any recording lasts.
pub(super) fn left_behind(names: &[String], now: SystemTime) -> Vec<String> {
    let Ok(since) = now.duration_since(SystemTime::UNIX_EPOCH) else {
        return Vec::new();
    };
    let before = since.saturating_sub(LEFT_BEHIND).as_secs();
    names
        .iter()
        .filter(|name| {
            name.strip_prefix(NAMED)
                .and_then(|rest| rest.split('-').next())
                .and_then(|made| made.parse::<u64>().ok())
                .is_some_and(|made| made < before)
        })
        .cloned()
        .collect()
}

/// The device `passed`, written `host:container`, as the engine maps it: read, written and
/// made by the container, and nothing where it is not written that way.
fn device(passed: &str) -> Option<DeviceMapping> {
    let (host, container) = passed.split_once(':')?;
    Some(DeviceMapping {
        path_on_host: Some(host.to_owned()),
        path_in_container: Some(container.to_owned()),
        cgroup_permissions: Some(DEVICE_ACCESS.to_owned()),
    })
}

/// What a container may do with a device passed into it.
const DEVICE_ACCESS: &str = "rwm";

mod checking;
#[cfg(test)]
mod tests;
