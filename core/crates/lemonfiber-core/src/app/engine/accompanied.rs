//! A start, a stop or a restart naming services, carrying each service of `installed`
//! declared `with` one it names, and a start naming services carrying each service one it
//! names is declared `with`: such a service runs only beside the one it names. A start or a
//! restart carries none the stack holds back.

use crate::app::Ctx;
use crate::plugin::Installed;
use crate::stack::compose::Action;

/// `action`, where it names services, naming too every service of `installed` declared
/// `with` one of them, and, where it starts them, every service one of them is declared
/// `with`, each followed as far as it leads; `action` itself otherwise. A start or a restart
/// adds no service `held` holds back, nor follows one; a stop adds each, held or not.
pub(super) fn carried(
    action: &Action,
    installed: &[Installed],
    held: &dyn Fn(&str) -> bool,
) -> Action {
    let besides = declared(installed);
    let besides = Besides(&besides);
    match action {
        Action::Start(named) if !named.is_empty() => {
            Action::Start(besides.closed(named, true, held))
        }
        Action::Stop(named) if !named.is_empty() => {
            Action::Stop(besides.closed(named, false, &|_| false))
        }
        Action::Restart(named) if !named.is_empty() => {
            Action::Restart(besides.closed(named, false, held))
        }
        other => other.clone(),
    }
}

/// `action`, where it is a start naming services, naming too every service running now inside
/// the network of one of them: the start takes its container away with the one whose network
/// it is in, and nothing else brings it back. None `project` holds back is added.
pub(super) async fn joined(ctx: &Ctx, action: Action, project: &crate::project::Project) -> Action {
    let named = match action {
        Action::Start(named) if !named.is_empty() => named,
        other => return other,
    };
    let mut all = crate::app::project::with_running_insiders(ctx, &named).await;
    all.retain(|service| named.contains(service) || !super::holding::held(project, service));
    Action::Start(all)
}

/// `named`, and each service of `installed` declared `with` one of them, and, where
/// `starting`, each one of them is declared `with`, each followed as far as it leads and
/// leaving out each `held` holds back.
pub(super) fn besides(
    named: &[String],
    starting: bool,
    installed: &[Installed],
    held: &dyn Fn(&str) -> bool,
) -> Vec<String> {
    Besides(&declared(installed)).closed(named, starting, held)
}

/// Each service of `installed` declared `with` another, and that other.
fn declared(installed: &[Installed]) -> Vec<(&str, &str)> {
    installed
        .iter()
        .flat_map(|one| &one.services)
        .filter_map(|placed| {
            placed
                .fields
                .with
                .as_deref()
                .map(|with| (placed.service.as_str(), with))
        })
        .collect()
}

/// Each service declared `with` another, and that other.
struct Besides<'a>(&'a [(&'a str, &'a str)]);

impl Besides<'_> {
    /// `named`, then each service declared `with` one already there, and, where `starting`,
    /// each one already there is declared `with`, leaving out each `held` holds back, until
    /// none is left to add.
    fn closed(&self, named: &[String], starting: bool, held: &dyn Fn(&str) -> bool) -> Vec<String> {
        let mut all = named.to_vec();
        let mut at = 0;
        while let Some(one) = all.get(at).cloned() {
            let following = self.0.iter().filter_map(|(service, with)| {
                if *with == one {
                    Some(*service)
                } else if starting && *service == one {
                    Some(*with)
                } else {
                    None
                }
            });
            for next in following {
                if !held(next) && !all.iter().any(|there| there == next) {
                    all.push(next.to_owned());
                }
            }
            at += 1;
        }
        all
    }
}

#[cfg(test)]
mod tests;
