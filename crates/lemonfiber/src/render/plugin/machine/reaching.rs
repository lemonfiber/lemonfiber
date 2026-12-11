//! How each of a plugin's services is reached, in the terms its tier decides.

use lemonfiber_core::plugin::{Placed, Reached};

/// How `placed` is reached, in the terms the tier decides, a proxied one on this machine
/// alone where `unproxied` says the stack runs no proxy, and one declaring egress through
/// the stack's proxy alone, by name and at the port it publishes for it, by nobody where it
/// runs none.
///
/// A loopback service says so and names no address: lemonfiber renders one from the
/// tier, and a line here that spelled one out would be a second answer free to
/// disagree with the one the stack is written from.
pub(super) fn reached(placed: &Placed, unproxied: bool) -> String {
    if placed.egressed() {
        return egressed(placed, unproxied);
    }
    match placed.reached.as_ref() {
        None => "nothing — it publishes no port".to_owned(),
        Some(Reached::Loopback { port, group }) => {
            format!(
                "this machine only, on port {port}{}",
                panel(group.as_deref())
            )
        }
        Some(Reached::Proxied { port, group, .. }) if unproxied => format!(
            "this machine only, on port {port}, since the stack runs no proxy to reach it by \
             name{}",
            panel(group.as_deref())
        ),
        Some(Reached::Proxied {
            port,
            hostname,
            group,
        }) => format!(
            "this machine on port {port}, and the household as {hostname} through the \
             stack's proxy{}",
            panel(group.as_deref())
        ),
        Some(Reached::Household {
            port,
            hostname,
            group,
        }) => format!(
            "the household, as {hostname}, on port {port}{}",
            panel(group.as_deref())
        ),
    }
}

/// How a service declaring egress is reached: nothing of it is published on this machine,
/// so through the stack's proxy alone, by name, and on the port the proxy publishes for it
/// where its tier is the household's, and by nobody where the stack runs none or its tier
/// names no name.
fn egressed(placed: &Placed, unproxied: bool) -> String {
    let reached = placed.reached.as_ref();
    match reached.and_then(|reached| reached.hostname().map(|name| (name, reached.group()))) {
        Some((hostname, group)) if !unproxied => format!(
            "the household as {hostname}{} through the stack's proxy alone, since nothing of \
             a service declaring egress is published on this machine{}",
            placed
                .lan()
                .map_or_else(String::new, |port| format!(" and on port {port}")),
            panel(group)
        ),
        Some(_) => "nobody, since nothing of a service declaring egress is published on this \
                    machine and the stack runs no proxy to reach it by name"
            .to_owned(),
        None => "nobody, since nothing of a service declaring egress is published on this \
                 machine and it has no name the stack's proxy reaches it by"
            .to_owned(),
    }
}

/// The dashboard group, where the manifest named one.
fn panel(group: Option<&str>) -> String {
    group.map_or_else(String::new, |group| format!(", under {group}"))
}
