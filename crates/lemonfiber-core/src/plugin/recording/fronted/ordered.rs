//! Every conformance case an adapter is asked, in the order it is asked them: the case
//! starting its upstream again after every other.

use lemonfiber_contract::capabilities::media::serve;
use std::collections::BTreeMap;

use lemonfiber_contract::conformance::{filed, Case as Asks};

use super::speaking::named;
use super::{Asking, Case, Faulted, Filling, Reached, Response};

/// The operation of `media.serve` that starts the upstream again.
const RESTARTING: &str = "restart";

/// Every case of each of `contracts` an upstream filing `files` is asked, in order, with
/// each case starting the upstream again moved after every other.
fn restarting_last<'c>(
    contracts: &'c [(String, lemonfiber_contract::Capability)],
    files: &[String],
) -> Vec<(&'c str, Asks<'c>)> {
    let (restarting, rest): (Vec<_>, Vec<_>) = contracts
        .iter()
        .flat_map(|(spoken, capability)| {
            filed(capability, files)
                .into_iter()
                .map(move |case| (spoken.as_str(), case))
        })
        .partition(|(spoken, case)| {
            *spoken == lemonfiber_contract::spoken(serve::CAPABILITY, serve::MAJOR)
                && case.operation.name == RESTARTING
        });
    rest.into_iter().chain(restarting).collect()
}

impl Asking<'_> {
    /// Every case of each of `contracts` an upstream filing what this one files is asked,
    /// in order, each asked of the adapter.
    pub(super) async fn every_case(
        &self,
        reached: &Reached,
        filling: &mut Filling<'_>,
        contracts: &[(String, lemonfiber_contract::Capability)],
        heard: &BTreeMap<String, Response>,
    ) -> Result<Vec<Case>, Faulted> {
        let mut asked = Vec::new();
        for (spoken, case) in restarting_last(contracts, &self.upstream.media_types) {
            let step = named(spoken, &case.case);
            let one = self.case(reached, filling, spoken, &case, heard).await;
            let one = self
                .fences
                .after(&step, one)
                .await
                .map_err(|why| Faulted::new(&step, why, filling.made.clone()))?;
            asked.push(one);
        }
        Ok(asked)
    }
}

#[cfg(test)]
mod tests;
