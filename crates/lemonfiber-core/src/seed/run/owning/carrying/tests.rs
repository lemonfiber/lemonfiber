use lemonfiber_manifest::container::{Constant, Mount, Rehearsal, UserMode, Value};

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
    part.fields.joins = vec![DATABASE.to_owned(), CACHE.to_owned()];
    part.fields.with = Some(TRACKER.to_owned());
    let mut database = a_placed(DATABASE, &[], Some(5432));
    database.config_path = "/var/lib/postgresql/data".to_owned();
    let mut tracker = a_placed(TRACKER, &[], None);
    tracker.fields.joins = vec![QUEUE.to_owned(), PART.to_owned()];
    let mut queue = a_placed(QUEUE, &[], None);
    queue.fields.with = Some(TRACKER.to_owned());
    let siblings = [database, a_placed(CACHE, &[], None), tracker, queue];
    let loose = a_placed(LOOSE, &[], None);
    an_installed(
        "plugin",
        [part, speaker, loose].into_iter().chain(siblings).collect(),
    )
}

/// The sibling the part keeps its database in, joined on the plugin's network.
const DATABASE: &str = "database";

/// Another sibling the part joins.
const CACHE: &str = "cache";

/// The sibling the part runs beside.
const TRACKER: &str = "tracker";

/// The sibling the tracker joins, and so the part through it; it runs beside the tracker.
const QUEUE: &str = "queue";

/// A sibling the part is not bound to.
const LOOSE: &str = "loose";

/// The variable `name` set to `text`.
fn setting(name: &str, text: &str) -> std::collections::BTreeMap<String, Value> {
    [(
        name.to_owned(),
        Value::Constant(Constant::Text(text.to_owned())),
    )]
    .into()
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
        spared: false,
        state: None,
        index: None,
    }
}

#[test]
fn a_part_whose_state_and_claiming_adapter_stay_is_unchanged_whatever_else_moves() {
    let was = claimed_by("adapter");
    let mut renewed = claimed_by("adapter");
    renewed.version = "2.0.0".to_owned();
    let reached = with(PART, |placed| {
        placed.fields.rebuilt = vec!["cache".to_owned()];
        placed.fields.accounts_in = vec![DATABASE.to_owned()];
        placed.fields.pictures = Some("/icons".to_owned());
        placed.listens = Some(9001);
        placed.fields.joins.reverse();
    });
    let loosened = with(LOOSE, |placed| {
        placed.config_path = "/elsewhere".to_owned();
    });

    for would in [renewed, reached, loosened] {
        assert!(unchanged(&was, &would, PART));
    }
}

#[test]
fn a_part_whose_tag_digest_and_base_alone_move_is_unchanged() {
    let was = claimed_by("adapter");
    let bumped = |placed: &mut Placed| {
        placed.digest = "sha256:another".to_owned();
        placed.tag = "2.0.0".to_owned();
        placed.built_on = Some(lemonfiber_plugin::BuiltOn {
            image: "example.invalid/upstream".to_owned(),
            release: "2.0.0".to_owned(),
        });
    };

    assert!(unchanged(&was, &with(PART, bumped), PART));
    assert!(unchanged(&was, &with(DATABASE, bumped), PART));
}

#[test]
fn a_part_whose_state_moves_is_hidden_or_is_discarded_is_changed() {
    let was = claimed_by("adapter");
    let changes: [(&str, Changing); 12] = [
        ("a mount", |placed| {
            placed.fields.mount = vec![mounting("cache", "/cache")];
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
        ("another image", |placed| {
            placed.image = "example.invalid/another".to_owned();
        }),
        ("its environment", |placed| {
            placed.fields.env = setting("DATA_FOLDER", "/elsewhere");
        }),
        ("its arguments", |placed| {
            placed.fields.args = vec!["--data=/elsewhere".to_owned()];
        }),
        ("its starting files", |placed| {
            placed.starting = Some("sha256:another".to_owned());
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

    let changes: [(&str, Changing); 3] = [
        ("a shared configuration directory", |placed| {
            placed.fields.shares_config = Some("/shared".to_owned());
        }),
        ("a rehearsal sibling", |placed| {
            placed.fields.rehearsal = Some(Rehearsal {
                service: "sibling".to_owned(),
                at: "/sibling".to_owned(),
            });
        }),
        ("a mount", |placed| {
            placed.fields.mount = vec![mounting("config", "/part-config")];
        }),
    ];

    for would in [
        claimed_by("another"),
        claiming("adapter", "media.serve@1"),
        claiming("adapter", "owner.claim@2"),
        repointed,
    ] {
        assert!(!unchanged(&was, &would, PART));
    }
    for (what, changing) in changes {
        assert!(!unchanged(&was, &with("adapter", changing), PART), "{what}");
    }
}

#[test]
fn a_part_whose_bound_sibling_keeps_its_state_elsewhere_or_is_gone_is_changed() {
    let was = claimed_by("adapter");
    let changes: [(&str, Changing); 10] = [
        ("another image", |placed| {
            placed.image = "example.invalid/another".to_owned();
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
        ("a mount", |placed| {
            placed.fields.mount = vec![mounting("data", "/var/lib/postgresql/data")];
        }),
        ("a scratch path", |placed| {
            placed.fields.tmpfs = vec!["/var/lib/postgresql/data".to_owned()];
        }),
        ("its environment", |placed| {
            placed.fields.env = setting("PGDATA", "/elsewhere");
        }),
        ("its arguments", |placed| {
            placed.fields.args = vec!["-D".to_owned(), "/elsewhere".to_owned()];
        }),
        ("who it runs as", |placed| {
            placed.fields.user_mode = Some(UserMode::Uid);
        }),
    ];

    for sibling in [DATABASE, CACHE, TRACKER, QUEUE] {
        for (what, changing) in changes {
            assert!(
                !unchanged(&was, &with(sibling, changing), PART),
                "{sibling}: {what}"
            );
        }
        let mut gone = claimed_by("adapter");
        gone.services.retain(|placed| placed.service != sibling);
        assert!(!unchanged(&was, &gone, PART), "{sibling} gone");
    }
    let rebound = with(PART, |placed| placed.fields.joins = vec![LOOSE.to_owned()]);
    assert!(!unchanged(&was, &rebound, PART), "another sibling");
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
        said: Vec::new(),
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

#[test]
fn a_part_bound_in_a_cycle_reaches_each_sibling_once_and_none_it_is_not_bound_to() {
    let installed = claimed_by("adapter");

    let Some(kept) = super::kept(&installed, PART) else {
        unreachable!("the plugin brings the part and every sibling it is bound to")
    };
    let reached: Vec<&str> = kept.bound.iter().map(|(name, _)| *name).collect();

    assert_eq!(reached, [CACHE, DATABASE, QUEUE, TRACKER]);
    assert!(unchanged(&installed, &claimed_by("adapter"), PART));
}

#[test]
fn a_mount_moved_on_the_part_a_bound_sibling_or_the_adapter_is_changed() {
    let mounted = |at: &'static str| {
        move |placed: &mut Placed| {
            placed.fields.mount = vec![mounting("cache", at)];
        }
    };

    for service in [PART, DATABASE, QUEUE, "adapter"] {
        let was = with(service, mounted("/cache"));
        let moved = with(service, mounted("/elsewhere"));
        assert!(
            unchanged(&was, &with(service, mounted("/cache")), PART),
            "{service}"
        );
        assert!(!unchanged(&was, &moved, PART), "{service}");
    }
}
