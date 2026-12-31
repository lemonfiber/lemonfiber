//! A container engine that answers as a tunnel and a client behind it would.
//!
//! What it scripts is the VPN check's whole conversation: whether each container is up,
//! what address and country each reports, and how the tunnel's device answers being taken
//! down and put back, so the killswitch can be tested holding and leaking.

use async_trait::async_trait;
use lemonfiber_ports::docker::{
    Container, Engine, ExecOutput, Failure, Health, Lifecycle, LogLine, LogQuery, Stats,
};
use tokio::sync::mpsc::Receiver;

/// How one container should answer the check.
#[derive(Clone)]
pub struct Behavior {
    /// The compose service this behaviour is for.
    pub service: &'static str,
    /// Whether the container is up.
    pub running: bool,
    /// The public address it reports, or nothing where it reports none.
    pub address: Option<&'static str>,
    /// The country that address resolves to, where the test cares.
    pub country: Option<&'static str>,
    /// A different answer for a second address service, where the test is about
    /// the sources contradicting each other.
    pub second_opinion: Option<&'static str>,
    /// Whether an exec into it fails outright, rather than answering.
    pub exec_fails: bool,
}

impl Behavior {
    /// A container that is running, reporting this address where it is asked for one.
    #[must_use]
    pub fn up(service: &'static str, address: Option<&'static str>) -> Self {
        Self {
            service,
            running: true,
            address,
            country: None,
            second_opinion: None,
            exec_fails: false,
        }
    }
}

/// What a device that was taken down is like afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Returning {
    /// Down until it is put back up, and then with every route it had.
    Whole,
    /// Down until it is put back up, and then without its routes until they are put back.
    Bare,
    /// Up again at once, by the guard itself.
    Unasked,
}

/// How the client takes a command while the tunnel is down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// It runs it and answers.
    Answers,
    /// It never answers.
    Hangs,
    /// It cannot be asked at all.
    Refuses,
}

/// How the tunnel container answers being asked to take the device down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moving {
    /// The device goes down.
    Works,
    /// The command is refused.
    Refused,
    /// The device goes down, and the command never answers.
    Silent,
}

/// How the tunnel container answers being asked to put the device back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restore {
    /// The device comes back.
    Works,
    /// The command is refused.
    Fails,
    /// The command never answers at all.
    Silent,
}

/// How the tunnel container answers the killswitch test, and what the client
/// sees while the tunnel is down.
#[derive(Debug, Clone, Copy)]
pub struct Link {
    /// The device traffic to the internet leaves by, or nothing where there is no route.
    pub device: Option<&'static str>,
    /// How taking the device down is answered.
    pub moving: Moving,
    /// How putting the device back up is answered.
    pub restore: Restore,
    /// What the device is like once it was taken down.
    pub returning: Returning,
    /// What the client's address probe answers while the tunnel is down. `None`
    /// is traffic that stopped, which is the killswitch holding.
    pub leaks_as: Option<&'static str>,
    /// How the client takes a command while the tunnel is down.
    ///
    /// A container whose network went away with the tunnel can leave an exec waiting
    /// with nothing to answer it, which is the shape of hang that outlasts a budget.
    pub probe: Probe,
    /// How many seconds the route read takes, so a test can spend the budget before
    /// the tunnel is touched.
    pub route_takes: u64,
}

impl Link {
    /// A tunnel that drops and comes back, and a client whose traffic stops with
    /// it — the stack the killswitch is supposed to produce.
    #[must_use]
    pub const fn holding() -> Self {
        Self {
            device: Some("tun0"),
            moving: Moving::Works,
            restore: Restore::Works,
            returning: Returning::Whole,
            leaks_as: None,
            probe: Probe::Answers,
            route_takes: 0,
        }
    }
}

/// An engine that answers exec and list from a fixed script.
pub struct Fake {
    /// Whether the engine itself answers at all.
    pub reachable: bool,
    /// How each container answers, one entry per service.
    pub behaviors: Vec<Behavior>,
    /// How the killswitch probe is answered, where a test scripts it. Absent is
    /// an image with no `ip` in it.
    pub link: Option<Link>,
    /// Whether the tunnel device is down right now.
    pub dropped: std::sync::atomic::AtomicBool,
    /// Whether the routes went with the device and were not put back.
    pub unrouted: std::sync::atomic::AtomicBool,
    /// Whether a device that is not the one traffic leaves by was ever moved.
    pub misplaced: std::sync::atomic::AtomicBool,
    /// Whether the tunnel device has been taken down at any point in this run.
    ///
    /// Apart from `dropped` because the two answer different questions. A check
    /// that took the tunnel away and put it back leaves `dropped` false, so a test
    /// asking whether anything was disturbed would read that as nothing having
    /// happened — which is exactly the disturbance a run that may not act must not
    /// have caused.
    pub disturbed: std::sync::atomic::AtomicBool,
}

