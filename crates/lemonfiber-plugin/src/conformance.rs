//! A plugin's conformance recordings, judged from its own tests by the one judge
//! `lemonfiber plugin conform`, every install and the core's build read, and the contracts
//! its adapter says it speaks, compared with its manifest as install compares them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lemonfiber_conformance::{judged_now, Judged, Speaker, Verdict};
use lemonfiber_contract::adapter::About;
use lemonfiber_contract::{Capability, Offers};

use crate::Manifest;

/// What a manifest in which no service speaks a contract comes to.
const NOTHING_SPOKEN: &str = "no service speaks a contract, so no recording was judged";

/// Each case of a contract the adapters of the plugin whose source is at `root` speak
/// that its recordings do not pass, and each file beneath them that answers no case, as
/// `contract/case — verdict`; then each contract a service speaks of which no recording
/// was read and passed, each name a service speaks that no published contract is named,
/// and that nothing was judged where no service speaks a contract; why, where its
/// manifest cannot be read; nothing where every case passes and every contract spoken
/// had a recording read.
///
/// It drives the judge on a runtime of its own, so a plugin's test calls it from a test
/// that runs on none:
/// `assert_eq!(unpassed(std::path::Path::new(env!("CARGO_MANIFEST_DIR"))), Vec::<String>::new())`.
#[must_use]
pub fn unpassed(root: &Path) -> Vec<String> {
    let published = lemonfiber_contract::capabilities::all();
    match manifest(root).and_then(|manifest| {
        let speakers = manifest.speakers();
        judged_now(root, &speakers, &published).map(|cases| (speakers, cases))
    }) {
        Ok((speakers, cases)) => cases
            .iter()
            .filter(|judged| judged.verdict != Verdict::Passed)
            .map(ToString::to_string)
            .chain(unread(root, &speakers, &published, &cases))
            .collect(),
        Err(why) => vec![why.to_string()],
    }
}

/// How what the adapter that is `service` of the plugin whose source is at `root` says it is,
/// `said`, departs from what its manifest declares that service speaks and offers, compared
/// as install compares them, then the `offers` the manifest has to hold where those depart;
/// why, where its manifest cannot be read, declares no such service or declares it speaking
/// nothing; nothing where the two are the same.
///
/// A plugin's test calls it with its adapter's own account of itself:
/// `assert_eq!(unsaid(root, "unpackerr-adapter", &unpackerr_adapter::adapter::about()), Vec::<String>::new())`.
#[must_use]
pub fn unsaid(root: &Path, service: &str, said: &About) -> Vec<String> {
    match manifest(root) {
        Ok(manifest) => match manifest.services.iter().find(|one| one.id == service) {
            Some(one) if one.speaks.is_empty() => {
                vec![format!("service {service} speaks no contract")]
            }
            Some(one) => {
                let written = (one.offers != said.offers).then(|| written(&said.offers));
                let mut departing = departs(&one.speaks, &one.offers, said);
                departing.extend(written);
                departing
            }
            None => vec![format!(
                "{} declares no service {service}",
                lemonfiber_bundle::MANIFEST
            )],
        },
        Err(why) => vec![why.to_string()],
    }
}

/// How what an adapter says it is, `said`, departs from what its manifest declares: the
/// contracts it speaks, `declared`, the two read as sets of names, each exactly as written,
/// minor and all; and what it `offers` of each, down to why no recording shows one. Nothing
/// where they are the same.
#[must_use]
pub fn departs(declared: &[String], offers: &Offers, said: &About) -> Vec<String> {
    let declared: BTreeSet<&str> = declared.iter().map(String::as_str).collect();
    let spoken: BTreeSet<&str> = said.speaks.iter().map(String::as_str).collect();
    let speaking = (spoken != declared)
        .then(|| format!("it says it speaks {spoken:?}, and its manifest says {declared:?}"));
    let contracts: BTreeSet<&String> = offers.keys().chain(said.offers.keys()).collect();
    let offering = contracts.into_iter().filter_map(|contract| {
        let (manifest, adapter) = (offers.get(contract), said.offers.get(contract));
        (manifest != adapter).then(|| {
            let operations = |held: Option<&lemonfiber_contract::Offered>| {
                held.map(|one| one.operations.clone()).unwrap_or_default()
            };
            let (manifest, adapter) = (operations(manifest), operations(adapter));
            format!(
                "it does not say of {contract:?} what its manifest does: it alone offers {:?}, and \
                 its manifest alone {:?}",
                adapter.difference(&manifest).collect::<Vec<_>>(),
                manifest.difference(&adapter).collect::<Vec<_>>()
            )
        })
    });
    speaking.into_iter().chain(offering).collect()
}

/// `offers` as the manifest of the service that offers it holds it.
fn written(offers: &Offers) -> String {
    let service = BTreeMap::from([("service", BTreeMap::from([("offers", offers)]))]);
    toml::to_string(&service).unwrap_or_default()
}

/// Each contract `speakers` name of which no recording beneath `root` was read and passed,
/// as `cases` judged them, and each name no contract `published` is named; that nothing
/// was judged, where none of them speaks anything.
fn unread(
    root: &Path,
    speakers: &[Speaker],
    published: &[Capability],
    cases: &[Judged],
) -> Vec<String> {
    if speakers.is_empty() {
        return vec![NOTHING_SPOKEN.to_owned()];
    }
    speakers
        .iter()
        .flat_map(|speaker| speaker.speaks.iter().map(move |named| (speaker, named)))
        .filter_map(|(speaker, named)| {
            let Some(spoken) = lemonfiber_contract::declared(named).and_then(|declared| {
                published
                    .iter()
                    .find(|one| one.name == declared.capability && one.major == declared.major)
            }) else {
                return Some(format!(
                    "{named} — spoken by {}, and no published contract is named so",
                    speaker.service
                ));
            };
            let contract = lemonfiber_contract::spoken(spoken.name, spoken.major);
            let read = cases.iter().any(|case| {
                case.contract == contract
                    && case.verdict == Verdict::Passed
                    && root.join(&case.recording).exists()
            });
            (!read).then(|| {
                format!(
                    "{contract} — spoken by {}, and no recording of it was read and passed",
                    speaker.service
                )
            })
        })
        .collect()
}

/// The manifest of the plugin whose source is at `root`, or why it could not be read.
fn manifest(root: &Path) -> std::io::Result<Manifest> {
    let at = root.join(lemonfiber_bundle::MANIFEST);
    std::fs::read_to_string(&at)
        .map_err(|unread| unread.to_string())
        .and_then(|text| Manifest::from_toml(&text).map_err(|unread| unread.to_string()))
        .map_err(|why| std::io::Error::other(format!("{} could not be read: {why}", at.display())))
}

#[cfg(test)]
mod tests;
