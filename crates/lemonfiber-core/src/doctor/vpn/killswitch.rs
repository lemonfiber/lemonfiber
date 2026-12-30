//! Proving the killswitch by breaking the tunnel and watching the traffic stop.
//!
//! Every other VPN check observes a healthy stack and infers. This one does not
//! infer: it takes the tunnel away and asks the download client whether it can
//! still reach the internet. A stack whose killswitch works answers no. A stack
//! whose killswitch is a comfortable assumption answers with a public address —
//! the operator's own — and that is the moment worth finding out, rather than
//! after months of torrenting in the open.
//!
//! It is disruptive by nature and gated behind the operator asking for it. What
//! it disturbs it puts back: the tunnel is restored whatever the probe found,
//! and a restoration that cannot be confirmed is reported as the fault it is,
//! never quietly left.
//!
//! "Whatever the probe found" is not the only way this ends. A check is abandoned at
//! its budget by dropping the future it runs in, and a dropped future runs no further
//! code — so a restore reached only by returning would be no restore at all on the one
//! run that most needed it. Nothing is dropped unless the whole disturbance fits in
//! what is left of the budget, and inside it the probe and the restore are each
//! bounded, so the moment the budget expires is never a moment the tunnel is down.
//!
//! The device is discovered rather than named. An egress guard may run `OpenVPN` over
//! `tun0`, `WireGuard` over `wg0`, or neither; what they all share is that traffic to the
//! internet leaves by the tunnel, so the route such traffic takes is what is read. The
//! default route is not: a guard may keep the machine's own there and lead everything into
//! the tunnel by a rule and a table of its own. Every route through the device goes with it,
//! and so does its IPv6 address, so each is put back as it was read.
//!
//! Nothing is proven by any other device: one that is no tunnel's own is left alone, and
//! traffic that stopped counts only where the tunnel's device was still down once the client
//! had been asked. The client is asked by address, for an address it reached before.

mod aiming;

use std::net::IpAddr;
use std::time::Duration;

use tokio::time::{timeout, timeout_at, Instant};

use crate::error::Remedy;

use aiming::Left;

use super::leak::Reach;
use super::probe::running;
use super::{Category, Finding, Verdict};
use crate::doctor::Disruptive;
use crate::error::codes::vpn::{KILLSWITCH_LEAKS, TUNNEL_NOT_RESTORED};
use crate::ports::docker::Container;

/// Seconds the download client is given to answer while the tunnel is down.
const PROBE_SECONDS: u64 = 5;

/// Seconds putting the tunnel back is given before nobody is waiting for it any more.
const RESTORE_SECONDS: u64 = 5;

/// How long the client is asked for, with the tunnel away.
const PROBE_BUDGET: Duration = Duration::from_secs(PROBE_SECONDS);

/// How long putting the tunnel back may take.
const RESTORE_BUDGET: Duration = Duration::from_secs(RESTORE_SECONDS);

/// The whole of what this takes away, and for how long.
///
/// The tunnel is down for the probe and then for the restore, and both are bounded, so
/// this is the longest a stack is ever without it. It is what the operator is told
/// before they opt in, and what the check keeps back out of its budget before it drops
/// anything — the two being the same value is what keeps the promise and the bound
/// from drifting apart.
pub(super) const DISTURBANCE: Duration = Duration::from_secs(PROBE_SECONDS + RESTORE_SECONDS);

/// What the test established.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Held {
    /// The tunnel went down and the client's traffic stopped with it. The
    /// guarantee is real, and now proven rather than assumed.
    Yes,
    /// The tunnel went down and the client still reached the internet, from this
    /// address. This is the leak the whole check exists to find.
    No {
        /// The address the world saw while the tunnel was down — the operator's
        /// own, which is the point. Nothing where it could only be told that the client
        /// got out.
        seen: Option<String>,
        /// The address the client still reached.
        reached: IpAddr,
    },
    /// Nothing was disturbed, and nothing was proven.
    NotAttempted {
        /// Why it could not be run.
        reason: String,
    },
    /// It was disturbed, and putting it back could not be confirmed.
    NotRestored {
        /// The service that provides it.
        gateway: String,
    },
}

/// An address out on the internet that no host has, set aside for documentation.
const FAR: &str = "192.0.2.1";

/// Each family routes are read and put back in.
const FAMILIES: [&str; 2] = ["-4", "-6"];

