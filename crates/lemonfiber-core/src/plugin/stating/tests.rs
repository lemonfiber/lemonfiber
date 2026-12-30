use std::path::Path;

use lemonfiber_plugin::{Manifest, Shape};

use lemonfiber_plugin::seeding::Form;

use super::{
    changes, overrides, placeholding, proofs, reshipped, taking, Changing, Overriding,
    Placeholding, Proving, Puts, Taking,
};
use crate::plugin::installed::Installed;
use crate::plugin::placing::{Lands, Write};
use crate::plugin::seeding::Shipped;

/// A manifest declaring one service, one proof and one override.
const MANIFEST: &str = r#"
schema_version = 1

[plugin]
id          = "komga"
name        = "Komga"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "komga"
name        = "Komga"
image       = "example.invalid/komga"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
port        = 25600
bind        = "lan"
criticality = "important"
takes_data  = true
config_path = "/app/data"

[[proof]]
id      = "answers"
title   = "the library API answers"
why     = "a plugin whose service does not answer is not installed"
fixture = "fixtures/libraries.json"
request = { method = "GET", path = "/api/v1/libraries" }
expect  = { status = 200 }

[[override]]
id  = "seerr.settings"
why = "a request for a comic has to reach the library that holds comics"
"#;

/// The stack these are written beneath.
fn stack() -> &'static Path {
    Path::new("/opt/lemonfiber/stack")
}

/// The fixture, with whatever departure the case under test needs made to it
/// first.
///
/// Nothing where the fixture stopped being a manifest, so a fixture that broke
/// fails the assertion it was written for rather than somewhere further down.
fn manifest(change: impl FnOnce(&mut Manifest)) -> Option<Manifest> {
    let mut read = Manifest::from_toml(MANIFEST).ok()?;
    change(&mut read);
    Some(read)
}

/// The fixture as its author wrote it.
fn whole() -> Option<Manifest> {
    manifest(|_| ())
}

/// What installing the fixture writes, beneath the stack above.
fn planned() -> Vec<crate::plugin::Write> {
    whole()
        .map(|read| {
            crate::plugin::writes(
                &Installed::of(&read),
                stack(),
                &crate::plugin::Reading::bare(),
                Vec::new(),
                Some(crate::plugin::Write::project(
                    stack().join(crate::project::FILE),
                    None,
                    String::new(),
                )),
            )
        })
        .unwrap_or_default()
}

/// What a manifest states it would change.
fn stated(read: Option<&Manifest>) -> Vec<Proving> {
    read.map(proofs).unwrap_or_default()
}

#[test]
fn every_write_is_stated_as_a_path_and_what_goes_at_it() {
    assert_eq!(
        changes(&planned()),
        vec![
            Changing {
                path: "/opt/lemonfiber/stack/config/komga".to_owned(),
                puts: Puts::Directory,
                placeholders: Vec::new(),
            },
            Changing {
                path: "/opt/lemonfiber/stack/compose.generated.yml".to_owned(),
                puts: Puts::Document,
                placeholders: Vec::new(),
            },
        ]
    );
}

/// The key an adapter service is asked under is stated by where it lands and that it
/// is a key, so a rehearsal names the file without there being a value to show.
#[test]
fn an_adapter_service_states_its_key_by_path() {
    let speaking = manifest(|read| {
        for service in &mut read.services {
            service.speaks = vec!["library.curate@1".to_owned()];
            service.listens = Some(25600);
        }
    });
    let planned = speaking
        .map(|read| {
            crate::plugin::writes(
                &Installed::of(&read),
                stack(),
                &crate::plugin::Reading::bare(),
                Vec::new(),
                Some(crate::plugin::Write::project(
                    stack().join(crate::project::FILE),
                    None,
                    String::new(),
                )),
            )
        })
        .unwrap_or_default();
    assert_eq!(
        changes(&planned)
            .into_iter()
            .filter(|one| one.puts == Puts::Key)
            .collect::<Vec<Changing>>(),
        vec![Changing {
            path: "/opt/lemonfiber/stack/config/komga/lemonfiber.key".to_owned(),
            puts: Puts::Key,
            placeholders: Vec::new(),
        }]
    );
}

/// Stated in the order the install makes them, which is the order a reversal
/// walks backwards — so what an operator reads and what a reversal would do are
/// one list read in opposite directions.
#[test]
fn the_changes_are_stated_in_the_order_the_install_makes_them() {
    let planned = planned();
    assert_eq!(
        changes(&planned)
            .iter()
            .map(|one| one.path.clone())
            .collect::<Vec<String>>(),
        planned
            .iter()
            .map(|write| write.path.display().to_string())
            .collect::<Vec<String>>()
    );
}

