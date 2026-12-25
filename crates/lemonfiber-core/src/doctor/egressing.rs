//! What each service declaring egress reaches outside the machine, and each set of hosts
//! it reaches only once opened: information, never a fault.

use async_trait::async_trait;
use lemonfiber_manifest::container::egressed::{Egress, Opens};

use super::{Category, Check, Finding, Verdict};

/// The name this check's findings carry.
pub(crate) const CHECK: &str = "services.egress";

/// The heading the findings are read under.
const TITLE: &str = "What each service reaches outside the machine";

/// One service declaring egress, as the operator's settings leave it.
pub(crate) struct Declared {
    /// The service.
    pub(crate) service: String,
    /// The hosts its egress is handed, as [`crate::egress::HOSTS`] holds them.
    pub(crate) handed: String,
    /// Each of its `opens` that is closed, in words naming it and what opens it.
    pub(crate) closed: Vec<String>,
}

impl Declared {
    /// `service`'s `egress`, as `setting` answers the operator's values.
    #[must_use]
    pub(crate) fn of(
        service: &str,
        egress: &Egress,
        setting: &dyn Fn(&str) -> Option<String>,
    ) -> Self {
        Self {
            service: service.to_owned(),
            handed: crate::egress::hosts(egress, setting),
            closed: egress
                .opens
                .iter()
                .filter(|opens| !crate::egress::is_open(opens, setting))
                .map(closed)
                .collect(),
        }
    }
}

/// `opens`, closed, by its name and the setting or mode that opens it.
fn closed(opens: &Opens) -> String {
    let by = match &opens.plex_link {
        Some(mode) => format!("{} is {mode}", crate::plex_link::SETTING),
        None => format!(
            "{} {} on",
            opens.settings.join(" and "),
            if opens.settings.len() > 1 {
                "are"
            } else {
                "is"
            }
        ),
    };
    format!("{} is closed; it opens while {by}", opens.name)
}

/// Names what each service declaring egress reaches and what stays closed to it.
pub(crate) struct EgressCheck {
    /// Each service declaring egress.
    declared: Vec<Declared>,
}

impl EgressCheck {
    /// A check over `declared`.
    #[must_use]
    pub(crate) const fn new(declared: Vec<Declared>) -> Self {
        Self { declared }
    }
}

#[async_trait]
impl Check for EgressCheck {
    fn category(&self) -> Category {
        Category::Services
    }

    async fn run(&self) -> Vec<Finding> {
        findings(&self.declared)
    }
}

/// One finding for each of `declared`, skipped where no service declares egress.
fn findings(declared: &[Declared]) -> Vec<Finding> {
    if declared.is_empty() {
        return vec![Finding::in_category(
            Category::Services,
            CHECK,
            TITLE,
            Verdict::Skipped {
                reason: "no service declares egress".to_owned(),
            },
        )];
    }
    declared
        .iter()
        .map(|one| {
            let reaches = if one.handed.is_empty() {
                format!(
                    "{} reaches nothing outside the machine, and runs with no egress while \
                     nothing is open to it",
                    one.service
                )
            } else {
                format!(
                    "{} reaches {} through its egress, and nothing else outside the machine",
                    one.service,
                    one.handed.replace(',', ", ")
                )
            };
            let note = std::iter::once(reaches)
                .chain(one.closed.iter().cloned())
                .collect::<Vec<_>>()
                .join(". ");
            Finding::in_category(
                Category::Services,
                CHECK,
                TITLE,
                Verdict::Pass { note: Some(note) },
            )
            .about(&one.service)
        })
        .collect()
}

#[cfg(test)]
mod tests;
