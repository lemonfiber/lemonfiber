//! Which services of a part run behind a fence, and which of those reach the core.

use toml::Value;

use super::{Declared, Part};

/// Each capability a service reaches the core for, with the major of its contract: one over
/// whose `events` it tells the core what happened, and drawing what the core's store holds.
pub const REACHING_THE_CORE: [(&str, u32); 3] = [
    ("library.curate", 1),
    ("media.serve", 1),
    ("metrics.render", 1),
];

/// The capability of [`REACHING_THE_CORE`] whose filler's upstream reaches the core itself.
const RENDERING: &str = "metrics.render";

/// What of a fence a service's manifest has it run behind.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fence {
    /// None.
    #[default]
    None,
    /// The one it declares itself behind with `fenced`.
    Declared,
    /// One it is given for running inside the stack, or for publishing while confined.
    Given,
}

/// What of a fence `service` runs behind, which refuses it this machine: the one it declares,
/// or the one it is given where it is held inside the stack, or is confined and publishes a
/// port on a network of its own.
pub(super) fn fence(service: &Value) -> Fence {
    let network = service.get("network");
    let declares = |key: &str| {
        network
            .and_then(|network| network.get(key))
            .is_some_and(|value| value.as_bool() != Some(false))
    };
    let confined = service.get("posture").and_then(Value::as_str) == Some("confined");
    let publishes = ["port", "publish", "speaks", "metrics"]
        .iter()
        .any(|key| service.get(*key).is_some());
    if declares("fenced") {
        Fence::Declared
    } else if declares("internal")
        || (confined && publishes && !declares("via") && !declares("fronted"))
    {
        Fence::Given
    } else {
        Fence::None
    }
}

/// The capability `service` of `part` reaches the core for, where it does.
pub(super) fn reaching(part: &Part, service: &Declared) -> Option<&'static str> {
    let speaks = |one: &Declared, capability: &str, major: u32| {
        one.speaks.iter().any(|spoken| {
            spoken.split_once('@').is_some_and(|(named, version)| {
                named == capability && version.split('.').next() == Some(major.to_string().as_str())
            })
        })
    };
    REACHING_THE_CORE
        .into_iter()
        .find(|(capability, major)| {
            speaks(service, capability, *major)
                || (*capability == RENDERING
                    && part.services.iter().any(|one| {
                        one.fronts.as_deref() == Some(service.id.as_str())
                            && speaks(one, capability, *major)
                    }))
        })
        .map(|(capability, _)| capability)
}
