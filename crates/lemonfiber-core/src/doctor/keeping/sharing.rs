//! Which services' credentials would be kept under one name.

use std::collections::BTreeMap;

use async_trait::async_trait;

use crate::config::credentials::ORDINALS_KEY;
use crate::doctor::{Category, Check, Finding, Reported, Verdict};
use crate::error::codes::cred::NAME_SHARED;
use crate::error::{Problem, Remedy};
use crate::origin::Origin;
use crate::platform::HOST_OS;
use crate::wiring::Fillers;

/// The name this check reports against.
const CHECK: &str = "credentials.sharing-a-name";

/// The heading an operator reads this under.
const TITLE: &str = "Credentials that would share a name";

/// Names the services whose credentials are kept under no name, since each would take the other's.
pub(super) struct SharingCheck {
    /// Each name more than one service would take, with those services.
    clashing: BTreeMap<String, Vec<String>>,
    /// The numbers that would tell them apart, as the setting holds them.
    apart: String,
}

impl SharingCheck {
    /// A check of the names the credentials of `fillers` are given.
    #[must_use]
    pub(super) fn of(fillers: &Fillers) -> Self {
        Self {
            clashing: fillers.clashing(),
            apart: fillers.apart().written(),
        }
    }

    /// What the operator is told of them.
    fn shared(&self) -> Problem {
        let mut sharing: Vec<String> = self
            .clashing
            .values()
            .map(|services| services.join(" and "))
            .collect();
        sharing.sort();
        sharing.dedup();
        let names: Vec<&str> = self.clashing.keys().map(String::as_str).collect();
        Problem::new(
            NAME_SHARED,
            format!(
                "The credentials of {} would be kept under one name",
                sharing.join(", and those of ")
            ),
            format!(
                "They hold the same number in {ORDINALS_KEY}, the setting that tells their \
                 credentials apart, so lemonfiber keeps and reads neither."
            ),
            Remedy::new("Give each its own number").with_detail(format!(
                "lemonfiber config set {ORDINALS_KEY} {}",
                crate::shell::typed(&self.apart, HOST_OS)
            )),
        )
        .with_detail(names.join(", "))
    }
}

#[async_trait]
impl Check for SharingCheck {
    fn category(&self) -> Category {
        Category::Credentials
    }

    fn reports(&self) -> Option<Reported> {
        Some(Reported {
            check: CHECK.to_owned(),
            service: None,
            origin: Origin::Bundled,
        })
    }

    async fn run(&self) -> Vec<Finding> {
        ran(self)
    }
}

/// Whether two services' credentials would be kept under one name.
fn ran(check: &SharingCheck) -> Vec<Finding> {
    let verdict = if check.clashing.is_empty() {
        Verdict::Pass {
            note: Some("each service's are kept under names of its own".to_owned()),
        }
    } else {
        Verdict::Warn(check.shared())
    };
    vec![Finding::in_category(
        Category::Credentials,
        CHECK,
        TITLE,
        verdict,
    )]
}

#[cfg(test)]
mod tests;
