//! Whether Docker names the engine's version as one that lets other machines on the local
//! network reach a port published to this machine alone.

use std::sync::Arc;

use async_trait::async_trait;
use serde::Deserialize;

use super::{Category, Check, Finding, Verdict};
use crate::error::codes::env::LOOPBACK_REACHED;
use crate::error::{Problem, Remedy, State};
use crate::platform::engine_is_desktop;
use crate::ports::docker::Target;
use crate::ports::Runner;

/// The check's stable identifier.
pub(crate) const CHECK: &str = "environment.loopback";

/// What the check is called in front of the operator.
const TITLE: &str = "Ports kept to this machine";

/// What Docker's own engine calls its part of the server, which no other engine does.
const DOCKERS: &str = "Engine";

/// What the engine of Docker Desktop calls the system it runs on.
const DESKTOP: &str = "Docker Desktop";

/// The release that has every fix, which people are sent to.
const CURED: &str = "28.3.3";

/// How a pre-release is written behind a version's numbers.
const BEFORE_RELEASE: [&str; 3] = ["alpha", "beta", "rc"];

/// A version by its numbers, a pre-release before its release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    numbers: (u32, u32, u32),
    released: bool,
}

impl Version {
    /// The release of these numbers.
    const fn release(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            numbers: (major, minor, patch),
            released: true,
        }
    }

    /// The version `text` starts with, where it starts with the numbers of one. All zeros, as a
    /// build from no release is numbered, are none.
    fn read(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches('v');
        let end = text
            .find(|one: char| !one.is_ascii_digit() && one != '.')
            .unwrap_or(text.len());
        let (numbers, suffix) = text.split_at(end);
        let mut parts = numbers.trim_end_matches('.').split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next()?.parse().ok()?;
        let patch = parts.next().map_or(Some(0), |patch| patch.parse().ok())?;
        let suffix = suffix
            .trim_start_matches(|one: char| !one.is_ascii_alphanumeric())
            .to_ascii_lowercase();
        ((major, minor, patch) != (0, 0, 0)).then(|| Self {
            numbers: (major, minor, patch),
            released: !BEFORE_RELEASE.iter().any(|one| suffix.starts_with(one)),
        })
    }
}

/// A range of versions Docker names, from `from` up to but not with `until`.
struct Named {
    from: Version,
    until: Version,
    /// Whether it holds only where the engine works through firewalld.
    firewalld: bool,
    /// What Docker says of it.
    said: &'static str,
    /// Where Docker says it.
    page: &'static str,
}

const NAMED: [Named; 2] = [
    Named {
        from: Version {
            numbers: (0, 0, 0),
            released: false,
        },
        until: Version::release(28, 0, 0),
        firewalld: false,
        said: "Docker says that with versions before 28.0.0, another machine on the same local \
               network can reach ports published to 127.0.0.1, which are meant for this machine \
               alone.",
        page: "https://docs.docker.com/engine/network/port-publishing/",
    },
    Named {
        from: Version::release(28, 2, 0),
        until: Version::release(28, 3, 3),
        firewalld: true,
        said: "Docker says that with versions 28.2.0 up to 28.3.2, once firewalld has reloaded \
               its rules, another machine on the same local network can reach ports published to \
               127.0.0.1, which are meant for this machine alone (CVE-2025-54388). This Docker \
               works through firewalld.",
        page: "https://github.com/moby/moby/security/advisories/GHSA-x4rx-4gw3-53p4",
    },
];

/// What the engine says of itself when it is asked for its version.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Server {
    version: String,
    components: Option<Vec<Component>>,
}

/// One part of the engine, by its name.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Component {
    name: String,
}

/// What the engine says of the machine it runs on.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Info {
    operating_system: Option<String>,
    security_options: Option<Vec<String>>,
    firewall_backend: Option<Backend>,
}

/// What the engine writes its firewall rules through.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Backend {
    driver: String,
}

/// Whether what the stack publishes to this machine alone is kept to it by the engine.
pub struct ExposureCheck {
    runner: Arc<dyn Runner>,
    target: Target,
    /// Each service published on this machine alone, by the name people know it by.
    alone: Vec<String>,
}

