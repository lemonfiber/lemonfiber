//! An update of the media server that holds the household undone behind what leads the
//! household to it: the guard at its address and the proxy at its name, which the undo stops
//! and starts again while the earlier version comes on.
//!
//! The stack is set up by a lemonfiber whose bundle pins the plugin at the earlier version, and
//! updated and undone by this build, whose bundle pins it at the later one and which trusts the
//! earlier by its list of what releases pinned. Both copies of the plugin carry one version
//! number and other images, so what runs is told by its image alone.

use std::path::Path;

use super::super::core::Core;
use super::super::door::{settled, Behind};
use super::super::invited::link;
use super::super::{applied, bridged, started_by, step, waited, Substitution, IDENTIFIES, MEMBER};
use super::{held_to, running, updated, NOTHING_FETCHED, RUNS_WITHIN};
use crate::SERVES;

/// The variable naming the lemonfiber whose bundle pins the plugin at the earlier version.
pub const RELEASE: &str = "UNDO_HOUSEHOLD_RELEASE";

/// The forms the stack runs: the library behind its guard, and the proxy.
const FORMS: [&str; 2] = ["library", "proxy"];

/// The plugin, which each of the two bundles offers at its own version.
const PLUGIN: &str = "emby";

/// Its services, the media server and the adapter in front of it.
const SERVICES: [&str; 2] = ["emby", "emby-adapter"];

/// The media server it stands in for.
const STANDS_IN_FOR: &str = "jellyfin";

/// The proxy, and the guard whose household name it answers at.
const PROXY: &str = "caddy";
const GUARD: &str = "door";

/// What the media server says of itself to anybody, and what that holds.
const SAID: (&str, &str) = ("/System/Info/Public", "ServerName");

/// Update the plugin to this build's version in a stack the lemonfiber at `release` sets up
/// beneath `root`, undo the update, and undo that, the household held to being let in each time
/// by the version that is to be on.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(release: &Path, root: &Path) {
    let substitution = Substitution {
        plugin: PLUGIN.to_owned(),
        capability: SERVES.to_owned(),
        also: Vec::new(),
        stands_in_for: STANDS_IN_FOR.to_owned(),
        settings: Vec::new(),
        tree: None,
        imports: false,
        configured: Vec::new(),
        secrets: Vec::new(),
        after_what_it_stands_in_for: false,
    };
    let settings = [(lemonfiber_manifest::container::DOMAIN, applied::DOMAIN)];
    let Some(released) = started_by(
        Core::of(release, root),
        root,
        (&FORMS, &settings, true),
        NOTHING_FETCHED,
        std::slice::from_ref(&substitution),
    ) else {
        return;
    };
    let signed_in = settled(&released.run(&["wiring"], ""), None, IDENTIFIES);
    assert_eq!(
        signed_in.as_deref(),
        Some(SERVICES[1]),
        "the household does not sign in through what it watches on"
    );
    let invited = released.run(&["invite", MEMBER], "");
    step(&invited, "invite");
    let behind = Behind::of(&released, &FORMS, &[]);
    assert!(behind.is_some(), "nothing guards the household's streams");
    let Some(behind) = behind else {
        return;
    };
    let chosen = behind.chooses(&released, (MEMBER, &link(&invited)));
    assert!(chosen.is_some(), "{MEMBER} is not held there");
    let chosen = chosen.unwrap_or_default();

    let core = Core::beneath(root);
    step(&core.run(&["seed"], ""), "seed by this build");
    let before = reached(&core, &behind, &chosen);
    let update = ["plugin", "update", PLUGIN, PLUGIN];
    held_to(&core.approved(&update), "update");
    let after = reached(&core, &behind, &chosen);
    for (was, is) in before.iter().zip(&after) {
        assert_ne!(was, is, "the update moved no image");
    }

    step(&core.run(&["undo", &updated(&core, PLUGIN)], ""), "undo");
    assert_eq!(reached(&core, &behind, &chosen), before);
    step(&core.run(&["seed"], ""), "seed after the undo");

    let again = core.run(&["undo", &updated(&core, PLUGIN)], "");
    step(&again, "the undo undone");
    assert_eq!(reached(&core, &behind, &chosen), after);
    println!("{}", super::HELD);
}

/// The image each service of the plugin runs, once the household is answered at its address
/// and through the proxy and the member signs in with the password they have `chosen`.
///
/// # Panics
///
/// Where a service does not run within [`RUNS_WITHIN`], or the household is not let in.
fn reached(core: &Core, behind: &Behind, chosen: &str) -> [String; 2] {
    let images = SERVICES.map(|service| {
        let mut image = Err(String::new());
        let runs = waited(RUNS_WITHIN, || {
            image = running(service);
            image.is_ok()
        });
        assert!(runs, "{service}: {image:?}");
        image.unwrap_or_default()
    });
    behind.answers();
    behind.lets_in(core, MEMBER, chosen);
    let household = bridged().unwrap_or_default();
    let (path, holding) = SAID;
    let mut said = Err(String::new());
    let routed = waited(RUNS_WITHIN, || {
        said = applied::routed(PROXY, (GUARD, path), &household)
            .and_then(|answered| applied::json_carrying(&answered, holding));
        said.is_ok()
    });
    assert!(routed, "{said:?}");
    images
}
