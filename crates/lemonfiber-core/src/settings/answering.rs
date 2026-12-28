//! What a setting naming more addresses its services answer at may hold, and what its value
//! has them do that is worth saying.

use lemonfiber_manifest::container::answering::{is_anywhere, strays, ANYWHERE};

use super::readers::{self, Readers};
use super::recorded::Recorded;
use crate::app::Ctx;
use crate::plugin::Installed;

/// What an entry of such a setting is.
const AN_ADDRESS: &str = "a host name or an IP address, with or without a port";

/// Why `value` cannot be written as `name`, where it names an address that is none.
pub(super) fn refusal(readers: &Readers, name: &str, value: &str) -> Option<String> {
    let found = strays(value);
    if !readers.answering.contains(name) || found.is_empty() {
        return None;
    }
    Some(format!(
        "{name} names more addresses to answer at, with a comma between them, and {} is not \
         {AN_ADDRESS}",
        found.join(", ")
    ))
}

/// What `value` of the setting `name` has the services reading it do that is worth saying:
/// that they answer at any address, or leave out each entry that is none; nothing for any
/// other value or setting.
pub(super) fn noted(readers: &Readers, name: &str, value: Option<&str>) -> Option<String> {
    let value = value.filter(|_| readers.answering.contains(name))?;
    if is_anywhere(value) {
        return Some(format!(
            "With {ANYWHERE}, the service answers at any address, so a page on the internet \
             opened in a browser in the house can read what it shows."
        ));
    }
    let found = strays(value);
    (!found.is_empty()).then(|| {
        format!(
            "The service is not told {}, which is not {AN_ADDRESS}.",
            found.join(", ")
        )
    })
}

/// Each setting of `manifest`'s services and `installed`'s recorded with an entry that is no
/// address, with those entries.
pub(crate) fn unread(
    ctx: &Ctx,
    manifest: &lemonfiber_manifest::Manifest,
    installed: &[Installed],
) -> Vec<(String, Vec<String>)> {
    let recorded = Recorded::of(ctx);
    let held = |name: &str| recorded.value(name).map(str::to_owned);
    readers::readers(manifest, installed, &held)
        .answering
        .into_iter()
        .filter_map(|name| {
            let found = strays(&held(&name)?);
            (!found.is_empty()).then_some((name, found))
        })
        .collect()
}