impl Fake {
    /// An engine answering with these behaviours, in the order they are given.
    #[must_use]
    pub fn new(behaviors: Vec<Behavior>) -> Self {
        Self {
            reachable: true,
            behaviors,
            link: None,
            dropped: std::sync::atomic::AtomicBool::new(false),
            unrouted: std::sync::atomic::AtomicBool::new(false),
            misplaced: std::sync::atomic::AtomicBool::new(false),
            disturbed: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// The same, answering the killswitch test as `link` says.
    #[must_use]
    pub fn linked(behaviors: Vec<Behavior>, link: Link) -> Self {
        Self {
            link: Some(link),
            ..Self::new(behaviors)
        }
    }

    /// Whether the tunnel device is currently down.
    #[must_use]
    pub fn is_dropped(&self) -> bool {
        self.dropped.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Whether the tunnel device was ever taken down, restored or not.
    #[must_use]
    pub fn was_dropped(&self) -> bool {
        self.disturbed.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// How long this `ip` command takes to answer, where the test slowed it down or
    /// stopped it answering at all.
    pub async fn dawdle(&self, argv: &[String]) {
        let Some(link) = self.link else { return };
        if argv.get(1).is_some_and(|arg| arg == "route") && link.route_takes > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(link.route_takes)).await;
        }
        if argv.last().is_some_and(|arg| arg == "up") && link.restore == Restore::Silent {
            std::future::pending::<()>().await;
        }
    }

    /// The tunnel container's answer to an `ip` command.
    #[must_use]
    pub fn answer_ip(&self, argv: &[String]) -> ExecOutput {
        let Some(link) = self.link else {
            // An image with no `ip` in it — a fork this test cannot be run against.
            return ExecOutput {
                status: Some(127),
                stdout: String::new(),
            };
        };
        let asks = |word: &str| argv.iter().any(|arg| arg == word);
        if asks("route") || asks("address") || asks("show") {
            return self.answer_read(link, argv);
        }
        self.misplaced.fetch_or(
            !link.device.is_some_and(asks),
            std::sync::atomic::Ordering::Relaxed,
        );
        let up = argv.last().is_some_and(|arg| arg == "up");
        if link.moving == Moving::Refused || (up && link.restore != Restore::Works) {
            return ExecOutput {
                status: Some(2),
                stdout: String::new(),
            };
        }
        self.dropped
            .store(!up, std::sync::atomic::Ordering::Relaxed);
        if !up {
            self.disturbed
                .store(true, std::sync::atomic::Ordering::Relaxed);
            self.unrouted.store(
                link.returning == Returning::Bare,
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        ExecOutput {
            status: Some(0),
            stdout: String::new(),
        }
    }

    /// The tunnel container's answer to an `ip` command that reads, or puts back a route or an
    /// address: the machine's own way out is the default route of the main table, and the
    /// tunnel's stands in a table of its own. Nothing through a device is held or put back
    /// while it is down.
    fn answer_read(&self, link: Link, argv: &[String]) -> ExecOutput {
        let asks = |word: &str| argv.iter().any(|arg| arg == word);
        let (dropped, relaxed) = (self.is_dropped(), std::sync::atomic::Ordering::Relaxed);
        if asks("replace") {
            if asks("route") && !dropped {
                self.unrouted.store(false, relaxed);
            }
            return ExecOutput {
                status: Some(if dropped { 2 } else { 0 }),
                stdout: String::new(),
            };
        }
        if asks("link") {
            let kind = if link.device == Some("eth0") {
                "BROADCAST,MULTICAST"
            } else {
                "POINTOPOINT,NOARP"
            };
            let up = if dropped && link.returning != Returning::Unasked {
                ""
            } else {
                ",UP,LOWER_UP"
            };
            return ExecOutput {
                status: Some(0),
                stdout: format!("3: <{kind}{up}> mtu 1320 \n"),
            };
        }
        if asks("route") && !asks("get") && !asks("table") {
            return ExecOutput {
                status: Some(0),
                stdout: "default via 172.18.0.1 dev eth0 \n".to_owned(),
            };
        }
        let device = link
            .device
            .filter(|_| !dropped && !self.unrouted.load(relaxed));
        let stdout = match device {
            Some(device) if asks("get") => {
                format!("192.0.2.1 dev {device} table 51820 src 10.8.0.2 uid 0 \n    cache \n")
            }
            Some(_) if asks("address") => "    inet6 fd00::2/128 scope global \n".to_owned(),
            Some(device) if asks("-6") => format!("default dev {device} metric 1024 pref medium\n"),
            Some(device) => format!(
                "default dev {device} table 51820 \ndefault via 172.18.0.1 dev eth0 \n\
                 local 10.8.0.2 dev {device} table local proto kernel scope host src 10.8.0.2 \n"
            ),
            None => String::new(),
        };
        ExecOutput {
            status: Some(0),
            stdout,
        }
    }
}

#[async_trait]
impl Engine for Fake {
    async fn list(&self, _project: &str) -> Result<Vec<Container>, Failure> {
        list(self, _project)
    }

    async fn exec(&self, container: &str, argv: &[String]) -> Result<ExecOutput, Failure> {
        exec(self, container, argv).await
    }

    async fn stats(&self, _project: &str) -> Result<Receiver<(String, Stats)>, Failure> {
        let (_sender, receiver) = tokio::sync::mpsc::channel(1);
        Ok(receiver)
    }

    async fn logs(
        &self,
        _project: &str,
        _services: &[String],
        _query: LogQuery,
    ) -> Result<Receiver<LogLine>, Failure> {
        let (_sender, receiver) = tokio::sync::mpsc::channel(1);
        Ok(receiver)
    }
}

/// How `Fake` answers `list`.
fn list(fake: &Fake, _project: &str) -> Result<Vec<Container>, Failure> {
    if !fake.reachable {
        return Err(Failure::Unreachable {
            reason: "no daemon".to_owned(),
        });
    }
    Ok(fake
        .behaviors
        .iter()
        .map(|behavior| Container {
            id: format!("id-{}", behavior.service),
            project: "lemonfiber".to_owned(),
            service: behavior.service.to_owned(),
            lifecycle: if behavior.running {
                Lifecycle::Running
            } else {
                Lifecycle::Exited
            },
            health: Health::None,
            published: Vec::new(),
            mounts: Vec::new(),
            exit: None,
            entry: None,
            networks: Vec::new(),
            inside: None,
            image_id: String::new(),
            one_off: false,
        })
        .collect())
}

/// The address service's one address, of the older family, which a lookup of the newer lists
/// written as one of its own.
fn looked_up(argv: &[String]) -> ExecOutput {
    let mapped = if argv.iter().any(|arg| arg == "ahostsv6") {
        "::ffff:"
    } else {
        ""
    };
    ExecOutput {
        status: Some(0),
        stdout: format!("{mapped}34.160.111.145  STREAM ifconfig.me\n"),
    }
}

/// How `Fake` answers `exec`.
async fn exec(fake: &Fake, container: &str, argv: &[String]) -> Result<ExecOutput, Failure> {
    let behavior = fake
        .behaviors
        .iter()
        .find(|behavior| format!("id-{}", behavior.service) == container && !behavior.exec_fails)
        .ok_or_else(|| Failure::NoSuchContainer {
            name: container.to_owned(),
        })?;
    if argv.first().is_some_and(|arg| arg == "ip") {
        fake.dawdle(argv).await;
        let answered = fake.answer_ip(argv);
        let silent = fake.link.is_some_and(|link| link.moving == Moving::Silent);
        if silent && argv.last().is_some_and(|arg| arg == "down") {
            std::future::pending::<()>().await;
        }
        return Ok(answered);
    }
    if argv.first().is_some_and(|arg| arg == "getent") {
        return Ok(looked_up(argv));
    }
    let wants_country = argv.last().is_some_and(|arg| arg.ends_with("/country-iso"));
    if wants_country {
        return Ok(ExecOutput {
            status: Some(0),
            stdout: behavior.country.unwrap_or_default().to_owned(),
        });
    }
    // A second address service, where the test gave one a different answer —
    // which is what a cached or misconfigured echo looks like from here.
    let asked_second = argv
        .last()
        .is_some_and(|arg| arg.contains("second.example"));
    // A client cut off with the tunnel can leave the exec waiting rather than
    // answering, where the test asks for that.
    let away = fake.link.filter(|_| fake.is_dropped());
    let away = away.filter(|_| behavior.service != "gluetun");
    match away.map_or(Probe::Answers, |link| link.probe) {
        Probe::Answers => {}
        Probe::Hangs => std::future::pending::<()>().await,
        Probe::Refuses => {
            return Err(Failure::NoSuchContainer {
                name: container.to_owned(),
            })
        }
    }
    // While the tunnel is down the client answers with whatever the test says
    // still gets out — nothing at all, where the killswitch holds.
    let address = if let Some(link) = away {
        link.leaks_as
    } else if asked_second {
        behavior.second_opinion.or(behavior.address)
    } else {
        behavior.address
    };
    match address {
        Some(address) => Ok(ExecOutput {
            status: Some(0),
            stdout: format!("{address}\n"),
        }),
        None => Ok(ExecOutput {
            status: Some(1),
            stdout: String::new(),
        }),
    }
}

#[cfg(test)]
mod tests;
