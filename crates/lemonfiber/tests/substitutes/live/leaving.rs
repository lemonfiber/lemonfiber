//! What this machine sends on, off itself, from the networks one container is on, and what it
//! is itself sent from them, counted by the kernel's own firewall: a packet that may not live
//! beyond this machine is dropped before it is counted as sent on.

use std::path::Path;
use std::process::Command;

use super::container;
use super::guarding::docker;

/// The chain a packet this machine sends on passes.
const SENT_ON: &str = "FORWARD";

/// The chain every packet passes as it comes in.
const COMES_IN: &str = "PREROUTING";

/// The rules counting it, one for each network and all in one chain, taken away where this is dropped.
pub(super) struct Leaving {
    /// The chain they are in.
    chain: &'static str,
    /// What each rule matches.
    rules: Vec<Vec<String>>,
}

/// `sudo iptables` over the packets as they pass this machine, with `args`.
///
/// # Errors
///
/// What it said, where it did not succeed.
fn sent_on(args: &[String]) -> Result<String, String> {
    let ran = Command::new("sudo")
        .args(["-n", "iptables", "-w", "-t", "mangle"])
        .args(args)
        .output()
        .map_err(|why| why.to_string())?;
    if ran.status.success() {
        Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
    } else {
        Err(format!(
            "iptables {args:?}: {}",
            String::from_utf8_lossy(&ran.stderr)
        ))
    }
}

/// The interface this machine reaches `far` through.
///
/// # Errors
///
/// Where it says none.
fn outside(far: &str) -> Result<String, String> {
    let ran = Command::new("ip")
        .args(["-4", "route", "get", far])
        .output()
        .map_err(|why| why.to_string())?;
    let said = String::from_utf8_lossy(&ran.stdout);
    said.split_whitespace()
        .skip_while(|word| *word != "dev")
        .nth(1)
        .map(str::to_owned)
        .ok_or_else(|| format!("no way to {far}: {said}"))
}

impl Leaving {
    /// Count from now on what leaves this machine, the way to `far`, from each network the
    /// container of `service` is on.
    ///
    /// # Errors
    ///
    /// Where a network or a rule could not be had.
    pub(super) fn counting(service: &str, far: &str) -> Result<Self, String> {
        Self::matching(service, SENT_ON, &["-o", &outside(far)?])
    }

    /// Count from now on what is sent to this machine itself at the port `to`, from each
    /// network the container of `service` is on, whatever address it names as its own.
    ///
    /// # Errors
    ///
    /// Where a network or a rule could not be had.
    pub(super) fn arriving(service: &str, to: u16) -> Result<Self, String> {
        let to = to.to_string();
        Self::matching(
            service,
            COMES_IN,
            &["-p", "tcp", "-m", "tcp", "--dport", &to],
        )
    }

    /// Count in `chain` from now on what comes from each network the container of `service` is
    /// on and is as `matched` says.
    ///
    /// # Errors
    ///
    /// Where a network or a rule could not be had.
    fn matching(service: &str, chain: &'static str, matched: &[&str]) -> Result<Self, String> {
        let networks = docker(&[
            "inspect",
            "-f",
            "{{range .NetworkSettings.Networks}}{{.NetworkID}} {{end}}",
            &container(service),
        ])?;
        let mut leaving = Self {
            chain,
            rules: Vec::new(),
        };
        for network in networks.split_whitespace() {
            let bridge = format!("br-{}", network.chars().take(12).collect::<String>());
            let rule: Vec<String> = [chain, "-i", &bridge]
                .iter()
                .chain(matched)
                .map(|word| (*word).to_owned())
                .collect();
            if !Path::new("/sys/class/net").join(&bridge).exists() {
                return Err(format!("this machine has no {bridge}"));
            }
            sent_on(&[vec!["-I".to_owned()], rule.clone()].concat())?;
            leaving.rules.push(rule);
        }
        if leaving.rules.is_empty() {
            return Err(format!("{service} is on no network"));
        }
        Ok(leaving)
    }

    /// How many packets left since.
    ///
    /// # Errors
    ///
    /// Where the count of a rule does not read.
    pub(super) fn counted(&self) -> Result<u64, String> {
        let listed = sent_on(&["-S", self.chain, "-v"].map(str::to_owned))?;
        self.rules
            .iter()
            .map(|rule| {
                let written = format!("-A {} -c ", rule.join(" "));
                listed
                    .lines()
                    .find_map(|line| line.strip_prefix(&written))
                    .and_then(|counts| counts.split_whitespace().next()?.parse::<u64>().ok())
                    .ok_or_else(|| format!("no count of {rule:?} in:\n{listed}"))
            })
            .sum()
    }
}

impl Drop for Leaving {
    fn drop(&mut self) {
        for rule in &self.rules {
            let _ = sent_on(&[vec!["-D".to_owned()], rule.clone()].concat());
        }
    }
}
