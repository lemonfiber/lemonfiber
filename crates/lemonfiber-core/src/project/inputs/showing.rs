//! The asks of `dashboard.show`: each joins its service and the page that shows whether it is
//! up, whose own server asks it, and never the adapter in front of that page.

use lemonfiber_contract::capabilities::dashboard::show;
use lemonfiber_manifest::Manifest;

use super::Ask;
use crate::app::showing::panels::checked_by_the_page;
use crate::plugin::Installed;
use crate::wiring::{Chosen, Fillers};

/// Each service of `manifest` and of `installed` whose entry is given a check, by id.
pub(super) fn checked(
    manifest: &Manifest,
    installed: &[Installed],
    chosen: &Chosen,
) -> Vec<String> {
    let fillers = Fillers::of(manifest, installed, chosen, None);
    checked_by_the_page(&manifest.services, installed, &fillers)
}

/// `asks` with each ask of `dashboard.show` reaching `page`, the service whose page shows the
/// panel list, and one made by each of `checked` that makes none.
pub(super) fn joining(asks: Vec<Ask>, checked: Vec<String>, page: &str) -> Vec<Ask> {
    let (mut shown, mut others): (Vec<Ask>, Vec<Ask>) = asks
        .into_iter()
        .partition(|ask| ask.capability == show::CAPABILITY);
    for ask in &mut shown {
        page.clone_into(&mut ask.reached);
    }
    for asker in checked {
        if !shown.iter().any(|ask| ask.asker == asker) {
            shown.push(Ask {
                asker,
                capability: show::CAPABILITY.to_owned(),
                files: None,
                reached: page.to_owned(),
            });
        }
    }
    others.append(&mut shown);
    others
}
