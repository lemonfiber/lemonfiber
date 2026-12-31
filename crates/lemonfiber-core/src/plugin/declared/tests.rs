use lemonfiber_plugin::Manifest;

use super::{Declaration, Secret, Stopped, Stopping};

/// A manifest declaring one of everything this record keeps: a claim of a core
/// capability and one of its own, a recipe reaching its own service twice and a
/// name outside the stack once — by a call and again by a pair — a secret, and an
/// override.
const DECLARING: &str = r#"
schema_version = 1

[plugin]
id          = "komga"
name        = "Komga"
version     = "1.2.0"
description = "Reads your comics on any browser"
without_it  = "Files on disk, no way to read them"
upstream    = "https://github.com/gotson/komga"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "komga"
name        = "Komga"
image       = "docker.io/gotson/komga"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.11.0"
port        = 25600
bind        = "lan"
criticality = "important"

[[claim]]
capability = "media.serve"

[[claim]]
capability = "komga:kobo-sync"

[[recipe]]
id    = "adopt"
title = "t"
why   = "w"

[[recipe.step]]
id      = "in"
call    = { method = "POST", to = "komga", path = "/api/v1/login" }
capture = [{ name = "api-key", from = "key", origin = "stack-service" }]

[[recipe.step]]
id   = "tell"
call = { method = "POST", to = "metadata.example.org", path = "/v1/series" }

[[recipe.step]]
id   = "again"
call = { method = "GET", to = "komga", path = "/api/v1/libraries" }

[[recipe.pair]]
value = "token"
to    = "metadata.example.org"

[[reach]]
host  = "metadata.example.org"
stops = "New series arrive undescribed."

[[secret]]
id  = "api-key"
of  = "komga"
why = "Read the library counts"

[[override]]
id  = "homepage.services"
why = "Add its own entry"
"#;

/// Everything the record keeps is read off the manifest in the order it was
/// declared; a destination is recorded once however many ways it is reached; and
/// the plugin's own service is not somewhere it reaches.
#[test]
fn what_a_plugin_declared_is_kept_as_it_declared_it() {
    let declared = Manifest::from_toml(DECLARING)
        .ok()
        .map(|manifest| Declaration::of(&manifest));
    assert_eq!(
        declared,
        Some(Declaration {
            upstream: "https://github.com/gotson/komga".to_owned(),
            license: "MIT".to_owned(),
            reviewed: false,
            claims: vec!["media.serve".to_owned(), "komga:kobo-sync".to_owned()],
            overrides: vec![super::super::stating::Overriding {
                setting: "homepage.services".to_owned(),
                why: "Add its own entry".to_owned(),
            }],
            reaches: vec!["metadata.example.org".to_owned()],
            stops: vec![Stopping {
                host: "metadata.example.org".to_owned(),
                said: Some("New series arrive undescribed.".to_owned()),
                steps: vec![Stopped {
                    recipe: "adopt".to_owned(),
                    title: "t".to_owned(),
                    step: "tell".to_owned(),
                }],
            }],
            secrets: vec![Secret {
                serves: None,
                id: "api-key".to_owned(),
                of: "komga".to_owned(),
                why: "Read the library counts".to_owned(),
                minted: false,
                was: None,
                needs: lemonfiber_manifest::container::choices::Needs::new(),
                needed_to_start: false,
                lapses_s: None,
                captured: true,
                tried: None,
            }],
        })
    );
}

/// A value a recipe captures is awaited, as a code that lapses is: an `upstream.json`
/// leaves it out while nothing holds it.
#[test]
fn a_captured_secret_is_awaited() {
    let declared = Manifest::from_toml(DECLARING)
        .ok()
        .map(|manifest| Declaration::of(&manifest).awaited());
    assert_eq!(
        declared,
        Some(std::collections::BTreeSet::from(["api-key".to_owned()]))
    );
}

