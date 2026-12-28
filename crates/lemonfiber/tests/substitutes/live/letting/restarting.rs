//! The engine started again while the plugin runs, as after a restart of the machine: what its
//! adapter's network reaches from the first moment anything runs in it, asked without pause.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Read as _};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use serde::Deserialize;

use super::super::core::Core;
use super::super::guarding::docker;
use super::super::waited_every;
use super::{
    container, Reached, ADAPTER, FENCE, FORMS, LOOKING, NEIGHBOUR, OUTSIDE, TOOLS, WITHIN,
};

/// What asks from inside each network.
const ASKING: &str = include_str!("asking.py");

/// The container beside the stack, behind no fence, which shows that a gap would be seen.
const BESIDE: &str = "lemonfiber-arm-beside";

/// How long the asking goes on once the adapter runs again.
const AFTER: Duration = Duration::from_secs(20);

/// One process of a container, as it was first seen under each name.
#[derive(Debug, Deserialize)]
struct Seen {
    at: f64,
    container: String,
    #[serde(default)]
    command: String,
    #[serde(default)]
    network: String,
}

/// What one target answered in one network.
#[derive(Debug, Deserialize)]
struct Told {
    asked: u64,
    taken: u64,
    first: Option<f64>,
    last: Option<f64>,
    refused: BTreeMap<String, u64>,
}

/// One network a container had.
#[derive(Debug, Deserialize)]
struct Network {
    container: String,
    entered: f64,
    told: Option<BTreeMap<String, Told>>,
}

/// Everything the asking saw.
#[derive(Debug, Deserialize)]
struct Asked {
    seen: Vec<Seen>,
    networks: BTreeMap<String, Network>,
}

/// Restart the engine and hold what the adapter's network reached while the adapter ran in it,
/// from before the restart until after it ran again, to the core alone where `open` and to
/// nothing otherwise, saying how long that network was open before it ran. Each fault, `when`.
pub(super) fn restarted(
    core: &Core,
    root: &Path,
    reached: &Reached,
    (open, when): (bool, &str),
) -> Vec<String> {
    let asking = Asking::begun(root, reached);
    let again = Command::new("sudo")
        .args(["-n", "systemctl", "restart", "docker"])
        .status();
    assert!(
        again.as_ref().is_ok_and(std::process::ExitStatus::success),
        "{again:?}"
    );
    let mut faults = Vec::new();
    let itself = waited_every(WITHIN, LOOKING, || container(ADAPTER).is_some());
    if !itself {
        faults.push(format!("the adapter did not come back by itself {when}"));
        println!("{}", core.run(&["up", FORMS[0]], "").printed);
    }
    std::thread::sleep(AFTER);
    println!("==== {when} ====\n{}", stood());
    let asked = asking.ended();
    faults.extend(
        asked
            .faults(open)
            .into_iter()
            .map(|one| format!("{one} {when}")),
    );
    println!("{}\nfaults {when}: {faults:#?}", asked.opened(open));
    faults
}

/// How the adapter and its fence stand, and what the engine said of starting them.
fn stood() -> String {
    let told = [ADAPTER, FENCE].map(|one| {
        docker(&[
            "ps", "--all", "--no-trunc", "--filter",
            &format!("label=com.docker.compose.service={one}"),
            "--format", "{{.ID}}",
        ])
        .and_then(|id| {
            docker(&[
                "inspect",
                "--format",
                "{{.Name}} {{json .State}} restarts={{.RestartCount}} policy={{.HostConfig.RestartPolicy.Name}}",
                &id,
            ])
        })
        .unwrap_or_else(|why| why)
    });
    let journal = Command::new("sudo")
        .args([
            "-n",
            "journalctl",
            "--unit",
            "docker",
            "--since",
            "-4min",
            "--no-pager",
        ])
        .output()
        .map(|said| String::from_utf8_lossy(&said.stdout).into_owned())
        .unwrap_or_default();
    let failed: Vec<&str> = journal
        .lines()
        .filter(|line| line.contains("level=error") || line.contains("network namespace"))
        .collect();
    format!("{}\n{}", told.join("\n"), failed.join("\n"))
}

/// What asks from inside each network, until it is ended.
struct Asking {
    child: Child,
    said: BufReader<std::process::ChildStdout>,
    ended: std::path::PathBuf,
}

impl Asking {
    /// Asking from inside the networks of the adapter, its fence and one container beside them.
    fn begun(root: &Path, reached: &Reached) -> Self {
        let _ = docker(&["rm", "--force", BESIDE]);
        let beside = docker(&[
            "run",
            "--detach",
            "--name",
            BESIDE,
            "--restart",
            "unless-stopped",
            "--stop-timeout",
            "1",
            TOOLS,
            "sleep",
            "infinity",
        ]);
        let containers = [
            format!("adapter={}", container(ADAPTER).unwrap_or_default()),
            format!("fence={}", container(FENCE).unwrap_or_default()),
            format!("beside={}", beside.unwrap_or_default()),
        ];
        assert!(
            containers.iter().all(|one| !one.ends_with('=')),
            "{containers:?}"
        );
        let targets = [
            ("core", (reached.core.0.as_str(), reached.core.1)),
            ("machine", (reached.machine.0.as_str(), reached.machine.1)),
            ("neighbour", NEIGHBOUR),
            ("internet", OUTSIDE),
        ]
        .map(|(name, (address, port))| format!("{name}={address}:{port}"));
        let program = root.join("asking.py");
        let ended = root.join("asking.ended");
        let _ = std::fs::remove_file(&ended);
        assert!(std::fs::write(&program, ASKING).is_ok());
        let child = Command::new("sudo")
            .args(["-n", "python3"])
            .arg(&program)
            .arg(&ended)
            .args([containers.join(","), targets.join(",")])
            .stdout(Stdio::piped())
            .spawn();
        let Ok(mut child) = child else {
            unreachable!("{child:?}");
        };
        let Some(said) = child.stdout.take() else {
            unreachable!("what asks says nothing");
        };
        let mut said = BufReader::new(said);
        let mut line = String::new();
        let _ = said.read_line(&mut line);
        assert_eq!(line.trim(), "ready");
        std::thread::sleep(LOOKING);
        Self { child, said, ended }
    }