/// How `ip` marks a device that is one end of a tunnel, and one that is up.
const TUNNELS_OWN: &str = "POINTOPOINT";
const IS_UP: &str = "UP";

/// What the kernel marks a route with that it brings back with the device itself.
const KERNELS_OWN: &str = "proto kernel";

/// `words`, as a command an engine is handed.
fn command<'w>(words: impl IntoIterator<Item = &'w str>) -> Vec<String> {
    words.into_iter().map(str::to_owned).collect()
}

/// The command that reads which way traffic to the internet takes.
pub(super) fn read_route() -> Vec<String> {
    command(["ip", "route", "get", FAR])
}

/// The command that lists every route of `family`.
pub(super) fn read_routes(family: &str) -> Vec<String> {
    command(["ip", family, "route", "show", "table", "all"])
}

/// The command that lists the IPv6 addresses of `device`.
pub(super) fn read_addresses(device: &str) -> Vec<String> {
    command(["ip", "-6", "address", "show", "dev", device])
}

/// The command that says what `device` is and whether it is up.
pub(super) fn read_link(device: &str) -> Vec<String> {
    command(["ip", "link", "show", "dev", device])
}

/// Whether `listed`, a device as `ip link show` writes it, is marked `mark`.
pub(super) fn marked(listed: &str, mark: &str) -> bool {
    listed
        .split_once('<')
        .and_then(|(_, rest)| rest.split_once('>'))
        .is_some_and(|(marks, _)| marks.split(',').any(|one| one == mark))
}

/// The command that takes `device` down, and the one that puts it back.
pub(super) fn set_link(device: &str, up: bool) -> Vec<String> {
    command(["ip", "link", "set", device, if up { "up" } else { "down" }])
}

/// The device `route` leads through, as `ip route` writes it.
///
/// A line reads `192.0.2.1 via 10.8.0.1 dev tun0 ...`; the device is the word
/// after `dev`. Nothing is assumed about its name — that is the whole reason
/// this is read rather than hard-coded.
pub(super) fn tunnel_device(route: &str) -> Option<String> {
    route
        .split_whitespace()
        .skip_while(|word| *word != "dev")
        .nth(1)
        .map(str::to_owned)
}

/// The commands that put back each route of `family` among `listed` that leads through
/// `device`, as it was read, but for those the kernel brings back itself.
pub(super) fn put_routes(family: &str, listed: &str, device: &str) -> Vec<Vec<String>> {
    listed
        .lines()
        .filter(|route| tunnel_device(route).as_deref() == Some(device))
        .filter(|route| !route.contains(KERNELS_OWN))
        .map(|route| {
            command(
                ["ip", family, "route", "replace"]
                    .into_iter()
                    .chain(route.split_whitespace()),
            )
        })
        .collect()
}

/// The commands that put back each IPv6 address of `device` among `listed`, but for the one
/// the kernel gives it itself.
pub(super) fn put_addresses(listed: &str, device: &str) -> Vec<Vec<String>> {
    listed
        .lines()
        .filter(|line| !line.contains("scope link"))
        .filter_map(|line| line.trim_start().strip_prefix("inet6 "))
        .filter_map(|line| line.split_whitespace().next())
        .map(|address| command(["ip", "-6", "address", "replace", address, "dev", device]))
        .collect()
}

/// The tunnel as it stood before it was taken away.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Carrying {
    /// The device traffic to the internet leaves by.
    device: String,
    /// The commands that put back what goes with that device, in the order they are run.
    back: Vec<Vec<String>>,
}

/// What `left` proves, asked with the tunnel taken away: `gone` is whether the tunnel's device
/// was still down afterwards, and `seen` and `before` are what the world saw the client as
/// then and through the tunnel.
///
/// Traffic that stopped proves nothing where the tunnel was not seen to be away, and neither
/// does traffic that still leaves as it did through the tunnel. Traffic the world sees from
/// another address did not go through it, whatever its device did. A client that could not be
/// asked is not accused of leaking.
pub(super) fn proven(left: &Left, (seen, before): (&Reach, &Reach), gone: bool) -> Held {
    let address = match seen {
        Reach::Address(address) => Some(address.clone()),
        Reach::Blocked | Reach::Unreadable | Reach::Down | Reach::Unknown => None,
    };
    let beside = address.is_some() && seen != before;
    match left {
        Left::To(reached) if gone || beside => Held::No {
            seen: address,
            reached: *reached,
        },
        Left::Nothing if gone => Held::Yes,
        Left::Unasked if gone => not_attempted(
            true,
            "the download client could not be asked while the tunnel was down",
        ),
        Left::To(_) | Left::Nothing | Left::Unasked => not_attempted(
            true,
            "the tunnel's own device was not seen to stay down while the download client was \
             asked, so nothing was proven",
        ),
    }
}

