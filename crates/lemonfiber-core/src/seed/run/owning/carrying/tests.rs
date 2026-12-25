use super::unchanged;
use crate::plugin::Installed;
use crate::test_support::{a_placed, an_installed};

/// The part.
const PART: &str = "part";

/// A plugin whose adapter `adapter`, speaking `speaks`, fronts the part.
fn claiming(adapter: &str, speaks: &str) -> Installed {
    let mut speaker = a_placed(adapter, &[], Some(8080));
    speaker.speaks = vec![speaks.to_owned()];
    speaker.fronts = Some(PART.to_owned());
    let mut part = a_placed(PART, &[], Some(9000));
    part.config_path = "/config".to_owned();
    an_installed("plugin", vec![part, speaker])
}

/// The plugin whose adapter `adapter` claims the part.
fn claimed_by(adapter: &str) -> Installed {
    claiming(adapter, "owner.claim@1")
}

/// `installed` with its part changed by `changing`.
fn with_part(mut installed: Installed, changing: impl Fn(&mut crate::plugin::Placed)) -> Installed {
    for placed in &mut installed.services {
        if placed.service == PART {
            changing(placed);
        }
    }
    installed
}

#[test]
fn a_part_whose_data_and_claiming_adapter_stay_is_unchanged() {
    let was = claimed_by("adapter");
    let mut would = claimed_by("adapter");
    would.version = "2.0.0".to_owned();

    assert!(unchanged(&was, &would, PART));
}

#[test]
fn a_part_whose_data_moves_is_changed() {
    let was = claimed_by("adapter");
    let mounted = with_part(claimed_by("adapter"), |placed| {
        placed.fields.mount = vec![lemonfiber_manifest::container::Mount {
            from: "cache".to_owned(),
            to: "/cache".to_owned(),
            ro: false,
        }];
    });
    let moved = with_part(claimed_by("adapter"), |placed| {
        placed.config_path = "/elsewhere".to_owned();
    });
    let unkept = with_part(claimed_by("adapter"), |placed| {
        placed.takes_data = !placed.takes_data;
    });

    for would in [mounted, moved, unkept] {
        assert!(!unchanged(&was, &would, PART));
    }
}

#[test]
fn a_part_claimed_by_another_adapter_or_by_none_is_changed() {
    let was = claimed_by("adapter");

    for would in [
        claimed_by("another"),
        claiming("adapter", "media.serve@1"),
        claiming("adapter", "owner.claim@2"),
    ] {
        assert!(!unchanged(&was, &would, PART));
    }
}

#[test]
fn a_part_the_new_version_no_longer_brings_is_changed() {
    let was = claimed_by("adapter");
    let mut would = claimed_by("adapter");
    would.services.retain(|placed| placed.service != PART);

    assert!(!unchanged(&was, &would, PART));
    assert!(!unchanged(&would, &was, PART));
}