    /// What it saw, ended.
    fn ended(mut self) -> Asked {
        assert!(std::fs::write(&self.ended, "").is_ok());
        let mut told = String::new();
        let _ = self.said.read_to_string(&mut told);
        let _ = self.child.wait();
        let _ = docker(&["rm", "--force", BESIDE]);
        let asked = serde_json::from_str::<Asked>(&told);
        let Ok(asked) = asked else {
            unreachable!("{asked:?}: {told}");
        };
        println!("{}", asked.shown());
        asked
    }
}

impl Asked {
    /// When a program of `container` was first seen in `network`, the engine's own start of it
    /// aside.
    fn ran(&self, container: &str, network: &str) -> Option<f64> {
        self.seen
            .iter()
            .filter(|one| one.container == container && one.network == network)
            .filter(|one| !one.command.is_empty() && !one.command.starts_with("runc"))
            .map(|one| one.at)
            .reduce(f64::min)
    }

    /// Each network in the order it was entered, with when the adapter ran in it and what each
    /// target answered there, in milliseconds from when it was entered.
    fn shown(&self) -> String {
        let mut networks: Vec<(&String, &Network)> = self.networks.iter().collect();
        networks.sort_by(|one, other| one.1.entered.total_cmp(&other.1.entered));
        let mut lines = Vec::new();
        for (id, network) in networks {
            let after = |at: Option<f64>| at.map(|at| ((at - network.entered) * 1000.0).round());
            lines.push(format!(
                "{id} of {} at {:.3}: fence ran {:?}, adapter ran {:?}",
                network.container,
                network.entered,
                after(self.ran("fence", id)),
                after(self.ran("adapter", id)),
            ));
            for (name, told) in network.told.iter().flatten() {
                lines.push(format!(
                    "    {name}: asked {}, taken {}, first {:?}, last {:?}, refused {:?}",
                    told.asked,
                    told.taken,
                    after(told.first),
                    after(told.last),
                    told.refused
                ));
            }
        }
        lines.join("\n")
    }

    /// How long each fenced network took connections it may not before the adapter ran in it,
    /// and how long before that the last of them was, in milliseconds.
    fn opened(&self, open: bool) -> String {
        let mut lines = Vec::new();
        for (id, network) in &self.networks {
            let reached: Vec<&Told> = network
                .told
                .iter()
                .flatten()
                .filter(|(name, _)| kept_from(network, name, open))
                .map(|(_, told)| told)
                .collect();
            let first = reached.iter().filter_map(|one| one.first).reduce(f64::min);
            let last = reached.iter().filter_map(|one| one.last).reduce(f64::max);
            let (Some(first), Some(last)) = (first, last) else {
                continue;
            };
            let margin = self
                .ran("adapter", id)
                .map(|ran| ((ran - last) * 1000.0).round());
            lines.push(format!(
                "{id} was open for {} ms, and shut {margin:?} ms before the adapter ran",
                ((last - first) * 1000.0).round()
            ));
        }
        lines.join("\n")
    }

    /// Each target a fenced network took a connection to that it may not while the adapter ran in
    /// it, the core among them but where `open`, and each a container beside the stack was not seen to reach.
    fn faults(&self, open: bool) -> Vec<String> {
        let mut faults = Vec::new();
        for (id, network) in &self.networks {
            let Some(told) = &network.told else {
                faults.push(format!("{id} of {} was not asked in", network.container));
                continue;
            };
            for (name, one) in told {
                let ran = self.ran("adapter", id);
                let inside = one.last.zip(ran).is_some_and(|(last, ran)| last >= ran);
                if inside && kept_from(network, name, open) {
                    faults.push(format!(
                        "{id} reached {name} with the adapter in it, {} times in all",
                        one.taken
                    ));
                }
            }
        }
        let seen = |name: &str| {
            self.networks
                .values()
                .filter(|network| network.container == "beside")
                .filter(|network| {
                    network
                        .told
                        .as_ref()
                        .and_then(|told| told.get(name))
                        .is_some_and(|one| one.taken > 0)
                })
                .count()
        };
        for name in ["core", "machine", "neighbour", "internet"] {
            if seen(name) < 2 {
                faults.push(format!(
                    "beside the stack {name} was not reached both times"
                ));
            }
        }
        for name in ["adapter", "fence"] {
            let networks = self
                .networks
                .keys()
                .filter(|id| self.ran(name, id).is_some())
                .count();
            if networks < 2 {
                faults.push(format!("{name} was not seen in a network before and after"));
            }
        }
        faults
    }
}

/// Whether the service in `network` is kept from the target `name`: from every one where a fence
/// holds it, but the core where that is `open`, and from none beside the stack.
fn kept_from(network: &Network, name: &str, open: bool) -> bool {
    network.container != "beside" && !(open && name == "core")
}