/// Nothing was disturbed and nothing was proven, said either as the reason it
/// could not run or as the standing "you have not asked for this".
pub(super) fn not_attempted(disruptive: bool, reason: &str) -> Held {
    Held::NotAttempted {
        reason: if disruptive {
            reason.to_owned()
        } else {
            not_asked_for()
        },
    }
}

/// The id the killswitch finding is reported under.
pub(super) const CHECK: &str = "vpn.killswitch";

/// What the killswitch finding is called.
pub(super) const TITLE: &str = "killswitch";

/// The killswitch finding: unverified and saying what testing it disturbs where the test
/// was not asked for, and otherwise what the test came to.
pub(super) fn judged(held: &Held) -> Finding {
    match held {
        Held::NotAttempted { reason } if *reason == not_asked_for() => Finding::unasked(
            Category::Vpn,
            CHECK,
            TITLE,
            reason.clone(),
            "Run the disruptive check when transfers can be interrupted",
            Disruptive {
                disturbs: "every transfer through the tunnel, which is dropped until traffic is \
                           confirmed stopped and then put back"
                    .to_owned(),
                bounded: Some(DISTURBANCE.as_secs()),
                only: Category::Vpn.as_str().to_owned(),
            },
        ),
        _ => Finding::in_category(Category::Vpn, CHECK, TITLE, verdict(held)),
    }
}

/// The verdict this test earns.
pub(super) fn verdict(held: &Held) -> Verdict {
    match held {
        Held::Yes => Verdict::Pass {
            note: Some("traffic stopped when the tunnel was dropped".to_owned()),
        },
        Held::No { seen, reached } => Verdict::Fail(
            crate::error::Problem::new(
                KILLSWITCH_LEAKS,
                "your traffic survives the tunnel going down",
                "The tunnel was dropped and the download client still reached the internet, \
                 which means every torrent would continue in the open the moment the VPN \
                 fails — and a VPN that never fails is not a thing.",
                Remedy::new(
                    "Enable the egress guard's own killswitch, so it stops every packet \
                     while its tunnel is down",
                ),
            )
            .or_try(Remedy::new(
                "Or confirm nothing else gives the client a second route out",
            ))
            .in_state(crate::error::State::Guided)
            .with_detail(seen.as_ref().map_or_else(
                || format!("the client still reached {reached} while the tunnel was down"),
                |seen| format!("the world saw {seen} while the tunnel was down"),
            )),
        ),
        Held::NotAttempted { reason } => Verdict::Unverified {
            reason: reason.clone(),
            remedy: Remedy::new(
                "Confirm the tunnel and the client are both up, then run this again",
            ),
        },
        Held::NotRestored { gateway } => Verdict::Fail(
            crate::error::Problem::new(
                TUNNEL_NOT_RESTORED,
                "the tunnel was dropped for the test and did not come back",
                "This check takes the tunnel away on purpose and puts it back. Putting it \
                 back could not be confirmed, so the stack is left without one — and \
                 whether traffic is flowing outside it is exactly what is now unknown.",
                Remedy::new("Restart the tunnel now, and with it what runs inside it")
                    .with_detail(format!("lemonfiber restart {gateway}")),
            )
            .in_state(crate::error::State::Guided),
        ),
    }
}

/// What the killswitch finding says when the operator has not asked for the
/// disruptive checks.
///
/// It is never a pass. An untested fail-closed guarantee reported as working would
/// be exactly the comfortable falsehood this feature exists to eliminate.
///
/// It says what running it costs and for how long, which is what an operator has to
/// weigh before opting in: the tunnel goes down, and transfers stop for as long as the
/// tunnel is allowed to be away rather than for as long as the check runs.
pub(super) fn not_asked_for() -> String {
    format!(
        "the killswitch has not been tested; proving it works means dropping the tunnel and \
         confirming traffic stops, which interrupts transfers {}",
        crate::doctor::disturbing_for(DISTURBANCE)
    )
}

