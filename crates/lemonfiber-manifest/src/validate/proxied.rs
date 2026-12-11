//! The proxy running wherever a service only it reaches runs: a service declaring egress
//! on the household tier publishes nothing itself, so a form running it without the
//! profile of the service providing `proxy.front` leaves the household no way in.

use super::Violation;
use crate::container::PROXY_FRONT;
use crate::Manifest;

/// Every form whose closure holds a service declaring egress on the household tier and
/// not the profile of the service providing `proxy.front`.
pub(super) fn check(manifest: &Manifest, found: &mut Vec<Violation>) {
    let beside: Vec<&str> = manifest
        .profiles
        .iter()
        .filter(|profile| profile.beside)
        .map(|profile| profile.id.as_str())
        .collect();
    let proxy = manifest
        .services
        .iter()
        .find(|service| service.provides.iter().any(|one| one == PROXY_FRONT))
        .map(|service| service.profile.as_str());
    for form in &manifest.forms {
        let holds = |profile: &str| {
            beside.contains(&profile) || form.profiles.iter().any(|one| one == profile)
        };
        if proxy.is_some_and(holds) {
            continue;
        }
        for service in manifest
            .services
            .iter()
            .filter(|service| service.proxied_alone() && holds(&service.profile))
        {
            let without = proxy.map_or_else(
                || format!("no service provides {PROXY_FRONT}"),
                |profile| format!("not profile {profile}, which runs the proxy"),
            );
            found.push(Violation {
                location: format!("form {}", form.id),
                message: format!(
                    "runs service {}, which declares egress and is reached only through the \
                     stack's proxy, and {without}",
                    service.id
                ),
            });
        }
    }
}

#[cfg(test)]
mod tests;