impl ExposureCheck {
    /// A check of the engine `target` names, over the services published on this machine
    /// `alone`.
    #[must_use]
    pub fn new(runner: Arc<dyn Runner>, target: Target, alone: Vec<String>) -> Self {
        Self {
            runner,
            target,
            alone,
        }
    }

    /// The warning, where Docker's words hold for this engine.
    pub(crate) async fn warned(&self) -> Option<Problem> {
        match ran(self).await {
            Verdict::Warn(problem) => Some(problem),
            _ => None,
        }
    }

    /// What the engine answers `asked` with, where it can be read.
    async fn told<T: for<'de> Deserialize<'de>>(&self, asked: &str, format: &str) -> Option<T> {
        let mut argv = self.target.command();
        argv.extend([asked, "--format", format].map(str::to_owned));
        let output = self.runner.run(&argv).await.ok()?;
        serde_json::from_str(&output.stdout).ok()
    }
}

#[async_trait]
impl Check for ExposureCheck {
    fn category(&self) -> Category {
        Category::Environment
    }

    async fn run(&self) -> Vec<Finding> {
        vec![Finding::in_category(
            Category::Environment,
            CHECK,
            TITLE,
            ran(self).await,
        )]
    }
}

fn skipped(reason: &str) -> Verdict {
    Verdict::Skipped {
        reason: reason.to_owned(),
    }
}

/// What Docker says of the engine's version, where it says anything that holds for it.
async fn ran(check: &ExposureCheck) -> Verdict {
    if check.alone.is_empty() {
        return skipped("nothing of the stack is published on this machine alone");
    }
    let Some(server) = check.told::<Server>("version", "{{json .Server}}").await else {
        return skipped("the engine did not say its version");
    };
    let components = server.components.unwrap_or_default();
    if !components.iter().any(|one| one.name == DOCKERS) {
        return skipped("the engine does not say it is Docker's");
    }
    let Some(version) = Version::read(&server.version) else {
        return skipped("the version the engine says could not be read");
    };
    let in_range = |one: &&Named| one.from <= version && version < one.until;
    let Some(named) = NAMED.iter().find(in_range) else {
        return Verdict::Pass {
            note: Some(server.version),
        };
    };
    let info = check.told::<Info>("info", "{{json .}}").await;
    let Some((info, system)) = info.and_then(|mut info| {
        let system = info.operating_system.take()?;
        (!system.is_empty()).then_some((info, system))
    }) else {
        return skipped("the engine did not say what it runs on");
    };
    let options = info.security_options.unwrap_or_default();
    if system.starts_with(DESKTOP)
        || engine_is_desktop(&check.target)
        || options.iter().any(|one| one.contains("name=rootless"))
    {
        return skipped("Docker does not say this of Docker Desktop or of a rootless engine");
    }
    if named.firewalld {
        match info.firewall_backend {
            None => return skipped("the engine does not say whether it works through firewalld"),
            Some(backend) if !backend.driver.contains("firewalld") => {
                return Verdict::Pass {
                    note: Some(server.version),
                };
            }
            Some(_) => {}
        }
    }
    Verdict::Warn(problem(&server.version, named, &check.alone))
}

/// The warning for the engine `version`, of which Docker says what `named` holds, naming the
/// services `alone`.
fn problem(version: &str, named: &Named, alone: &[String]) -> Problem {
    Problem::new(
        LOOPBACK_REACHED,
        format!(
            "Docker {version} is a version Docker says may let other machines on your local \
             network reach services meant for this machine alone"
        ),
        format!(
            "{} For that, somebody has to set up a route to this machine on purpose, on a \
             machine in the same local network. This is what Docker says of the version, not \
             something found on this machine: your system may have put the fix into an older \
             version. Published on this machine alone: {}.",
            named.said,
            alone.join(", ")
        ),
        Remedy::new(format!("Update Docker to {CURED} or later")).with_detail(named.page),
    )
    .in_state(State::Guided)
}

#[cfg(test)]
mod tests;