#[test]
fn a_proof_is_stated_with_what_it_asks_of_which_service_and_why() {
    assert_eq!(
        stated(whole().as_ref()),
        vec![Proving {
            proof: "answers".to_owned(),
            establishes: "the library API answers".to_owned(),
            of: Some("komga".to_owned()),
            asks: "GET /api/v1/libraries".to_owned(),
            why: "a plugin whose service does not answer is not installed".to_owned(),
            came_to: None,
        }]
    );
}

/// A plugin that proves nothing and changes nothing of the stack's states
/// neither, which is what lets a surface say so rather than print an empty
/// heading.
#[test]
fn a_plugin_that_proves_nothing_and_overrides_nothing_states_neither() {
    let bare = manifest(|read| {
        read.proofs.clear();
        read.overrides.clear();
    });
    assert!(stated(bare.as_ref()).is_empty());
    assert!(bare.as_ref().map(overrides).unwrap_or_default().is_empty());
}

#[test]
fn a_declared_override_is_stated_with_what_changing_it_is_for() {
    assert_eq!(
        whole().as_ref().map(overrides).unwrap_or_default(),
        vec![Overriding {
            setting: "seerr.settings".to_owned(),
            why: "a request for a comic has to reach the library that holds comics".to_owned(),
        }]
    );
}

/// A proof naming a service the manifest does not declare settles nothing, and
/// says so rather than naming whichever service came first. The reader refuses
/// such a manifest, so this is what a report built from one nobody held to it
/// says.
#[test]
fn a_proof_that_does_not_settle_which_service_it_asks_names_none() {
    let elsewhere = manifest(|read| {
        for proof in &mut read.proofs {
            proof.service = Some("nowhere".to_owned());
        }
    });
    assert_eq!(
        stated(elsewhere.as_ref())
            .into_iter()
            .next()
            .and_then(|one| one.of),
        None
    );
}

#[test]
fn a_service_taking_the_egress_guard_shape_is_stated_with_what_it_is_given() {
    let shaped = manifest(|read| {
        for service in &mut read.services {
            service.shape = Some(Shape::EgressGuard);
        }
    })
    .map(|read| Installed::of(&read));
    assert_eq!(
        shaped.as_ref().map(taking),
        Some(vec![Taking {
            service: "komga".to_owned(),
            shape: Shape::EgressGuard,
            grants: vec!["NET_ADMIN".to_owned()],
            devices: vec!["/dev/net/tun".to_owned()],
            grouped: false,
            approval: "egress-guard@komga".to_owned(),
            unclosed: Some(crate::project::unruled("komga")),
        }])
    );
    let closed = shaped.map(|mut installed| {
        for placed in &mut installed.services {
            placed.fields.last_rules = Some("/etc/last-rules".to_owned());
        }
        taking(&installed)
    });
    assert!(closed.is_some_and(|taken| taken.iter().all(|one| one.unclosed.is_none())));
    assert_eq!(
        whole().map(|read| taking(&Installed::of(&read))),
        Some(Vec::new())
    );
}

#[test]
fn a_shape_is_asked_to_be_approved_after_every_value_the_recipes_send_elsewhere() {
    let mut shaped = crate::test_support::an_installed(
        "gluetun",
        vec![crate::plugin::Placed {
            shape: Some(Shape::EgressGuard),
            asks: Vec::new(),
            ..crate::test_support::a_placed("gluetun", &[], None)
        }],
    );
    shaped.recipes = vec![crate::plugin::Recipe {
        id: "adopt".to_owned(),
        title: "Adopt".to_owned(),
        why: "Held".to_owned(),
        on: lemonfiber_plugin::On::Install,
        inputs: Vec::new(),
        steps: Vec::new(),
        pairs: vec![crate::plugin::Pair {
            value: "token".to_owned(),
            origin: "operator".to_owned(),
            to: "meta.example.org".to_owned(),
            approval: Some(crate::plugin::approval("token", "meta.example.org")),
            release: None,
            from: None,
        }],
    }];
    let taken = taking(&shaped);
    assert_eq!(
        shaped.asked(&taken),
        ["token@meta.example.org", "egress-guard@gluetun"]
    );
}

