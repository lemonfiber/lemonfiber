use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_manifest::container::Mount;

use super::{marked, noted, put_aside, standing, told};
use crate::app::Ctx;
use crate::test_support::Holds;

/// A machine whose stack is where its layout says.
fn machine(name: &str) -> Ctx {
    let dir = Scratch::new(name);
    let paths = crate::config::paths::Paths::rooted(&dir.join("config"), &dir.join("data"));
    let mut ctx = crate::test_support::a_context().build();
    ctx.settings.stack_dir = Some(paths.stack());
    ctx.stack = crate::test_support::embedded();
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    ctx.settings.env_file = Some(paths.env_file());
    ctx.archives = Some(crate::archive::Archiving {
        paths,
        vault: std::sync::Arc::new(crate::app::fixtures::FakeArchive::roomy()),
    });
    Holds::holding(ctx, dir)
}

/// The directory `name` of the mount tree, made, with `files` in it.
fn directory(ctx: &Ctx, name: &str, files: &[&str]) -> std::path::PathBuf {
    let at = super::tree(ctx).join(name);
    assert!(std::fs::create_dir_all(&at).is_ok());
    for file in files {
        assert!(std::fs::write(at.join(file), "a book").is_ok());
    }
    at
}

#[tokio::test]
async fn a_directory_written_down_is_told_with_whose_it_is_for_as_long_as_it_holds_something() {
    let ctx = machine("sparing-noted");
    let library = directory(&ctx, "books/library", &["a.epub"]);
    let import = directory(&ctx, "books/import", &[]);

    assert!(noted(&ctx, &[library.clone(), import, "/elsewhere".into()]).is_ok());
    assert!(noted(&ctx, std::slice::from_ref(&library)).is_ok());

    let said = told(&ctx).await.unwrap_or_default();
    let said: Vec<(&str, &str)> = said
        .iter()
        .map(|one| (one.service.as_str(), one.at.as_str()))
        .collect();
    assert_eq!(said, [("books", library.display().to_string().as_str())]);
}

#[test]
fn a_directory_on_record_that_lies_elsewhere_is_none() {
    let ctx = machine("sparing-planted");
    let _ = directory(&ctx, "books", &["a.epub"]);
    let at = super::kept_at(&ctx).unwrap_or_default();
    let planted = r#"["books", "../../config", "/etc", "books/../.."]"#;
    assert!(std::fs::write(at, planted).is_ok());

    assert_eq!(standing(&ctx).ok(), Some(Vec::new()));
}

#[cfg(unix)]
#[test]
fn a_directory_that_is_a_link_is_none() {
    let ctx = machine("sparing-linked");
    let theirs = directory(&ctx, "tv/theirs", &["a.epub"]);
    let own = directory(&ctx, "books", &[]);
    let linked = own.join("library");
    assert!(std::os::unix::fs::symlink(theirs, &linked).is_ok());

    assert!(noted(&ctx, &[linked]).is_ok());

    assert_eq!(standing(&ctx).ok(), Some(Vec::new()));
}

/// Something may have been put aside in a directory that cannot be looked at, so what takes
/// everything beside it away is refused rather than told of a part.
#[cfg(unix)]
#[test]
fn a_directory_that_cannot_be_looked_at_keeps_everything_where_it_is() {
    use std::os::unix::fs::PermissionsExt as _;
    let ctx = machine("sparing-shut");
    let library = directory(&ctx, "books/library", &["a.epub"]);
    let own = super::tree(&ctx).join("books");
    assert!(noted(&ctx, std::slice::from_ref(&library)).is_ok());
    let mode = |mode| std::fs::set_permissions(&own, std::fs::Permissions::from_mode(mode)).is_ok();
    assert!(mode(0o000));

    let left = standing(&ctx);

    assert!(mode(0o755));
    let why = left.err().map(|why| why.summary).unwrap_or_default();
    assert!(!why.is_empty());
    assert_eq!(standing(&ctx).ok(), Some(vec![library]));
}

#[test]
fn what_was_put_aside_is_found_beside_a_service_and_beside_a_directory_people_use() {
    let ctx = machine("sparing-aside");
    let library = directory(&ctx, "books/library", &["a.epub"]);
    assert!(noted(&ctx, &[library]).is_ok());
    let put = ["books/library.kept-7", "kiosk.kept-5"].map(|name| directory(&ctx, name, &[]));
    for other in [
        "books/library.kept-old",
        "books/own.kept-6",
        ".kept-8",
        "kiosk",
    ] {
        let _ = directory(&ctx, other, &[]);
    }

    let found = put_aside(&ctx).unwrap_or_default();

    let named: Vec<(&str, std::path::PathBuf)> = found
        .iter()
        .map(|one| (one.service.as_str(), one.at.clone()))
        .collect();
    let [library, tree] = put;
    assert_eq!(named, [("books", library), ("kiosk", tree)]);
}

#[test]
fn a_record_that_cannot_be_read_is_said() {
    let ctx = machine("sparing-damaged");
    let _ = directory(&ctx, "books", &[]);
    let at = super::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(at, "{").is_ok());

    assert!(standing(&ctx).is_err());
    assert!(put_aside(&ctx).is_err());
}

#[test]
fn a_mount_counts_where_its_manifest_marks_it() {
    let mut placed = crate::test_support::a_placed("books", &[], None);
    placed.fields.mount = ["library", "cache"]
        .map(|from| Mount {
            from: from.to_owned(),
            to: format!("/{from}"),
            ro: false,
            spared: from == "library",
            state: None,
            index: None,
        })
        .to_vec();
    let version = crate::test_support::an_installed("books", vec![placed]);

    let stack = std::path::Path::new("/srv/stack");
    assert_eq!(
        marked(&version, stack),
        [stack.join("mounts/books/library")]
    );
}

/// Nothing but the record leads to one beside a directory no manifest and no record names.
#[test]
fn what_was_put_aside_where_it_lay_is_found_by_its_own_name() {
    let ctx = machine("sparing-beside");
    let lay = directory(&ctx, "books/cache.kept-7", &["index"]);
    assert!(put_aside(&ctx).is_ok_and(|found| found.is_empty()));

    let gone = super::tree(&ctx).join("books/gone.kept-7");
    assert!(noted(&ctx, &[lay.clone(), gone]).is_ok());

    let found = put_aside(&ctx).unwrap_or_default();
    let named: Vec<_> = found.iter().map(|one| (&*one.service, &one.at)).collect();
    assert_eq!(named, [("books", &lay)]);
    assert_eq!(standing(&ctx).ok(), Some(vec![lay]));
}
