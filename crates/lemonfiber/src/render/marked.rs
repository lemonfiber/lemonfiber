//! The marks a proof owed a service that did not hold left on it, said the one way status
//! says them: each service stopped again or left running, with each such proof and what it
//! came to.

use lemonfiber_core::plugin::{Mark, Stands};

use super::Lines;

/// Each mark, with every proof it names and what that came to where the read carried them,
/// and how each is cleared.
pub(super) fn marked(marks: &[Mark]) -> Lines {
    let mut lines = Lines::default();
    if marks.is_empty() {
        return lines;
    }
    lines.spaced("Marked because a proof owed them did not hold:");
    for mark in marks {
        match &mark.stands {
            Stands::Running { because } => {
                lines.put(format!(
                    "  {} is still running: it could not be stopped again{}",
                    mark.service,
                    because
                        .as_deref()
                        .map_or_else(String::new, |because| format!(": {because}"))
                ));
                lines.put(format!(
                    "    stop it with lemonfiber down --service {}",
                    mark.service
                ));
            }
            Stands::Stopped => lines.put(format!("  {} was stopped again", mark.service)),
        }
        for one in mark.proofs.iter().flatten() {
            lines.put(format!(
                "    proof {} ({}) — {}",
                one.proof,
                one.establishes,
                super::plugin::machine::came_to(&one.came_to)
            ));
            lines.extend(super::plugin::machine::said(&one.said));
        }
        if let Some(plugin) = &mark.plugin {
            lines.put(format!(
                "    ask them again with lemonfiber plugin prove {plugin}"
            ));
        }
    }
    lines.put(
        "A mark clears once its proofs are asked again and hold. Giving what a service waits for \
         with lemonfiber settings secret, or changing what it reads with lemonfiber settings set, \
         asks them too.",
    );
    lines
}

#[cfg(test)]
mod tests;
