use super::{bytes, listing, reading, text};
use crate::scratch::Scratch;

/// A file reads as it is, a directory lists each entry with what it is, and what is not there is
/// said not to be.
#[test]
fn a_file_is_read_and_a_directory_listed_as_they_are() {
    let dir = Scratch::new("reading");
    let at = |name: &str| dir.path().join(name);
    assert!(std::fs::create_dir(at("one")).is_ok());
    assert!(std::fs::write(at("two"), "held").is_ok());
    assert!(std::fs::write(at("three"), [0xff, 0xfe]).is_ok());

    assert_eq!(text(at("two")).ok().as_deref(), Some("held"));
    assert_eq!(bytes(at("three")).ok(), Some(vec![0xff, 0xfe]));
    assert!(text(at("three")).is_err());
    assert!(reading(at("one")).is_err());
    let gone = [
        text(at("absent")).map(drop),
        bytes(at("absent/deeper")).map(drop),
        listing(at("absent")).map(drop),
    ];
    for said in gone {
        assert_eq!(
            said.map_err(|why| why.kind()),
            Err(std::io::ErrorKind::NotFound)
        );
    }

    let mut listed = listing(dir.path()).unwrap_or_default();
    listed.sort_by_key(super::Entry::file_name);
    let found: Vec<_> = listed
        .iter()
        .map(|entry| {
            let directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
            let long = entry.metadata().map_or(0, |found| found.len());
            (entry.path(), directory, if directory { 0 } else { long })
        })
        .collect();
    assert_eq!(
        found,
        [
            (at("one"), true, 0),
            (at("three"), false, 2),
            (at("two"), false, 4)
        ]
    );
}

/// Beneath a directory of lemonfiber's nobody reads through a link, on the way or at the name,
/// and what is said names the link; anywhere else whoever is not root is led as far as the
/// platform leads them.
#[cfg(unix)]
#[test]
fn nothing_of_lemonfibers_is_read_through_a_link_and_the_link_is_named() {
    use std::os::unix::fs::symlink;
    let dir = Scratch::new("reading-led");
    let real = std::fs::canonicalize(dir.path()).unwrap_or_default();
    let at = |name: &str| real.join(name);
    for name in ["settled", "beside", "outside"] {
        assert!(std::fs::create_dir(at(name)).is_ok());
    }
    assert!(std::fs::write(at("outside/file"), "theirs").is_ok());
    for name in ["settled", "beside"] {
        assert!(symlink(at("outside"), at(name).join("way")).is_ok());
        assert!(symlink(at("outside/file"), at(name).join("last")).is_ok());
    }
    crate::fs::settle_root(&at("settled"));

    for (path, link) in [
        ("settled/way/file", "settled/way"),
        ("settled/last", "settled/last"),
    ] {
        let said = text(at(path)).map_err(|why| why.to_string());
        assert_eq!(said, Err(super::super::settled::unfollowed(&at(link))));
    }
    let listed = listing(at("settled/way")).map_err(|why| why.to_string());
    assert_eq!(
        listed,
        Err(super::super::settled::unfollowed(&at("settled/way")))
    );
    let written = crate::fs::write_owner_only(&at("settled/way/new"), b"ours");
    let written = written.map_err(|why| why.to_string());
    assert_eq!(
        written,
        Err(super::super::settled::unfollowed(&at("settled/way")))
    );
    assert_eq!(text(at("beside/way/file")).ok().as_deref(), Some("theirs"));
}