/// Driving the test: taking the tunnel away and putting it back.
///
/// The verdicts above say what the result *means*; this is the doing of it, and
/// it is the only thing in the VPN check that changes the running system. Kept
/// with the verdicts rather than with the read-only observation for that reason —
/// what disturbs a stack and what merely looks at one are different kinds of
/// code, and one of them needs reading twice.
impl super::VpnCheck {
    /// Prove the killswitch: take the tunnel away, ask the client whether it can
    /// still reach the internet, and put the tunnel back.
    ///
    /// Only where the operator asked for the disruptive checks, and only where
    /// there is something to prove — a client that is not reaching the internet
    /// right now would answer "blocked" whatever the killswitch does, and calling
    /// that a pass would be the comfortable falsehood again in a new place.
    ///
    /// Whatever the probe finds, the tunnel goes back up. That restoration is
    /// attempted unconditionally and then confirmed; a tunnel this check took away
    /// and could not return is reported as the fault it is rather than left for
    /// the operator to discover.
    ///
    /// `deadline` is when the run this belongs to is abandoned. It is read before
    /// anything is dropped, because after that there is no reading it: the abandoning
    /// is a dropped future, which takes no path out at all.
    pub(super) async fn killswitch_held(
        &self,
        gateway: Option<&Container>,
        client: Option<&Container>,
        echo: &str,
        client_now: &Reach,
        deadline: Instant,
    ) -> Held {
        if !self.disruptive {
            return Held::NotAttempted {
                reason: not_asked_for(),
            };
        }
        let Some(gateway) = running(gateway) else {
            return not_attempted(true, "the tunnel container is not running");
        };
        let Some(client) = running(client) else {
            return not_attempted(true, "the download client is not running");
        };
        // Nothing to prove against: a client already unable to reach the internet
        // answers "blocked" whether or not the killswitch had anything to do with
        // it, and reading that as a pass would prove nothing at all.
        if !matches!(client_now, Reach::Address(_)) {
            return not_attempted(
                true,
                "the download client is not reaching the internet right now, so stopping it \
                 would prove nothing",
            );
        }
        let Some(carrying) = self.carrying(gateway).await else {
            return not_attempted(
                true,
                "the tunnel container carries no route to the internet to drop",
            );
        };
        if !self.marked(gateway, &carrying.device, TUNNELS_OWN).await {
            return not_attempted(
                true,
                "what the tunnel container sends to the internet leaves by a device that is no \
                 tunnel, so there was no tunnel to drop",
            );
        }
        let aims = self.aims(client, echo).await;
        if aims.is_empty() {
            return not_attempted(
                true,
                "no address outside was found that the download client reaches now, and only by \
                 one can it be told whether its traffic stops with the tunnel",
            );
        }
        // Everything above this only read. Below it the stack is disturbed, and the
        // whole disturbance has to fit in what is left of the run: a run that ends
        // mid-probe ends by dropping this future, which restores nothing.
        if deadline.saturating_duration_since(Instant::now()) < DISTURBANCE {
            return not_attempted(
                true,
                "too little of this check's time was left to drop the tunnel and be sure of \
                 putting it back",
            );
        }
        if !self.set_link(gateway, &carrying.device, false).await {
            return not_attempted(true, "the tunnel device could not be taken down");
        }

        // From here the stack is disturbed, so every path restores before it
        // returns — the probe's own answer is held until that has happened — and
        // no path here can outlast the budget that would drop it mid-way.
        //
        // The CLIENT is asked, not the gateway. The gateway's own traffic is not
        // the question; whether the container behind it still reaches the world
        // with the tunnel gone is the entire test. A client cut off with the tunnel
        // is also the likeliest thing in this check to stop answering altogether,
        // which is why the asking is bounded, and a bound reached proves nothing.
        let until = Instant::now() + PROBE_BUDGET;
        let left = timeout_at(until, self.left(client, &aims))
            .await
            .unwrap_or(Left::Unasked);
        let still_up = timeout_at(until, self.marked(gateway, &carrying.device, IS_UP))
            .await
            .unwrap_or(true);
        let seen = match left {
            Left::To(_) => timeout_at(until, self.reach(Some(client), echo))
                .await
                .unwrap_or(Reach::Unknown),
            Left::Nothing | Left::Unasked => Reach::Unknown,
        };
        let held = proven(&left, (&seen, client_now), !still_up);
        if self.restored(gateway, &carrying).await {
            held
        } else {
            Held::NotRestored {
                gateway: gateway.service.clone(),
            }
        }
    }

