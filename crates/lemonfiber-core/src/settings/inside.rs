//! The setting that holds a service inside the stack while it is on: how it is listed, what
//! moving it does, and what the engine is asked before it is turned on.

use std::collections::BTreeMap;

use lemonfiber_manifest::container::inside::{Decided, FIELD, OFF, ON};
use lemonfiber_manifest::container::Network;
use lemonfiber_manifest::Manifest;

use super::choosing::Outside;
use super::readers::Readers;
use crate::app::Ctx;
use crate::error::codes::stack::FENCE_UNHELD;
use crate::error::{Problem, Remedy, State};
use crate::model::{Choosable, Reader, Wanted};
use crate::plugin::Installed;

/// The two values it takes.
const VALUES: [&str; 2] = [ON, OFF];

/// What turning it on says of the engine before it is done.
const ASKED_FIRST: &str = "lemonfiber asks the engine first whether its containers can hold a \
                           fence, and changes nothing where it was not shown that they can.";

/// One service a setting holds inside the stack, and that setting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Held {
    /// The service.
    service: String,
    /// The setting, with what it says.
    decided: Decided,
}

impl Held {
    /// `service`, where a setting its `network` names decides whether it is held.
    pub(crate) fn of(service: &str, network: Option<&Network>) -> Option<Self> {
        Some(Self {
            service: service.to_owned(),
            decided: network?.internal.decided()?.clone(),
        })
    }

    /// The setting.
    pub(crate) fn setting(&self) -> &str {
        &self.decided.setting
    }

    /// What the setting is for.
    pub(crate) fn description(&self) -> &str {
        &self.decided.description
    }

    /// The service reading the setting, off while the operator set none.
    pub(crate) fn reader(&self) -> Reader {
        Reader {
            service: self.service.clone(),
            variable: FIELD.to_owned(),
            default: Some(OFF.to_owned()),
            needs: BTreeMap::new(),
            met: true,
        }
    }

    /// The values the setting takes, with what the service does under each.
    pub(crate) fn choices(&self) -> Vec<Choosable> {
        [(ON, &self.decided.on), (OFF, &self.decided.off)]
            .into_iter()
            .map(|(value, does)| Choosable {
                value: value.to_owned(),
                needs: BTreeMap::new(),
                open: true,
                description: Some(does.clone()),
            })
            .collect()
    }

    /// What moving the setting to `value` does, and that the engine is asked first where it
    /// is turned on.
    pub(crate) fn consequence(&self, value: Option<&str>) -> String {
        if value == Some(ON) {
            format!("{} {ASKED_FIRST}", self.decided.on)
        } else {
            self.decided.off.clone()
        }
    }

    /// What its service waits for where `recorded` says the setting holds neither of its two
    /// values.
    pub(crate) fn wanted(&self, recorded: &dyn Fn(&str) -> Option<String>) -> Option<Wanted> {
        let outside = self.outside(recorded(self.setting())?)?;
        Some(Wanted::Setting {
            setting: outside.setting,
            choices: Some(outside.choices),
            description: Some(self.description().to_owned()),
        })
    }

    /// The setting left holding `value`, where that is neither of its two.
    fn outside(&self, value: String) -> Option<Outside> {
        (!VALUES.contains(&value.as_str())).then(|| Outside {
            setting: self.setting().to_owned(),
            value,
            choices: VALUES.map(str::to_owned).to_vec(),
        })
    }
}

/// Each service of `manifest`'s and `installed`'s a setting holds inside the stack.
fn every<'a>(
    manifest: &'a Manifest,
    installed: &'a [Installed],
) -> impl Iterator<Item = Held> + 'a {
    manifest
        .services
        .iter()
        .filter_map(|service| Held::of(&service.id, service.network.as_ref()))
        .chain(
            installed
                .iter()
                .flat_map(|one| &one.services)
                .filter_map(|placed| Held::of(&placed.service, placed.fields.network.as_ref())),
        )
}

/// Each setting of `changing` that holds a service of `manifest`'s or `installed`'s inside
/// the stack and would be left at neither of its two values.
pub(super) fn outside(
    manifest: &Manifest,
    installed: &[Installed],
    changing: &BTreeMap<&str, Option<&str>>,
) -> Vec<Outside> {
    every(manifest, installed)
        .filter_map(|held| {
            let value = changing.get(held.setting()).copied().flatten()?;
            held.outside(value.to_owned())
        })
        .collect()
}

/// Ask the engine whether its containers hold a fence's rules, where `changing` turns on a
/// setting `readers` say holds a service inside the stack, and keep what it answers for the
/// project the change writes; whether it was asked.
///
/// # Errors
///
/// Where it was not shown that they do, naming the service and why, with nothing changed.
pub(super) async fn asked(
    ctx: &Ctx,
    readers: &Readers,
    changing: &BTreeMap<&str, Option<&str>>,
) -> Result<bool, Box<Problem>> {
    let turned_on = changing
        .iter()
        .filter(|(_, value)| **value == Some(ON))
        .find_map(|(setting, _)| readers.inside.get(*setting));
    let Some(held) = turned_on else {
        return Ok(false);
    };
    crate::app::project::fence_shown(ctx, lemonfiber_bundled::FENCE)
        .await
        .map(|()| true)
        .map_err(|why| Box::new(unheld(held, &why)))
}

/// The refusal of turning on the setting of `held`, where the engine's containers were not
/// shown to hold a fence's rules.
fn unheld(held: &Held, why: &str) -> Problem {
    Problem::new(
        FENCE_UNHELD,
        format!(
            "{} was not turned on, because {} runs inside the stack only behind a fence, and \
             the engine's containers were not shown to hold one",
            held.setting(),
            held.service
        ),
        format!(
            "Nothing was changed: {} holds what it held, and {} runs as it did.",
            held.setting(),
            held.service
        ),
        Remedy::new(
            "Check the container engine is running and the fence's image can be fetched, or \
             run the stack on an engine whose containers hold nftables rules, then set it again",
        ),
    )
    .with_detail(why.to_owned())
    .in_state(State::Guided)
}
