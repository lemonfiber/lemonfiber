//! What a third-party plugin's asks would carry that only a grant lets cross.

use crate::seed::State;
use crate::wiring::{Fillers, Holder};

use super::{Pairing, Unmade};

/// One credential a connection made for a third-party plugin's ask would carry, which
/// crosses to it only on a grant the operator gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Carried {
    /// The plugin whose service asks.
    pub(crate) plugin: String,
    /// The plugin's service that asks.
    pub(crate) asks: String,
    /// What it asks for.
    pub(crate) capability: String,
    /// The setting the credential is held under.
    pub(crate) credential: String,
    /// The service whose credential it is.
    pub(crate) of: String,
}

/// Every credential a connection made for one of a third-party plugin's asks would carry,
/// as the wiring `fillers` holds settles it: each pairing that comes to a connection once
/// the credential is let cross, and only a grant lets it.
pub(crate) fn carried(fillers: &Fillers) -> Vec<Carried> {
    super::asked(fillers)
        .filter_map(|(asker, answering, contract, ask, filler)| {
            let Holder::ThirdParty(plugin) = answering.holder() else {
                return None;
            };
            if crate::wiring::crosses(filler.holder(), answering.holder()) {
                return None;
            }
            let credential = fillers.credential(filler)?;
            super::shaped(fillers, (asker, answering, contract), ask, filler).ok()?;
            Some(Carried {
                plugin: plugin.to_owned(),
                asks: asker.id.clone(),
                capability: ask.capability.clone(),
                credential,
                of: filler.id.clone(),
            })
        })
        .collect()
}

/// What a pairing refused for want of a grant comes to where the grant is all it wants:
/// its asker is a third-party plugin's, the filler holds a credential, and the two come to
/// a connection once that credential is let cross.
pub(super) fn ungranted(fillers: &Fillers, pairing: &Pairing<'_>, why: Unmade) -> Option<State> {
    if why != Unmade::Asked {
        return None;
    }
    let answering = fillers.fronting(pairing.asker).unwrap_or(pairing.asker);
    let Holder::ThirdParty(plugin) = answering.holder() else {
        return None;
    };
    let contract = super::asking(answering, &pairing.ask.capability)?;
    super::shaped(
        fillers,
        (pairing.asker, answering, contract),
        pairing.ask,
        pairing.filler,
    )
    .ok()?;
    let credential = fillers.credential(pairing.filler)?;
    Some(State::NotGranted {
        cure: crate::plugin::grant_command(plugin, &credential),
        credential,
    })
}
