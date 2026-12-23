//! A start, a stop or a restart naming services, carrying each service of `installed`
//! declared `with` one it names, and a start naming services carrying each service one it
//! names is declared `with`: such a service runs only beside the one it names.

use crate::plugin::Installed;
use crate::stack::compose::Action;

/// `action`, where it names services, naming too every service of `installed` declared
/// `with` one of them, and, where it starts them, every service one of them is declared
/// `with`, each followed as far as it leads; `action` itself otherwise.
pub(super) fn carried(action: &Action, installed: &[Installed]) -> Action {
    let besides: Vec<(&str, &str)> = installed
        .iter()
        .flat_map(|one| &one.services)
        .filter_map(|placed| {
            placed
                .fields
                .with
                .as_deref()
                .map(|with| (placed.service.as_str(), with))
        })
        .collect();
    match action {
        Action::Start(named) if !named.is_empty() => Action::Start(closed(named, &besides, true)),
        Action::Stop(named) if !named.is_empty() => Action::Stop(closed(named, &besides, false)),
        Action::Restart(named) if !named.is_empty() => {
            Action::Restart(closed(named, &besides, false))
        }
        other => other.clone(),
    }
}

/// `named`, then each service `besides` declares `with` one already there, and, where
/// `starting`, each one already there is declared `with`, until none is left to add.
fn closed(named: &[String], besides: &[(&str, &str)], starting: bool) -> Vec<String> {
    let mut all = named.to_vec();
    let mut at = 0;
    while at < all.len() {
        let one = all[at].clone();
        let following = besides.iter().filter_map(|(service, with)| {
            if *with == one {
                Some(*service)
            } else if starting && *service == one {
                Some(*with)
            } else {
                None
            }
        });
        for next in following {
            if !all.iter().any(|held| held == next) {
                all.push(next.to_owned());
            }
        }
        at += 1;
    }
    all
}

#[cfg(test)]
mod tests;
