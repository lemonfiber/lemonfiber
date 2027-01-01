use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_plugin::Manifest;

use super::{GENERIC, MOST_BYTES, OWN, Unfit, chosen, judged, own, shipped};
use crate::plugin::first_party::FirstParty;

/// A PNG's signature and header giving `wide` and `high`, padded to `weighs` bytes.
fn png(wide: u32, high: u32, weighs: usize) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(wide.to_be_bytes());
    bytes.extend(high.to_be_bytes());
    bytes.resize(weighs.max(bytes.len()), 0);
    bytes
}

#[test]
fn a_png_within_its_bounds_is_a_picture() {
    for (wide, high) in [(16, 16), (512, 512), (1024, 16), (16, 1024)] {
        assert_eq!(judged(&png(wide, high, 0)), Ok(()), "{wide}x{high}");
    }
    assert_eq!(judged(&png(512, 512, MOST_BYTES)), Ok(()));
}

#[test]
fn a_picture_past_a_bound_is_unfit_saying_which() {
    assert_eq!(judged(&png(512, 512, MOST_BYTES + 1)), Err(Unfit::Heavy));
    for (wide, high) in [
        (15, 512),
        (512, 15),
        (1025, 512),
        (512, 1025),
        (0, 0),
        (u32::MAX, 512),
    ] {
        assert_eq!(
            judged(&png(wide, high, 0)),
            Err(Unfit::Sized),
            "{wide}x{high}"
        );
    }
}

#[test]
fn bytes_that_do_not_open_as_a_png_are_no_picture_whatever_they_are_called() {
    let whole = png(512, 512, 0);
    let mut chunk = whole.clone();
    if let Some(letter) = chunk.get_mut(12) {
        *letter = b'X';
    }
    for bytes in [
        Vec::new(),
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
        b"\xFF\xD8\xFF\xE0".to_vec(),
        whole.get(..8).unwrap_or_default().to_vec(),
        whole.get(..whole.len() - 1).unwrap_or_default().to_vec(),
        chunk,
    ] {
        assert_eq!(judged(&bytes), Err(Unfit::NotPng), "{bytes:?}");
    }
}

#[test]
fn a_service_shows_its_plugins_own_picture_then_the_sets_then_the_generic_one() {
    let set = ["generic.png", "sonarr.png", "kiosk.png"];
    let holding = |more: &'static str| move |name: &str| set.contains(&name) || name == more;

    let without = holding("");
    assert_eq!(chosen("sonarr", None, &without), "sonarr.png");
    assert_eq!(chosen("reader", Some("kiosk.png"), &without), "kiosk.png");
    assert_eq!(chosen("reader", None, &without), GENERIC);
    assert_eq!(chosen("sonarr", Some("gone.png"), &without), GENERIC);
    for elsewhere in ["mdi-television", "sonarr.svg", "https://example.com/a.png"] {
        assert_eq!(chosen("sonarr", Some(elsewhere), &without), "sonarr.png");
        assert_eq!(chosen("reader", Some(elsewhere), &without), GENERIC);
    }

    let with = holding("reader.own.png");
    assert_eq!(chosen("reader", Some("kiosk.png"), &with), own("reader"));
}

#[test]
fn a_plugins_own_picture_is_shown_for_no_other_service() {
    let held = |name: &str| name == "reader.own.png";

    assert_eq!(chosen("reader-sidecar", None, &held), GENERIC);
    assert_eq!(chosen("other", Some("reader.png"), &held), GENERIC);
}

/// What a source of the plugin `quality`, whose one service is `qualitysync`, holding
/// `files` ships: each service with a picture, or each path refused with why.
fn shipping(
    source: &Scratch,
    files: &[(&str, Vec<u8>)],
    pinned: &[FirstParty],
) -> Result<Vec<String>, Vec<String>> {
    for (path, bytes) in files {
        let at = source.join(path);
        let _ = at.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(at, bytes);
    }
    let Ok(manifest) = Manifest::from_toml(crate::plugin::program::tests::RUNNING) else {
        return Err(vec!["the manifest does not read".to_owned()]);
    };
    shipped(&manifest, source, pinned, &lemonfiber_adapters::Disk)
        .map(|found| found.into_iter().map(|(service, _)| service).collect())
        .map_err(|refused| {
            refused
                .into_iter()
                .map(|one| format!("{}: {}", one.location, one.message))
                .collect()
        })
}

