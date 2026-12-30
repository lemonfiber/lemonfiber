use super::{keyed, outermost_missing, pinned, taken_away, written};

#[test]
fn only_a_plugin_the_bundle_installs_or_offers_is_read_from_this_build() {
    let Some(jellyfin) = pinned("jellyfin") else {
        unreachable!("the bundle installs jellyfin");
    };
    let staged = |stage| lemonfiber_bundled::Pinned {
        stage: Some(stage),
        ..*jellyfin
    };
    let offered = staged(lemonfiber_bundled::Stage::Offered);

    assert!(pinned("no-such-plugin").is_none());
    assert!(
        super::installed_among(&[staged(lemonfiber_bundled::Stage::Assembled)], "jellyfin")
            .is_none()
    );
    assert_eq!(
        super::installed_among(&[*jellyfin], "jellyfin"),
        Some(jellyfin)
    );
    assert_eq!(
        super::installed_among(&[offered], "jellyfin"),
        Some(&offered)
    );
}

#[test]
fn the_tree_written_out_is_the_tree_the_pin_names() {
    let Some(jellyfin) = pinned("jellyfin") else {
        unreachable!("the bundle installs jellyfin");
    };
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("embedded-tree");
    let into = scratch.path().join("checkout");
    assert!(written(&into, jellyfin).is_ok());
    assert_eq!(
        lemonfiber_bundle::tree_of(&into, jellyfin.copy)
            .ok()
            .as_deref(),
        Some(jellyfin.first_party.tree)
    );
}

/// A checkout goes with every directory it made on the way to it, and leaves the ones
/// that were there before or that hold something written since.
#[test]
fn a_checkout_goes_with_the_directories_it_made_and_no_other() {
    let root = lemonfiber_fixtures::scratch::Scratch::new("embedding-taken-away");
    let into = root.join("data/checkouts/one");
    let outermost = outermost_missing(&into);
    let _ = std::fs::create_dir_all(into.join("tree"));
    taken_away(&into, &outermost);
    assert_eq!(outermost, root.join("data"));
    assert!(!root.join("data").exists());
    assert!(root.path().is_dir());

    let beside = root.join("data/checkouts/other");
    let outermost = outermost_missing(&into);
    let _ = std::fs::create_dir_all(&into);
    let _ = std::fs::create_dir_all(&beside);
    taken_away(&into, &outermost);
    assert!(!into.exists());
    assert!(beside.is_dir());
}

#[test]
fn each_key_a_pin_names_is_checked_as_the_key_or_identity_it_is_for_its_service() {
    let identity = lemonfiber_bundled::Key {
        service: "fence",
        signer: lemonfiber_bundled::Signer::Identity {
            issuer: "https://token.actions.githubusercontent.com",
            subject: "https://github.com/lemonfiber/spec/.github/workflows/rust-service-release.yml@f1e8607823e36a986e7f6eb2a9a1482d3016eed0",
            repository: "https://github.com/lemonfiber/lemonfiber-fence",
        },
    };
    let pem = lemonfiber_bundled::Key {
        service: "seerr",
        signer: lemonfiber_bundled::Signer::Pem("-----BEGIN PUBLIC KEY-----"),
    };

    assert_eq!(
        keyed(&identity),
        crate::plugin::Keyed {
            service: "fence".to_owned(),
            signer: crate::plugin::Signer::Identity {
                issuer: "https://token.actions.githubusercontent.com".to_owned(),
                subject: "https://github.com/lemonfiber/spec/.github/workflows/rust-service-release.yml@f1e8607823e36a986e7f6eb2a9a1482d3016eed0".to_owned(),
                repository: "https://github.com/lemonfiber/lemonfiber-fence".to_owned(),
            },
        }
    );
    assert_eq!(
        keyed(&pem),
        crate::plugin::Keyed {
            service: "seerr".to_owned(),
            signer: crate::plugin::Signer::Pem {
                pem: "-----BEGIN PUBLIC KEY-----".to_owned(),
            },
        }
    );
}

/// Every file a plugin this build carries ships for a service to first start with is kept
/// once its tree is gone, those of the request service among them.
#[test]
fn what_each_service_this_build_carries_first_starts_with_is_kept() {
    use crate::app::plugins::{kept, writing::first_files};

    let ctx = crate::app::fixtures::ctx_at("embedded-first-files");
    let mut starting = Vec::new();
    for one in lemonfiber_bundled::PINNED {
        let plugin = one.first_party.plugin;
        let Some(one) = pinned(plugin) else {
            continue;
        };
        let into = lemonfiber_fixtures::scratch::Scratch::named(&format!("first-{plugin}"));
        assert!(written(into.path(), one).is_ok(), "{plugin}");
        let Ok(manifest) = lemonfiber_plugin::Manifest::from_toml(one.copy) else {
            unreachable!("{plugin} is read");
        };
        let installed = crate::plugin::Installed::of(&manifest);
        let shipped = crate::plugin::seeding::shipped_by(&installed, into.path());
        kept::kept(&ctx, &installed, into.path());
        for file in shipped.unwrap_or_default() {
            let kept = first_files(&ctx, &installed, &file.service).unwrap_or_default();
            assert!(kept.contains(&file), "{plugin}: {}", file.path);
            starting.push(file.service);
        }
    }
    let requests = crate::test_support::requests::REQUESTS.plugin;
    assert!(starting.iter().any(|one| one == requests), "{starting:?}");
}

/// Every plugin this build installs or offers passes, from the tree it carries, the gate an
/// install of it is held to: that tree holds nothing only a recording reads.
#[tokio::test]
async fn every_plugin_this_build_carries_is_accepted_from_the_tree_it_carries() {
    let scratch = lemonfiber_fixtures::scratch::Scratch::named("embedded-accepted");
    let ctx = crate::test_support::a_context().build();
    let carried: Vec<&str> = lemonfiber_bundled::PINNED
        .iter()
        .map(|one| one.first_party.plugin)
        .filter(|plugin| pinned(plugin).is_some())
        .collect();
    assert!(!carried.is_empty());
    let mut refused = Vec::new();
    for plugin in carried {
        let into = scratch.path().join(plugin);
        let held = pinned(plugin).is_some_and(|one| written(&into, one).is_ok());
        assert!(held, "{plugin}");
        if let Err(why) = crate::app::plugins::installing::accepted(&ctx, &into, None, &[]).await {
            refused.push((plugin, format!("{why:?}")));
        }
    }
    assert!(refused.is_empty(), "{refused:?}");
}