#[test]
fn an_adapter_sharing_its_upstreams_configuration_is_stated_with_where() {
    let mut adapter = crate::test_support::a_placed("series", &["library.curate"], None);
    adapter.fronts = Some("series-upstream".to_owned());
    adapter.fields.shares_config = Some("/upstream".to_owned());
    let mut unfronting = crate::test_support::a_placed("lone", &[], None);
    unfronting.fields.shares_config = Some("/elsewhere".to_owned());
    let upstream = crate::test_support::a_placed("series-upstream", &[], Some(8989));
    let installed =
        crate::test_support::an_installed("series", vec![adapter, unfronting, upstream]);
    assert_eq!(
        super::sharing(&installed),
        vec![super::Sharing {
            adapter: "series".to_owned(),
            upstream: "series-upstream".to_owned(),
            at: "/upstream".to_owned(),
        }]
    );
}

#[test]
fn an_adapter_configuring_a_rehearsal_is_stated_with_where_it_writes_both() {
    let mut adapter = crate::test_support::a_placed("seeding", &["torrent.crossseed"], None);
    adapter.fronts = Some("seeding-upstream".to_owned());
    adapter.fields.shares_config = Some("/upstream".to_owned());
    adapter.fields.rehearsal = Some(lemonfiber_manifest::container::Rehearsal {
        service: "seeding-rehearsal".to_owned(),
        at: "/rehearsal".to_owned(),
    });
    let installed = crate::test_support::an_installed("seeding", vec![adapter]);
    let stated = |upstream: &str, at: &str| super::Sharing {
        adapter: "seeding".to_owned(),
        upstream: upstream.to_owned(),
        at: at.to_owned(),
    };
    assert_eq!(
        super::sharing(&installed),
        vec![
            stated("seeding-upstream", "/upstream"),
            stated("seeding-rehearsal", "/rehearsal"),
        ]
    );
}

/// One placeholder naming `secret` in `form`.
fn placeholder(secret: &str, form: Form) -> Placeholding {
    Placeholding {
        secret: secret.to_owned(),
        form,
    }
}

/// A starting file is stated with each placeholder the file as shipped names, by its
/// secret and its form, and a file that is not text with none.
#[test]
fn a_starting_file_is_stated_with_its_placeholders() {
    let starting = |bytes: &[u8]| Write {
        path: stack().join("config/komga/application.yml"),
        lands: Lands::Starting {
            bytes: bytes.to_vec(),
            seeded: true,
        },
    };
    let stated = changes(&[
        starting(b"key: {{secret:api-key}}\nhash: {{secret:password|pbkdf2}}\n"),
        starting(b"\xff{{secret:api-key}}"),
    ]);
    assert_eq!(
        stated.first().map(|one| one.placeholders.clone()),
        Some(vec![
            placeholder("api-key", Form::Plain),
            placeholder("password", Form::Pbkdf2),
        ])
    );
    assert_eq!(stated.get(1).map(|one| one.placeholders.len()), Some(0));
    assert_eq!(
        placeholder("password", Form::Pbkdf2).named(),
        "the placeholder for secret password in the pbkdf2 form"
    );
}

/// An update states each starting file whose placeholders it changes, as each version
/// ships it, and nothing of a file whose placeholders it leaves as they were.
#[test]
fn an_update_states_the_starting_files_whose_placeholders_it_changes() {
    let file = |path: &str, bytes: &str| Shipped {
        service: "komga".to_owned(),
        path: path.to_owned(),
        bytes: bytes.as_bytes().to_vec(),
    };
    let was = [
        file("application.yml", "key: {{secret:api-key}}\n"),
        file("kept.yml", "key: {{secret:api-key}}\n"),
        file("gone.yml", "key: {{secret:api-key}}\n"),
    ];
    let becomes = [
        file("application.yml", "key: {{secret:api-key|pbkdf2}}\n"),
        file("kept.yml", "port: 1\nkey: {{secret:api-key}}\n"),
        file("new.yml", "theme: dark\n"),
        file("added.yml", "key: {{secret:api-key}}\n"),
    ];
    let stated = reshipped(stack(), &was, &becomes);
    let at = |name: &str| format!("/opt/lemonfiber/stack/config/komga/{name}");
    assert_eq!(
        stated
            .iter()
            .map(|one| (one.path.clone(), one.was.clone(), one.becomes.clone()))
            .collect::<Vec<_>>(),
        vec![
            (
                at("added.yml"),
                Vec::new(),
                vec![placeholder("api-key", Form::Plain)]
            ),
            (
                at("application.yml"),
                vec![placeholder("api-key", Form::Plain)],
                vec![placeholder("api-key", Form::Pbkdf2)],
            ),
            (
                at("gone.yml"),
                vec![placeholder("api-key", Form::Plain)],
                Vec::new()
            ),
        ]
    );
    assert_eq!(placeholding(b"theme: dark\n"), Vec::new());
}