    /// The addresses of the address service `echo`, one of each family at most, that `client`
    /// reaches now, each with the port.
    async fn aims(&self, client: &Container, echo: &str) -> Vec<(IpAddr, u16)> {
        let mut aims = Vec::new();
        let Some((host, port)) = aiming::host_of(echo) else {
            return aims;
        };
        for database in aiming::DATABASES {
            let listed = self
                .printed(client, &aiming::look_up(database, host))
                .await
                .unwrap_or_default();
            if let Some(address) = aiming::first_of(&listed) {
                if self
                    .carried_out(client, &aiming::connect(address, port))
                    .await
                {
                    aims.push((address, port));
                }
            }
        }
        aims
    }

    /// Whether `client` still reaches one of `aims`.
    async fn left(&self, client: &Container, aims: &[(IpAddr, u16)]) -> Left {
        for (address, port) in aims {
            let asked = aiming::connect(*address, *port);
            match self.engine.exec(&client.id, &asked).await {
                Ok(output) if output.status == Some(0) => return Left::To(*address),
                Ok(_) => {}
                Err(_) => return Left::Unasked,
            }
        }
        Left::Nothing
    }

    /// Put the tunnel back, and confirm it came back.
    ///
    /// Bounded like the probe, and for a sharper reason: an engine that never answers
    /// this would hold the run open for as long as it stayed silent. A tunnel that
    /// cannot be confirmed back inside that bound is reported as the emergency it is,
    /// which reaches the operator; waiting on it does not.
    async fn restored(&self, gateway: &Container, carrying: &Carrying) -> bool {
        timeout(RESTORE_BUDGET, async {
            let mut back = self.set_link(gateway, &carrying.device, true).await;
            for command in &carrying.back {
                back &= self.carried_out(gateway, command).await;
            }
            back && self.routed(gateway).await.as_ref() == Some(&carrying.device)
        })
        .await
        .unwrap_or(false)
    }

    /// The device the gateway sends traffic to the internet by, and what goes with it; nothing
    /// where no IPv4 route through it is read, since it could then not be put back.
    async fn carrying(&self, gateway: &Container) -> Option<Carrying> {
        let device = self.routed(gateway).await?;
        let addresses = self.printed(gateway, &read_addresses(&device)).await;
        let mut back = put_addresses(&addresses.unwrap_or_default(), &device);
        for family in FAMILIES {
            let listed = self.printed(gateway, &read_routes(family)).await;
            back.extend(put_routes(family, &listed.unwrap_or_default(), &device));
        }
        let four = back.iter().any(|one| one.iter().any(|word| word == "-4"));
        four.then_some(Carrying { device, back })
    }

    /// The device the gateway sends traffic to the internet by — the tunnel, whatever it is
    /// called.
    async fn routed(&self, gateway: &Container) -> Option<String> {
        tunnel_device(&self.printed(gateway, &read_route()).await?)
    }

    /// Whether the gateway's `device` is marked `mark`; where it could not be asked, that it is
    /// up and is no tunnel's.
    async fn marked(&self, gateway: &Container, device: &str, mark: &str) -> bool {
        let listed = self.printed(gateway, &read_link(device)).await;
        listed.map_or(mark == IS_UP, |listed| marked(&listed, mark))
    }

    /// What `command` printed in the gateway, where the engine ran it.
    async fn printed(&self, gateway: &Container, command: &[String]) -> Option<String> {
        let output = self.engine.exec(&gateway.id, command).await.ok()?;
        Some(output.stdout)
    }

    /// Take the gateway's tunnel device down, or put it back. Whether the engine
    /// carried the command out at all.
    async fn set_link(&self, gateway: &Container, device: &str, up: bool) -> bool {
        self.carried_out(gateway, &set_link(device, up)).await
    }

    /// Whether the engine ran `command` in the gateway and it succeeded.
    async fn carried_out(&self, gateway: &Container, command: &[String]) -> bool {
        self.engine
            .exec(&gateway.id, command)
            .await
            .is_ok_and(|output| output.status == Some(0))
    }
}

#[cfg(test)]
mod tests;
