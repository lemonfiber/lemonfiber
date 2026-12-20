use std::path::{Path, PathBuf};

use super::{core_pinned_as_targets_names, fronted, fronted_into, source, MANIFEST, WRITTEN};

/// The manifest of a plugin whose adapter fronts the service `sonarr`.
const FRONTING: &str = r#"
[[service]]
id = "sonarr-adapter"
fronts = "sonarr"

[[service]]
id = "sonarr"
tag = "4.0.20"
digest = "sha256:abc"
"#;

/// What `fronted.rs` holds for [`FRONTING`].
const WRITES: &str = "/// The release of the image the adapter fronts, as `plugin.toml` tags it.
pub const RELEASE: &str = \"4.0.20\";

/// The digest of the image that release was recorded from, as `plugin.toml` pins it.
pub const DIGEST: &str = \"sha256:abc\";
";

/// A commit of the core.
const COMMIT: &str = "c1e4f4a30a803d0dd015089def0d065f6b95f1ea";

/// A directory of its own for `name`, holding each of `files` by name.
fn directory(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("adapter-build-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    for (file, text) in files {
        let _ = std::fs::write(dir.join(file), text);
    }
    dir
}

fn table(text: &str) -> toml::Table {
    text.parse().unwrap_or_default()
}

#[test]
fn the_release_and_digest_of_the_image_fronted_are_written_as_constants() {
    assert_eq!(source(&table(FRONTING)), Ok(WRITES.to_owned()));
}

#[test]
fn a_manifest_pinning_no_image_fronted_is_refused_by_what_it_lacks() {
    for (manifest, refused) in [
        ("", "no service of plugin.toml fronts another"),
        (
            "[[service]]\nid = \"a\"\nfronts = \"b\"",
            "plugin.toml has no service b",
        ),
        (
            "[[service]]\nid = \"a\"\nfronts = \"a\"\ndigest = \"sha256:abc\"",
            "plugin.toml tags no release for a",
        ),
        (
            "[[service]]\nid = \"a\"\nfronts = \"a\"\ntag = \"1\"",
            "plugin.toml pins no digest for a",
        ),
    ] {
        assert_eq!(source(&table(manifest)), Err(refused.to_owned()));
    }
}

#[test]
fn fronted_rs_is_written_into_the_output_directory() {
    let root = directory("fronted", &[(MANIFEST, FRONTING)]);
    let out = directory("fronted-out", &[]);
    let manifest = root.join(MANIFEST);
    assert_eq!(fronted_into(&manifest, Some(out.clone().into())), Ok(()));
    assert_eq!(
        std::fs::read_to_string(out.join(WRITTEN)).ok().as_deref(),
        Some(WRITES)
    );
}

#[test]
fn nothing_is_written_without_an_output_directory_a_manifest_or_room() {
    let root = directory("unwritten", &[(MANIFEST, FRONTING), ("unparsed", "[")]);
    let manifest = root.join(MANIFEST);
    assert_eq!(
        fronted_into(&manifest, None),
        Err("Cargo named no output directory".to_owned())
    );
    for unread in [root.join("missing"), root.join("unparsed")] {
        let refused = fronted_into(&unread, Some(root.clone().into()));
        assert!(
            refused
                .as_ref()
                .is_err_and(|why| why.contains("could not be read")),
            "{refused:?}"
        );
    }
    let refused = fronted_into(&manifest, Some(root.join("missing").into()));
    assert!(
        refused
            .as_ref()
            .is_err_and(|why| why.starts_with("fronted.rs could not be written")),
        "{refused:?}"
    );
    assert!(fronted().is_err(), "a test is no build script");
}

/// A crate manifest taking the core's crates at `pin`, and one crate from elsewhere.
fn cargo(pin: &str) -> String {
    format!(
        "[dependencies]\n\
         kit = {{ git = \"https://github.com/lemonfiber/lemonfiber\", {pin} }}\n\
         other = {{ git = \"https://example.invalid/other\", rev = \"x\" }}\n\
         plain = \"1\"\n\
         [build-dependencies]\n\
         build = {{ git = \"https://github.com/lemonfiber/lemonfiber\", {pin} }}\n"
    )
}

fn pinned(name: &str, cargo: &str, targets: &str) -> Result<(), String> {
    let root = directory(name, &[("Cargo.toml", cargo), ("targets.toml", targets)]);
    core_pinned_as_targets_names(Path::new(&root))
}

#[test]
fn every_crate_of_the_core_pinned_at_the_commit_or_release_named_is_in_place() {
    let commit = format!("commit = \"{COMMIT}\"");
    assert_eq!(
        pinned("commit", &cargo(&format!("rev = \"{COMMIT}\"")), &commit),
        Ok(())
    );
    assert_eq!(
        pinned(
            "release",
            &cargo("tag = \"v0.19.2\""),
            "lemonfiber = \"0.19.2\""
        ),
        Ok(())
    );
}

#[test]
fn a_crate_of_the_core_pinned_elsewhere_is_named() {
    let commit = format!("commit = \"{COMMIT}\"");
    assert_eq!(
        pinned("astray", &cargo("rev = \"0000\""), &commit),
        Err(format!(
            "targets.toml names {COMMIT}, and these crates of the core are pinned elsewhere: \
             kit at \"0000\", build at \"0000\""
        ))
    );
    assert!(pinned("unpinned", &cargo("branch = \"main\""), &commit).is_err());
}

#[test]
fn nothing_is_compared_without_both_files_or_a_crate_of_the_core() {
    let commit = format!("commit = \"{COMMIT}\"");
    assert_eq!(
        pinned("no-core", "[dependencies]\nplain = \"1\"\n", &commit),
        Err("Cargo.toml pins no crate of https://github.com/lemonfiber/lemonfiber".to_owned())
    );
    assert_eq!(
        pinned("no-target", &cargo("tag = \"v1\""), "other = \"1\""),
        Err("targets.toml names no commit and no release".to_owned())
    );
    let refused = core_pinned_as_targets_names(Path::new("/nowhere/at/all"));
    assert!(
        refused
            .as_ref()
            .is_err_and(|why| why.contains("could not be read")),
        "{refused:?}"
    );
}
