use std::path::{Path, PathBuf};

use include_dir::{include_dir, Dir};

use super::{within, Larger, Source, LARGEST_FLAG, LARGEST_MIB};

/// An app of three files, standing in for one a build would embed.
///
/// The real directory is a submodule that does not exist yet, so what is held
/// still here is the mechanism: a fixture reaches every branch the shipped
/// app would, and the day the submodule arrives nothing below this changes.
static EMBEDDED: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/tests/fixtures/frontend");

/// A directory that is certainly not an app.
static NOT_AN_APP: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/tests/fixtures/future-schema");

/// The same fixture, read from disk instead of from the binary.
fn on_disk() -> Source {
    Source::on_disk(
        PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/frontend"
        )),
        LARGEST_MIB,
    )
}

/// Both readings of the same app, so every rule is proven against each.
fn both() -> [Source; 2] {
    [Source::Embedded(&EMBEDDED), on_disk()]
}

/// What a path answers with, as text — empty where it answers with nothing.
fn read(source: Source, asked: &str) -> String {
    source
        .asset(asked)
        .ok()
        .flatten()
        .map_or_else(String::new, |asset| {
            String::from_utf8_lossy(&asset.bytes).into_owned()
        })
}

#[test]
fn a_named_file_is_the_file_that_was_named() {
    for source in both() {
        assert!(read(source, "/assets/app.js").contains("the app"));
        assert!(read(source, "/assets/app.css").contains("body"));
    }
}

#[test]
fn the_root_is_the_app() {
    for source in both() {
        assert!(read(source, "/").contains("<!doctype html>"));
        assert!(read(source, "").contains("<!doctype html>"));
    }
}

#[test]
fn a_route_the_app_reads_for_itself_is_the_app() {
    // The browser's own router reads this once the page is loaded, so the
    // page is what has to arrive for it to read anything at all.
    for source in both() {
        assert!(read(source, "/services/sonarr").contains("<!doctype html>"));
    }
}

#[test]
fn a_named_file_that_is_not_here_is_not_the_app_instead() {
    // A script asked for a stylesheet; handing it a document would be a
    // wrong answer where an absent one was owed.
    for source in both() {
        assert_eq!(source.asset("/assets/missing.css"), Ok(None));
    }
}

#[test]
fn a_file_of_the_trees_own_keeping_is_never_served() {
    assert!(EMBEDDED.get_file(".gitattributes").is_some());
    for source in both() {
        assert_eq!(source.asset("/.gitattributes"), Ok(None));
        assert_eq!(source.asset(".gitattributes"), Ok(None));
        assert_eq!(source.asset("/.git"), Ok(None));
        assert_eq!(source.asset("/assets/.gitattributes"), Ok(None));
        assert_eq!(source.asset("/.well-known/anything"), Ok(None));
    }
}

/// An app written into `dir`: a page, and a file its tree keeps for itself.
fn written(dir: &lemonfiber_fixtures::scratch::Scratch) -> PathBuf {
    let root = dir.path().to_path_buf();
    assert!(std::fs::write(root.join("index.html"), "the page").is_ok());
    assert!(std::fs::write(root.join(".env"), "kept").is_ok());
    root
}

#[test]
fn a_file_added_to_the_directory_after_it_was_walked_is_not_served() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("frontend-added");
    let app = Source::on_disk(written(&dir), LARGEST_MIB);
    assert!(std::fs::write(dir.path().join("late.js"), "late").is_ok());
    assert!(std::fs::write(dir.path().join("index.html"), "the page, again").is_ok());
    assert_eq!(app.asset("/late.js"), Ok(None));
    assert_eq!(app.asset("/INDEX.HTML"), Ok(None));
    assert_eq!(read(app, "/"), "the page, again");
}

#[cfg(unix)]
#[test]
fn a_link_in_the_directory_is_never_followed_to_what_it_names() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("frontend-linked");
    let root = written(&dir);
    assert!(std::os::unix::fs::symlink(root.join(".env"), root.join("env.txt")).is_ok());
    assert!(std::os::unix::fs::symlink(&root, root.join("assets")).is_ok());
    assert!(std::fs::write(root.join("swapped.js"), "the script").is_ok());
    let app = Source::on_disk(root.clone(), LARGEST_MIB);
    assert_eq!(read(app, "/swapped.js"), "the script");
    assert!(std::fs::remove_file(root.join("swapped.js")).is_ok());
    assert!(std::os::unix::fs::symlink(root.join(".env"), root.join("swapped.js")).is_ok());
    assert_eq!(app.asset("/swapped.js"), Ok(None));
    assert_eq!(app.asset("/env.txt"), Ok(None));
    assert_eq!(app.asset("/assets/index.html"), Ok(None));
    assert_eq!(read(app, "/"), "the page");
}

