//! Undoing the update of each plugin the stack's update brought along, and undoing that.

use std::collections::BTreeMap;

use serde_json::Value;

use super::super::core::Core;
use super::super::{step, undoing};
use super::{at, listed, running};

/// Every plugin the history of `core` offers to go back on, with each service it runs.
fn undoable(core: &Core) -> BTreeMap<String, Vec<String>> {
    listed(&core.run(&["history"], ""), "/data/changes")
        .filter_map(|change| {
            let update = change.get("update")?;
            let services = update.get("services")?.as_array()?;
            let named = services.iter().map(|one| at(one, "/service").to_owned());
            Some((at(update, "/plugin").to_owned(), named.collect()))
        })
        .collect()
}

/// Undo the update of each plugin that can be undone, holding every service of it to running
/// the image of `before` the update, then undo that, holding each to the image it was
/// `brought` to.
///
/// The release is only where an older copy of a plugin comes from: nothing the product does
/// is there for it, and what only that release breaks here takes this step out.
///
/// # Panics
///
/// Where none can be, none runs another image for it, or one does not come back to either.
pub(super) fn there_and_back(
    core: &Core,
    left_out: Option<&str>,
    before: &BTreeMap<String, Value>,
    brought: &BTreeMap<String, Value>,
) {
    let image = |held: &BTreeMap<String, Value>, service: &str| {
        held.get(service)
            .map(|one| at(one, "/Config/Image").to_owned())
    };
    let undoable = undoable(core);
    println!("What can be undone: {undoable:?}.");
    let mut moved = false;
    for (plugin, services) in &undoable {
        for (what, wanted) in [("undone", before), ("undone twice", brought)] {
            let undo = core.run(&["undo", &undoing::updated(core, plugin)], "");
            step(&undo, &format!("the update of {plugin} {what}"));
            let runs = running(&format!("this build, {plugin} {what}"), left_out);
            for service in services {
                assert_eq!(
                    image(&runs, service),
                    image(wanted, service),
                    "{service} of {plugin} {what}"
                );
            }
        }
        moved |= services
            .iter()
            .any(|service| image(before, service) != image(brought, service));
    }
    assert!(moved, "no update that can be undone moved an image");
}
