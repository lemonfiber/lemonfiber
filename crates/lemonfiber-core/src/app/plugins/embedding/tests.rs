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