/// A value only the operator holds, which the service reading it needs to start, is
/// awaited beside a captured one: an `upstream.json` leaves it out until the operator
/// gives it.
#[test]
fn a_secret_only_the_operator_holds_is_awaited() {
    let declared = Manifest::from_toml(&DECLARING.replace(
        "[[override]]",
        "[[secret]]\nid            = \"operator-key\"\nof            = \"komga\"\n\
         recorded_with = \"0000\"\nwhy           = \"Copied from Komga's settings\"\n\n\
         [[override]]",
    ))
    .ok()
    .map(|manifest| Declaration::of(&manifest).awaited());
    assert_eq!(
        declared,
        Some(std::collections::BTreeSet::from([
            "api-key".to_owned(),
            "operator-key".to_owned()
        ]))
    );
}

/// A value only the operator holds, which nothing needs to start, is awaited too and is the
/// operator's to give or not; one lemonfiber mints is neither, so an adapter is never
/// written without it.
#[test]
fn a_secret_nothing_waits_for_is_awaited_and_optional_and_a_minted_one_is_neither() {
    let secret = |minted: bool| Secret {
        serves: None,
        id: "tracker-keys".to_owned(),
        of: "komga".to_owned(),
        why: "Announce to your trackers".to_owned(),
        minted,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        needed_to_start: false,
        lapses_s: None,
        captured: false,
        tried: None,
    };
    for minted in [false, true] {
        let declared = Declaration {
            secrets: vec![secret(minted)],
            ..Declaration::default()
        };
        assert_eq!(declared.awaited().contains("tracker-keys"), !minted);
        assert_eq!(secret(minted).optional(), !minted);
    }
    for (waited, awaited) in [
        (
            Secret {
                captured: true,
                ..secret(false)
            },
            true,
        ),
        (
            Secret {
                needed_to_start: true,
                ..secret(false)
            },
            true,
        ),
        (
            Secret {
                lapses_s: Some(240),
                ..secret(false)
            },
            true,
        ),
        (
            Secret {
                serves: Some("library.curate".to_owned()),
                ..secret(false)
            },
            false,
        ),
    ] {
        assert!(!waited.optional(), "{waited:?}");
        let declared = Declaration {
            secrets: vec![waited],
            ..Declaration::default()
        };
        assert_eq!(declared.awaited().contains("tracker-keys"), awaited);
    }
}

/// A record written before any of this was kept reads as a plugin that declared
/// nothing, rather than being refused.
#[test]
fn a_record_that_kept_none_of_this_reads_as_declaring_nothing() {
    let read: Result<Declaration, _> = serde_json::from_str("{}");
    assert_eq!(read.ok(), Some(Declaration::default()));
}

/// A secret is asked for by the request it declares, and one declared `with` another by that
/// one's; a secret declaring neither, one this plugin has not and one `with` another that has
/// no request are asked for by none.
#[test]
fn a_secret_is_tried_by_the_request_it_or_the_one_it_is_with_declares() {
    let text = format!(
        "{DECLARING}{}",
        r#"
[[secret]]
id    = "key"
of    = "komga"
why   = "w"
tried = { url = "https://api.example.org/login", json = { key = { secret = "key" }, pin = { secret = "pin" } }, taken = [200], refused = [401] }

[[secret]]
id    = "pin"
of    = "komga"
why   = "w"
tried = { with = "key" }

[[secret]]
id    = "lost"
of    = "komga"
why   = "w"
tried = { with = "pin" }

[[secret]]
id  = "untried"
of  = "komga"
why = "w"
"#
    );
    let declared = Manifest::from_toml(&text).map(|manifest| Declaration::of(&manifest));
    assert!(declared.is_ok(), "{declared:?}");
    let declared = declared.unwrap_or_default();
    let asked = |id: &str| declared.tried(id).map(|request| request.url.as_str());

    assert_eq!(asked("key"), Some("https://api.example.org/login"));
    assert_eq!(asked("pin"), asked("key"));
    for none in ["lost", "untried", "gone"] {
        assert_eq!(asked(none), None, "{none}");
    }
    let kept = serde_json::to_string(&declared).unwrap_or_default();
    assert_eq!(
        serde_json::from_str::<Declaration>(&kept).ok(),
        Some(declared)
    );
}
