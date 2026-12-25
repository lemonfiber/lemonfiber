use lemonfiber_manifest::container::{Mount, Rehearsal, UserMode};

use super::unchanged;
use crate::plugin::{Installed, Placed};
use crate::test_support::{a_placed, an_installed};

/// The part.
const PART: &str = "part";

/// A plugin whose adapter `adapter`, speaking `speaks`, fronts the part.
fn claiming(adapter: &str, speaks: &str) -> Installed {
    let mut speaker = a_placed(adapter, &[], Some(8080));
    speaker.speaks = vec![speaks.to_owned()];
    speaker.fronts = Some(PART.to_owned());
    speaker
        .upstream
        .insert("password".to_owned(), "part:password".to_owned());
    let mut part = a_placed(PART, &[], Some(9000));
    part.config_path = "/config".to_owned();
    an_installed("plugin", vec![part, speaker])
}

/// The plugin whose adapter `adapter` claims the part.
fn claimed_by(adapter: &str) -> Installed {
    claiming(adapter, "owner.claim@1")
}

/// The plugin with the service `service` changed by `changing`.
fn with(service: &str, changing: impl Fn(&mut Placed)) -> Installed {
    let mut installed = claimed_by("adapter");
    for placed in &mut installed.services {
        if placed.service == service {
            changing(placed);
        }
    }
    installed
}

/// A change made to a service.
type Changing = fn(&mut Placed);

/// A further mount of `from` at `to`.
fn mounting(from: &str, to: &str) -> Mount {
    Mount {
        from: from.to_owned(),
        to: to.to_owned(),
        ro: false,
    }
}

#[test]
fn a_part_whose_state_and_claiming_adapter_stay_is_unchanged_whatever_else_moves() {
    let was = claimed_by("adapter");
    let mut renewed = claimed_by("adapter");
    renewed.version = "2.0.0".to_owned();
    let reimaged = with(PART, |placed| {
        placed.image = "example.invalid/another".to_owned();
        placed.digest = "sha256:another".to_owned();
        placed.tag = "2.0.0".to_owned();
        placed.fields.args = vec!["--verbose".to_owned()];
        placed.fields.rebuilt = vec!["cache".to_owned()];
        placed.listens = Some(9001);
    });

    for would in [renewed, reimaged] {
        assert!(unchanged(&was, &would, PART));
    }
}

#[test]
fn a_part_whose_state_moves_is_hidden_or_is_discarded_is_changed() {
    let was = claimed_by("adapter");
    let changes: [(&str, Changing); 11] = [
        ("a mount", |placed| {
            placed.fields.mount = vec![mounting("cache", "/cache")];
        }),
        ("a moved mount", |placed| {
            placed.fields.mount = vec![mounting("cache", "/elsewhere")];
        }),
        ("the configuration directory", |placed| {
            placed.config_path = "/elsewhere".to_owned();
        }),
        ("a read-only configuration directory", |placed| {
            placed.fields.config_ro = true;
        }),
        ("the library", |placed| {
            placed.takes_data = !placed.takes_data;
        }),
        ("a read-only library", |placed| {
            placed.fields.data_ro = true;
        }),
        ("a shared configuration directory", |placed| {
            placed.fields.shares_config = Some("/shared".to_owned());
        }),
        ("a rehearsal sibling", |placed| {
            placed.fields.rehearsal = Some(Rehearsal {
                service: "sibling".to_owned(),
                at: "/sibling".to_owned(),
            });
        }),
        ("a scratch path", |placed| {
            placed.fields.tmpfs = vec!["/config/cache".to_owned()];
        }),
        ("who it runs as", |placed| {
            placed.fields.user_mode = Some(UserMode::Uid);
        }),
        ("what it moves in place of", |placed| {
            placed.replaces = Some("stacks-own".to_owned());
        }),
    ];

    for (what, changing) in changes {
        assert!(!unchanged(&was, &with(PART, changing), PART), "{what}");
    }
    let fronting = with(PART, |placed| placed.fronts = Some("another".to_owned()));
    assert!(!unchanged(&was, &fronting, PART), "what it fronts");
}

#[test]
fn a_part_claimed_by_another_adapter_by_none_or_pointed_elsewhere_is_changed() {
    let was = claimed_by("adapter");
    let repointed = with("adapter", |placed| {
        placed
            .upstream
            .insert("password".to_owned(), "part:another".to_owned());
    });

    for would in [
        claimed_by("another"),
        claiming("adapter", "media.serve@1"),
        claiming("adapter", "owner.claim@2"),
        repointed,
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

#[test]
fn a_part_whose_claim_its_update_read_open_is_named_by_the_part_not_the_adapter() {
    let would = claimed_by("adapter");
    let proving = |of: &str, came_to: Option<crate::plugin::Verdict>| crate::plugin::Proving {
        proof: format!("{of}-proof"),
        establishes: String::new(),
        of: Some(of.to_owned()),
        asks: String::new(),
        why: String::new(),
        came_to,
    };
    let open = || {
        Some(crate::plugin::Verdict::Open {
            why: "no code".to_owned(),
        })
    };
    let proofs = [
        proving("adapter", open()),
        proving(PART, Some(crate::plugin::Verdict::Passed)),
        proving("elsewhere", open()),
        proving("adapter", None),
    ];

    assert_eq!(super::read_open(&would, &proofs), [PART.to_owned()]);
}
