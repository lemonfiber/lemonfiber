use lemonfiber_fixtures::scratch::Scratch;

use super::{forgotten, kept, manifest, root};
use crate::config::Settings;
use crate::plugin::Installed;
use crate::test_support::a_context;

fn installed() -> Option<Installed> {
    lemonfiber_plugin::Manifest::from_toml(crate::plugin::program::tests::RUNNING)
        .ok()
        .map(|manifest| Installed::of(&manifest))
}

#[test]
fn the_starting_files_of_a_run_proved_service_are_kept_beside_the_record_and_go_with_it() {
    let home = Scratch::new("kept-starting");
    let source = Scratch::new("kept-source");
    let _ = std::fs::create_dir_all(source.join("config/qualitysync/includes"));
    let _ = std::fs::write(source.join("config/qualitysync/includes/a.yml"), "a");
    let _ = std::fs::create_dir_all(source.join("config/other"));
    let _ = std::fs::write(source.join("config/other/b.yml"), "b");
    let ctx = a_context()
        .settings(Settings {
            env_file: Some(home.join(".env")),
            ..Settings::default()
        })
        .build();
    let Some(installed) = installed() else {
        return;
    };
    kept(&ctx, &installed, &source);
    let at = root(&ctx, "quality");
    assert_eq!(at, Some(home.join("plugin-starting/quality")));
    let held = |path: &str| at.as_ref().map(|at| at.join(path).exists());
    assert_eq!(held("config/qualitysync/includes/a.yml"), Some(true));
    assert_eq!(held("config/other/b.yml"), Some(false));
    forgotten(&ctx, "quality");
    assert_eq!(at.map(|at| at.exists()), Some(false));
}

#[test]
fn with_nowhere_to_keep_them_nothing_is_kept() {
    let ctx = a_context().build();
    assert_eq!(root(&ctx, "quality"), None);
    if let Some(installed) = installed() {
        kept(
            &ctx,
            &installed,
            std::path::Path::new("/lemonfiber/no/such/source"),
        );
        assert_eq!(
            manifest(&ctx, &installed).err().as_deref(),
            Some("there is nowhere configured that its manifest is kept")
        );
    }
    forgotten(&ctx, "quality");
}

#[test]
fn where_the_place_to_keep_them_cannot_be_made_nothing_is_kept() {
    let home = Scratch::new("kept-blocked");
    let source = Scratch::new("kept-blocked-source");
    let _ = std::fs::write(source.join(lemonfiber_bundle::MANIFEST), "a");
    let _ = std::fs::write(home.join("plugin-starting"), "not a directory");
    let ctx = a_context()
        .settings(Settings {
            env_file: Some(home.join(".env")),
            ..Settings::default()
        })
        .build();
    let Some(installed) = installed() else {
        return;
    };
    kept(&ctx, &installed, &source);
    assert_eq!(
        root(&ctx, "quality").map(|at| at.join(lemonfiber_bundle::MANIFEST).exists()),
        Some(false)
    );
    assert!(manifest(&ctx, &installed).is_err());
}

#[test]
fn a_picture_the_plugin_ships_is_kept_under_a_name_of_its_own_and_goes_with_it() {
    let home = Scratch::new("kept-pictures");
    let source = Scratch::new("kept-pictures-source");
    let ctx = a_context()
        .settings(Settings {
            env_file: Some(home.join(".env")),
            ..Settings::default()
        })
        .build();
    let Some(installed) = installed() else {
        return;
    };
    let named = |ctx: &crate::app::Ctx| -> Vec<String> {
        super::pictures(ctx, &installed)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    let _ = std::fs::write(
        source.join(lemonfiber_bundle::MANIFEST),
        crate::plugin::program::tests::RUNNING,
    );
    kept(&ctx, &installed, &source);
    assert!(named(&ctx).is_empty());

    let picture = lemonfiber_bundled::PICTURES
        .first()
        .map(|(_, bytes)| *bytes)
        .unwrap_or_default();
    let _ = std::fs::create_dir_all(source.join("pictures"));
    let _ = std::fs::write(source.join("pictures/qualitysync.png"), picture);
    kept(&ctx, &installed, &source);
    assert_eq!(named(&ctx), ["qualitysync.own.png"]);

    forgotten(&ctx, "quality");
    assert!(named(&ctx).is_empty());
    assert!(super::pictures(&a_context().build(), &installed).is_empty());
}

/// The place to keep them is lemonfiber's own directory, and a link in it leads nowhere: nothing
/// is taken away or written where one leads, whoever installs.
#[cfg(unix)]
#[test]
fn a_link_where_they_are_kept_takes_nothing_away_where_it_leads() {
    use std::os::unix::fs::{chown, lchown, symlink, MetadataExt as _};
    let dir = Scratch::unmade("kept-led");
    let at = |name: &str| dir.join(name);
    for made in [
        "home",
        "source/config/qualitysync",
        "lib/qualitysync",
        "theirs/quality",
    ] {
        assert!(std::fs::create_dir_all(at(made)).is_ok());
    }
    assert!(std::fs::write(at("source/config/qualitysync/a.yml"), "a").is_ok());
    assert!(std::fs::write(at("lib/qualitysync/state"), "the system's").is_ok());
    assert!(symlink(at("lib"), at("theirs/quality/config")).is_ok());
    assert!(symlink(at("theirs"), at("home/plugin-starting")).is_ok());
    if std::fs::metadata(at("home")).is_ok_and(|found| found.uid() == 0) {
        for theirs in ["home", "theirs", "theirs/quality"] {
            assert!(chown(at(theirs), Some(1000), Some(1001)).is_ok());
        }
        for link in ["home/plugin-starting", "theirs/quality/config"] {
            assert!(lchown(at(link), Some(1000), Some(1001)).is_ok());
        }
    }
    lemonfiber_platform::fs::settle_root(&at("home"));
    let ctx = a_context()
        .settings(Settings {
            env_file: Some(at("home/.env")),
            ..Settings::default()
        })
        .build();
    let Some(installed) = installed() else {
        unreachable!("the manifest of these tests reads");
    };

    kept(&ctx, &installed, &at("source"));

    assert_eq!(
        std::fs::read_to_string(at("lib/qualitysync/state"))
            .ok()
            .as_deref(),
        Some("the system's")
    );
    assert!(!at("lib/qualitysync/a.yml").exists());
}
