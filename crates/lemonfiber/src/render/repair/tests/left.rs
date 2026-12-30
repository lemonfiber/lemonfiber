//! What a reversal says of a change it leaves as it is.

use super::{putting_back, reversed};
use lemonfiber_core::journal::{Action, Undo};

#[test]
fn the_overlay_is_said_to_be_left_as_it_is() {
    let undos = vec![Undo {
        target: "/cfg/overlay.yml".to_owned(),
        action: Action::Leave {
            path: "/cfg/overlay.yml".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("the overlay /cfg/overlay.yml left as it is"),
        "{said}"
    );
}

#[test]
fn a_replaced_certificate_is_said_to_be_left_as_it_is() {
    let undos = vec![Undo {
        target: "jellyfin".to_owned(),
        action: Action::Unreplaced {
            service: "jellyfin".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("the internal certificate of jellyfin left as it is"),
        "{said}"
    );
}

#[test]
fn a_replaced_pinned_certificate_is_said_to_be_left_as_it_is() {
    let undos = vec![Undo {
        target: "companion".to_owned(),
        action: Action::Unrepinned,
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("the certificate paired phones pin left as it is"),
        "{said}"
    );
}

#[test]
fn a_guard_moved_in_place_is_said_to_be_left_on_its_plugin() {
    let undos = vec![Undo {
        target: "decline".to_owned(),
        action: Action::Unmoved {
            service: "decline".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(said.contains("decline left on its plugin"), "{said}");
}

#[test]
fn a_quality_sync_is_said_to_be_left_as_it_left_the_curator() {
    let undos = vec![Undo {
        target: "Sonarr".to_owned(),
        action: Action::Unsynced {
            curator: "Sonarr".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("Sonarr left as the quality sync left it"),
        "{said}"
    );
}

#[test]
fn a_route_out_is_said_to_be_left_as_the_apply_handed_it() {
    let undos = vec![Undo {
        target: "seerr".to_owned(),
        action: Action::Unrouted {
            service: "seerr".to_owned(),
        },
    }];
    let said = reversed(&putting_back(undos, Vec::new())).text();
    assert!(
        said.contains("seerr's way out of the machine left as the apply handed it"),
        "{said}"
    );
}
