use lemonfiber_bundled::{Earlier, EARLIER};

use super::{behind, holds, since, stands_for, Behind, FirstParty, EMBEDDED, TRUSTED};
use crate::test_support::{an_installed, A_TREE};

fn komga(manifest: &str, tree: &str) -> crate::plugin::Installed {
    let mut installed = an_installed("komga", Vec::new());
    installed.manifest = manifest.to_owned();
    installed.tree = tree.to_owned();
    installed
}

const SET: [FirstParty; 1] = [FirstParty {
    plugin: "komga",
    manifest: "ab12",
    tree: A_TREE,
}];

#[test]
fn a_plugin_is_first_party_only_by_id_manifest_and_tree_alike() {
    assert!(holds(&SET, &komga("ab12", A_TREE)));
    assert!(!holds(&SET, &komga("cd34", A_TREE)));
    assert!(!holds(&SET, &komga("ab12", "sha256:another-tree")));
    assert!(!holds(&SET, &an_installed("kavita", Vec::new())));
    assert!(!holds(EMBEDDED, &komga("ab12", A_TREE)));
}

#[test]
fn a_pin_without_a_tree_trusts_no_install_however_recorded() {
    let set = [FirstParty { tree: "", ..SET[0] }];
    assert!(!holds(&set, &komga("ab12", "")));
}

#[test]
fn every_embedded_first_party_plugin_names_its_tree() {
    assert!(EMBEDDED.iter().all(|one| one.tree.starts_with("sha256:")));
}

/// The place goes by the id a build names and the recorded `replaces`, whichever copy was
/// installed; what the plugin is trusted with goes by its digests.
#[test]
fn a_part_from_another_copy_keeps_its_place_and_is_not_first_party() {
    let mut placed = crate::test_support::a_placed("komga", &[], Some(25600));
    placed.replaces = Some("komga".to_owned());
    let mut behind = an_installed("komga", vec![placed.clone()]);
    behind.manifest = "cd34".to_owned();
    let elsewhere = an_installed("kavita", vec![placed.clone()]);
    placed.replaces = None;
    let beside = an_installed("komga", vec![placed]);

    assert!(stands_for(&SET, &behind, "komga"));
    assert!(!holds(&SET, &behind));
    assert!(!stands_for(&SET, &behind, "jellyfin"));
    assert!(!stands_for(&SET, &elsewhere, "komga"));
    assert!(!stands_for(&SET, &beside, "komga"));
    assert!(!stands_for(&[], &behind, "komga"));
}

/// What earlier releases shipped is trusted beside what this build does, but for what was
/// withdrawn, and names none of this build's own copies.
#[test]
fn every_earlier_copy_that_was_not_withdrawn_is_trusted() {
    assert!(!EARLIER.is_empty());
    assert!(EMBEDDED.iter().all(|one| TRUSTED.contains(one)));
    for one in EARLIER {
        assert_eq!(
            TRUSTED.contains(&one.first_party),
            one.withdrawn.is_none(),
            "{one:?}"
        );
        assert!(!EMBEDDED.contains(&one.first_party), "{one:?}");
    }
}

/// A copy is said with the release that shipped it and why it was withdrawn, and one no
/// release shipped with neither.
#[test]
fn a_copy_is_said_with_its_release_and_why_it_was_withdrawn() {
    let earlier = [Earlier {
        first_party: SET[0],
        release: "0.19.2",
        withdrawn: Some("it handed out its key"),
    }];

    assert_eq!(
        since(&earlier, &komga("ab12", A_TREE)),
        Behind {
            release: Some("0.19.2"),
            withdrawn: Some("it handed out its key"),
        }
    );
    assert_eq!(
        since(&earlier, &komga("cd34", A_TREE)),
        Behind {
            release: None,
            withdrawn: None,
        }
    );
}

/// Only a plugin whose id this build ships can be behind.
#[test]
fn a_plugin_this_build_does_not_ship_is_never_behind() {
    assert_eq!(behind(&komga("ab12", A_TREE)), None);
    assert!(behind(&an_installed("jellyfin", Vec::new())).is_some());
}
