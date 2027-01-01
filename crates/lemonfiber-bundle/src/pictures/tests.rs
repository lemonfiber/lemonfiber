use std::fmt::Write as _;
use std::path::PathBuf;

use super::{GENERIC, PICTURES, pictures};
use crate::{Refused, hex};

const LICENCE: &str = "licences/set.txt";

/// An index naming `files` beside the drawn one, each by the digest of its bytes.
fn index(schema: u32, files: &[(&str, &str)]) -> String {
    let mut text = format!(
        "schema = {schema}\n[drawn]\nfile = \"{GENERIC}\"\nfrom = \"generic.svg\"\n\
         sha256 = \"{}\"\n[[source]]\nid = \"set\"\ntext = \"{LICENCE}\"\n",
        hex(b"generic")
    );
    for (file, bytes) in files {
        let _ = writeln!(
            text,
            "[[picture]]\nfile = \"{file}\"\nsource = \"set\"\nsha256 = \"{}\"",
            hex(bytes.as_bytes())
        );
    }
    text
}

/// A catalogue holding `index`, the drawn picture, a licence and `files`.
fn catalogue(name: &str, index: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "lemonfiber-bundle-pictures-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    let directory = root.join(PICTURES);
    let written = std::fs::create_dir_all(directory.join("licences")).and_then(|()| {
        [
            ("icons.toml", index),
            (GENERIC, "generic"),
            ("generic.svg", "<svg/>"),
            (LICENCE, "the terms"),
        ]
        .iter()
        .chain(files)
        .try_for_each(|(file, text)| std::fs::write(directory.join(file), text))
    });
    assert!(written.is_ok(), "{written:?}");
    root
}

/// Every reason the catalogue at `root` is refused for.
fn refused(root: &std::path::Path) -> String {
    match pictures(root) {
        Err(Refused::Pictures(said)) => said.join("\n"),
        other => format!("not refused for its pictures: {other:?}"),
    }
}

#[test]
fn every_picture_the_index_names_is_carried_with_its_licence() {
    let files = [("sonarr.png", "sonarr")];
    let read = pictures(&catalogue("whole", &index(1, &files), &files)).ok();

    assert_eq!(
        read.as_ref()
            .map(|read| read.files.keys().map(String::as_str).collect()),
        Some(vec![GENERIC, "sonarr.png"])
    );
    assert_eq!(
        read.as_ref()
            .and_then(|read| read.files.get("sonarr.png"))
            .map(Vec::as_slice),
        Some(b"sonarr".as_slice())
    );
    assert_eq!(
        read.as_ref()
            .map(|read| read.notices.keys().map(String::as_str).collect()),
        Some(vec!["icons.toml", LICENCE])
    );
}

#[test]
fn a_picture_that_is_not_its_digests_or_not_named_is_refused() {
    let named = index(1, &[("sonarr.png", "sonarr")]);

    assert!(
        refused(&catalogue("changed", &named, &[("sonarr.png", "other")]))
            .contains("sonarr.png is not the picture its digest")
    );
    assert!(
        refused(&catalogue(
            "unnamed",
            &named,
            &[("sonarr.png", "sonarr"), ("radarr.png", "radarr")]
        ))
        .contains("radarr.png is held and icons.toml does not name it")
    );
}

#[test]
fn an_index_this_build_does_not_read_is_refused_saying_why() {
    let twice = [("sonarr.png", "sonarr"), ("sonarr.png", "sonarr")];
    let drawn = index(1, &[]).replacen(GENERIC, "sonarr.png", 1);
    for (name, index, why) in [
        ("schema", index(2, &[]), "written in schema 2"),
        ("twice", index(1, &twice), "sonarr.png is named twice"),
        (
            "drawn-named",
            index(1, &[(GENERIC, "generic")]),
            "generic.png is named twice",
        ),
        ("drawn", drawn, "is named as the one drawn"),
        (
            "escaping",
            index(1, &[("../sonarr.png", "sonarr")]),
            "is not a picture's name",
        ),
        (
            "licence",
            index(1, &[]).replacen(LICENCE, "../LICENSE", 1),
            "is named as a licence and not held",
        ),
        ("shape", "schema = 1\n".to_owned(), "icons.toml"),
    ] {
        let said = refused(&catalogue(name, &index, &[("sonarr.png", "sonarr")]));
        assert!(said.contains(why), "{name}: {said}");
    }
}

#[test]
fn a_catalogue_with_no_pictures_is_refused_unread() {
    let root = catalogue("absent", &index(1, &[]), &[]);
    let _ = std::fs::remove_dir_all(root.join(PICTURES));

    assert!(matches!(pictures(&root), Err(Refused::Unread { .. })));
}

#[cfg(unix)]
#[test]
fn a_picture_reached_through_a_link_is_refused() {
    let root = catalogue("linked", &index(1, &[]), &[]);
    let at = root.join(PICTURES).join("sonarr.png");
    assert!(std::os::unix::fs::symlink("/etc/hosts", at).is_ok());

    assert!(refused(&root).contains("sonarr.png is a symbolic link"));
}

#[cfg(unix)]
#[test]
fn a_directory_of_pictures_reached_through_a_link_is_refused() {
    let elsewhere = catalogue("linked-to", &index(1, &[]), &[]);
    let root = catalogue("linked-from", &index(1, &[]), &[]);
    let at = root.join(PICTURES);
    assert!(std::fs::remove_dir_all(&at).is_ok());
    assert!(std::os::unix::fs::symlink(elsewhere.join(PICTURES), &at).is_ok());

    assert!(refused(&root).contains("is a symbolic link"));
}
