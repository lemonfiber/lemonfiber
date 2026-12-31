//! Which addresses a proxy whose configuration somebody changed may serve still, though they
//! ought to be closed.
//!
//! The proxy does not say what a changed configuration serves, so this holds what lemonfiber
//! last had it serve, as the baseline keeps it, against what it ought to serve now.

use crate::baseline::Baseline;
use crate::instant::Instant;
use crate::ports::service::Route;

/// What the baseline keeps the routes lemonfiber last had a proxy serve under.
const SERVED: &str = "routes";

/// Take in that the proxy `itself` serves `routes`, as lemonfiber had it.
pub(super) fn served(baseline: &mut Baseline, itself: &str, routes: &[Route], at: Instant) {
    let routes = serde_json::to_string(routes).unwrap_or_default();
    baseline.record(itself, SERVED, &routes, at);
}

/// Each route lemonfiber last had the proxy `itself` serve that is not among `wanted`: the
/// address leads where it ought not to any more. Nothing where that is on no record.
pub(super) fn open(baseline: &Baseline, itself: &str, wanted: &[Route]) -> Option<Vec<Route>> {
    let held: Vec<Route> = serde_json::from_str(baseline.expected(itself, SERVED)?).ok()?;
    let open = held.into_iter().filter(|route| !wanted.contains(route));
    Some(open.collect())
}

/// What is said of the addresses `open` holds: nothing where there is none.
pub(super) fn said(open: &[Route]) -> Option<String> {
    let addresses: Vec<String> = open.iter().map(address).collect();
    (!addresses.is_empty()).then(|| {
        format!(
            "It cannot be seen what the changed file serves, so these addresses may answer \
             still though they ought not to: {}",
            addresses.join(", ")
        )
    })
}

/// Where `route` is answered: its name, and the port it is answered on by no name.
fn address(route: &Route) -> String {
    route.lan.map_or_else(
        || route.name.clone(),
        |port| format!("{} and port {port} of this machine", route.name),
    )
}

#[cfg(test)]
mod tests;
