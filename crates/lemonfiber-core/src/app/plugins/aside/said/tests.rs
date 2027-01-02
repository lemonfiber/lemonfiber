use std::path::{Path, PathBuf};

use lemonfiber_manifest::container::Mount;

use super::Said;
use crate::test_support::{a_placed, an_installed};

/// A version mounting `cache`, `books` and `data`, saying of the last two what `says` tells.
fn version(says: bool) -> crate::plugin::Installed {
    let mount = |from: &str| Mount {
        from: from.to_owned(),
        to: format!("/{from}"),
        ro: false,
        spared: says && from == "books",
        state: (says && from == "data").then(|| "its database".to_owned()),
        index: None,
    };
    let mut placed = a_placed("tracker", &[], None);
    placed.fields.mount = ["cache", "books", "data"].map(mount).to_vec();
    an_installed("tracker", vec![placed])
}

/// What one version says counts for the other, whichever comes back.
#[test]
fn what_either_version_says_counts_and_the_rest_is_unsaid() {
    let stack = Path::new("/stack");
    let at = |name: &str| PathBuf::from("/stack/mounts/tracker").join(name);
    let (earlier, later) = (version(false), version(true));

    for versions in [[&earlier, &later], [&later, &earlier]] {
        let said = Said::of(versions, stack);
        assert_eq!(
            said.state.into_iter().collect::<Vec<_>>(),
            [(at("data"), "its database".to_owned())]
        );
        assert_eq!(said.unsaid, [at("cache")]);
    }
    let mut spared = version(true);
    for one in &mut spared.services {
        for mount in &mut one.fields.mount {
            mount.spared = true;
            mount.state = None;
        }
    }
    assert_eq!(Said::of([&later, &spared], stack), Said::default());
    let said = Said::of([&earlier, &earlier], stack);
    assert_eq!(said.unsaid, [at("books"), at("cache"), at("data")]);
}
