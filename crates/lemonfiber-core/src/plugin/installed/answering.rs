//! Where each installed service answers.

/// Where a service published on this machine is reached.
///
/// The loopback address rather than the label a household service also answers on: a
/// plugin's service is asked by lemonfiber, from the machine its container runs on, and
/// the published port is what is there whichever tier the service is on. The same
/// address the bundled services are proved at.
const HERE: &str = "http://127.0.0.1";

/// Where each installed service answers, by the id its manifest gave it: the one answer
/// an install's proofs and the doctor's contributed rows both read.
///
/// A service that publishes no port is absent rather than present with a guessed
/// address, which is what lets a caller say *there is nowhere to ask it* instead of
/// asking somewhere and reporting what that answered. So is a proxy's own service where
/// `named` says no domain a network resolves is recorded, since the project then
/// publishes none of its own ports, and so is each of `unpublished`, a request service whose
/// owner does not exist yet.
#[must_use]
pub fn answering(
    installed: &[super::Installed],
    named: bool,
    unpublished: &std::collections::BTreeSet<String>,
) -> std::collections::BTreeMap<String, String> {
    installed
        .iter()
        .flat_map(|one| {
            let proxy = (!named).then(|| one.proxy()).flatten();
            one.services
                .iter()
                .filter(move |placed| proxy.is_none_or(|proxy| proxy.service != placed.service))
        })
        .filter(|placed| !unpublished.contains(&placed.service))
        .filter_map(|placed| {
            placed
                .published()
                .map(|port| (placed.service.clone(), format!("{HERE}:{port}")))
        })
        .collect()
}