#[cfg(unix)]
#[test]
fn a_directory_on_the_way_swapped_for_a_link_after_the_walk_is_never_followed() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("frontend-swapped-directory");
    let root = written(&dir);
    let elsewhere = dir.path().join("elsewhere");
    assert!(std::fs::create_dir_all(root.join("assets")).is_ok());
    assert!(std::fs::create_dir_all(&elsewhere).is_ok());
    assert!(std::fs::write(root.join("assets").join("app.js"), "the app").is_ok());
    assert!(std::fs::write(elsewhere.join("app.js"), "somebody else's").is_ok());
    let app = Source::on_disk(root.clone(), LARGEST_MIB);
    assert_eq!(read(app, "/assets/app.js"), "the app");
    assert!(std::fs::remove_dir_all(root.join("assets")).is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, root.join("assets")).is_ok());
    assert_eq!(app.asset("/assets/app.js"), Ok(None));
}

#[test]
fn a_file_larger_than_the_operator_allows_is_refused_naming_the_setting() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("frontend-largest");
    let root = written(&dir);
    let mib = usize::try_from(super::MIB).unwrap_or(usize::MAX);
    assert!(std::fs::write(root.join("at.js"), vec![b'a'; mib]).is_ok());
    assert!(std::fs::write(root.join("past.js"), vec![b'a'; mib + 1]).is_ok());
    let app = Source::on_disk(root, 1);
    assert_eq!(read(app, "/at.js").len(), mib);
    let refused = app.asset("/past.js");
    assert_eq!(
        refused,
        Err(Larger {
            path: PathBuf::from("past.js"),
            mib: 1,
        })
    );
    assert_eq!(
        refused.err().map(|larger| larger.said()),
        Some(format!(
            "past.js is larger than the 1 MiB a file of this app may be. Start lemonfiber ui \
             with a larger --{LARGEST_FLAG} to serve it."
        ))
    );
    assert!(app.holds_an_app());
}

#[test]
fn an_index_larger_than_the_operator_allows_is_still_an_app_and_refused_by_name() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("frontend-largest-index");
    let root = written(&dir);
    let mib = usize::try_from(super::MIB).unwrap_or(usize::MAX);
    assert!(std::fs::write(root.join("index.html"), vec![b'a'; mib + 1]).is_ok());
    let app = Source::on_disk(root, 1);
    assert!(app.holds_an_app());
    assert!(app.asset("/services").is_err());
}

#[test]
fn a_path_climbing_out_of_the_app_is_refused() {
    for source in both() {
        assert_eq!(source.asset("/../../Cargo.toml"), Ok(None));
        assert_eq!(source.asset("../Cargo.toml"), Ok(None));
        assert_eq!(source.asset("/assets/../../Cargo.toml"), Ok(None));
    }
}

#[test]
fn a_path_written_with_the_other_separator_is_refused() {
    for source in both() {
        assert_eq!(source.asset(r"..\Cargo.toml"), Ok(None));
    }
}

#[test]
fn a_path_that_only_marks_where_it_is_reaches_the_same_file() {
    for source in both() {
        assert!(read(source, "/./assets/./app.js").contains("the app"));
    }
}

#[test]
fn the_two_readings_of_one_app_agree() {
    for asked in ["/", "/assets/app.js", "/assets/app.css", "/services/sonarr"] {
        assert_eq!(
            read(Source::Embedded(&EMBEDDED), asked),
            read(on_disk(), asked),
            "the same app read two ways is the same app: {asked}"
        );
    }
}

#[test]
fn a_directory_holding_an_index_holds_an_app() {
    for source in both() {
        assert!(source.holds_an_app());
    }
}

#[test]
fn a_directory_holding_no_index_holds_no_app() {
    assert!(!Source::Embedded(&NOT_AN_APP).holds_an_app());
    assert!(!Source::on_disk(PathBuf::from("/lemonfiber/no/such/app"), LARGEST_MIB).holds_an_app());
}

#[test]
fn a_build_carrying_no_app_answers_nothing_rather_than_something_else() {
    let empty = Source::Embedded(&NOT_AN_APP);
    assert_eq!(empty.asset("/"), Ok(None));
    assert_eq!(empty.asset("/assets/app.js"), Ok(None));
}

#[test]
fn a_path_of_nothing_but_separators_is_still_the_app() {
    assert_eq!(within("///").as_deref(), Some(Path::new("index.html")));
}