#[test]
fn a_plugin_may_ship_one_picture_for_each_service_it_declares() {
    let source = Scratch::new("picture-shipped");
    assert_eq!(shipping(&source, &[], &[]), Ok(Vec::new()));
    assert_eq!(
        shipping(
            &source,
            &[("pictures/qualitysync.png", png(64, 64, 0))],
            &[]
        ),
        Ok(vec!["qualitysync".to_owned()])
    );
}

#[test]
fn anything_else_among_a_plugins_pictures_is_refused_naming_its_path() {
    let source = Scratch::new("picture-strays");
    let refused = shipping(
        &source,
        &[
            ("pictures/other.png", png(64, 64, 0)),
            ("pictures/qualitysync.png", png(8, 64, 0)),
            ("pictures/deep/qualitysync.png", png(64, 64, 0)),
        ],
        &[],
    );
    let undeclared = "is not <service id>.png of a service the plugin declares";
    assert_eq!(
        refused,
        Err(vec![
            format!("pictures/deep: {undeclared}"),
            format!("pictures/other.png: {undeclared}"),
            "pictures/qualitysync.png: is not from 16 to 1024 pixels wide and high".to_owned(),
        ])
    );
}

#[test]
fn a_picture_too_heavy_to_be_read_is_refused_for_its_weight() {
    let source = Scratch::new("picture-heavy");
    assert_eq!(
        shipping(
            &source,
            &[("pictures/qualitysync.png", png(64, 64, 2 * 1024 * 1024))],
            &[]
        ),
        Err(vec![
            "pictures/qualitysync.png: is larger than 128 KiB".to_owned()
        ])
    );
}

#[test]
fn a_plugin_the_bundle_pins_ships_no_picture_of_its_own() {
    let source = Scratch::new("picture-pinned");
    let pinned = [FirstParty {
        plugin: "quality",
        manifest: "",
        tree: "",
    }];
    let refused = shipping(
        &source,
        &[("pictures/qualitysync.png", png(64, 64, 0))],
        &pinned,
    );
    assert!(
        matches!(&refused, Err(why) if why.iter().any(|one| one.contains("the bundle pins"))),
        "{refused:?}"
    );
}

#[test]
fn pictures_that_are_no_directory_are_refused() {
    let source = Scratch::new("picture-file");
    let refused = shipping(&source, &[("pictures", b"a file".to_vec())], &[]);
    assert!(
        matches!(&refused, Err(why) if why.iter().any(|one| one.contains("no directory"))),
        "{refused:?}"
    );
}

#[cfg(unix)]
#[test]
fn no_picture_is_read_through_a_link() {
    let outside = Scratch::new("picture-outside");
    let _ = std::fs::write(outside.join("qualitysync.png"), png(64, 64, 0));

    let whole = Scratch::new("picture-linked");
    assert!(std::os::unix::fs::symlink(outside.path(), whole.join("pictures")).is_ok());
    assert_eq!(
        shipping(&whole, &[], &[]),
        Err(vec!["pictures: is reached through a link".to_owned()])
    );

    let one = Scratch::new("picture-one-linked");
    let _ = std::fs::create_dir_all(one.join("pictures"));
    assert!(
        std::os::unix::fs::symlink(
            outside.join("qualitysync.png"),
            one.join("pictures/qualitysync.png")
        )
        .is_ok()
    );
    let refused = shipping(&one, &[], &[]);
    assert!(
        matches!(&refused, Err(why) if why.iter().any(|one| one.contains("through no link"))),
        "{refused:?}"
    );
}

#[test]
fn no_wiring_shows_the_picture_another_plugin_ships_for_its_own_service() {
    let held = |name: &str| name == own("shower") || name == GENERIC;
    assert_eq!(chosen("shower", None, &held), own("shower"));
    assert_eq!(chosen("other", Some(&own("shower")), &held), GENERIC);
    assert!(
        lemonfiber_bundled::PICTURES
            .iter()
            .all(|(name, _)| !name.ends_with(OWN))
    );
}
