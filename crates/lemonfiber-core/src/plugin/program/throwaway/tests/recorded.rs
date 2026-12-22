//! The files a copy is laid with for a recording alone.

use lemonfiber_fixtures::scratch::Scratch;

use super::super::{Starting, Throwaway, MOST_BYTES, MOST_FILES};
use super::{of, put, SERVICE};

/// What `copy` holds at `relative`.
fn held_at(copy: &Throwaway, relative: &str) -> Option<Vec<u8>> {
    std::fs::read(copy.path().join(relative)).ok()
}

/// `files`, each a path the copy is laid at to a file beneath the source.
fn recording(files: &[(&str, &str)]) -> std::collections::BTreeMap<String, String> {
    files
        .iter()
        .map(|(path, file)| ((*path).to_owned(), (*file).to_owned()))
        .collect()
}

#[test]
fn a_recorded_file_is_laid_beside_the_starting_files_as_it_is() {
    let source = Scratch::new("throwaway-recorded");
    put(&source, "config/recyclarr/recyclarr.yml", b"sonarr: {}\n");
    put(
        &source,
        "recording/Preferences.xml",
        b"<Preferences GdmEnabled=\"0\"/>\n",
    );
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };

    let laid = copy.recorded(
        &source,
        &recording(&[("Library/Plex/Preferences.xml", "recording/Preferences.xml")]),
    );

    assert_eq!(laid, Ok(()));
    assert_eq!(
        held_at(&copy, "Library/Plex/Preferences.xml"),
        Some(b"<Preferences GdmEnabled=\"0\"/>\n".to_vec())
    );
    assert_eq!(
        held_at(&copy, "recyclarr.yml"),
        Some(b"sonarr: {}\n".to_vec())
    );
}

#[test]
fn a_recorded_file_is_laid_over_no_starting_file() {
    let source = Scratch::new("throwaway-recorded-over");
    put(&source, "config/recyclarr/recyclarr.yml", b"sonarr: {}\n");
    put(&source, "config/recyclarr/includes/a.yml", b"a\n");
    put(&source, "recording/recyclarr.yml", b"radarr: {}\n");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    for path in ["recyclarr.yml", "./recyclarr.yml", "includes"] {
        let laid = copy.recorded(&source, &recording(&[(path, "recording/recyclarr.yml")]));
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains(path) && why.contains("is a starting file already")),
            "{path}: {laid:?}"
        );
    }
    assert_eq!(
        held_at(&copy, "recyclarr.yml"),
        Some(b"sonarr: {}\n".to_vec())
    );
}

#[test]
fn a_recorded_file_that_is_not_there_is_refused() {
    let source = Scratch::new("throwaway-recorded-absent");
    put(&source, "recording/here.xml", b"x");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    for file in ["recording/absent.xml", "nowhere/absent.xml"] {
        let laid = copy.recorded(&source, &recording(&[("prefs.xml", file)]));
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains(file) && why.contains("is not there")),
            "{file}: {laid:?}"
        );
    }
    assert_eq!(held_at(&copy, "prefs.xml"), None);
}

#[test]
fn a_recorded_file_from_outside_the_source_or_laid_outside_the_copy_is_refused() {
    let source = Scratch::new("throwaway-recorded-outside-paths");
    put(&source, "recording/prefs.xml", b"x");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    for (path, file) in [
        ("../prefs.xml", "recording/prefs.xml"),
        ("/prefs.xml", "recording/prefs.xml"),
        ("prefs.xml", "../recording/prefs.xml"),
        ("", "recording/prefs.xml"),
    ] {
        let laid = copy.recorded(&source, &recording(&[(path, file)]));
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains("is not a file beneath the plugin's source")),
            "{path} {file}: {laid:?}"
        );
    }
    assert_eq!(held_at(&copy, "prefs.xml"), None);
}

#[cfg(unix)]
#[test]
fn a_recorded_file_reached_through_a_link_or_not_a_file_is_refused() {
    let source = Scratch::new("throwaway-recorded-linked");
    let outside = Scratch::new("throwaway-recorded-outside");
    put(&outside, "secret.xml", b"not the plugin's");
    put(&outside, "dir/secret.xml", b"not the plugin's");
    let _ = std::fs::create_dir_all(source.join("recording"));
    let _ = std::os::unix::fs::symlink(
        outside.join("secret.xml"),
        source.join("recording/named.xml"),
    );
    let _ = std::os::unix::fs::symlink(outside.join("dir"), source.join("linked"));
    let _ = std::fs::create_dir_all(source.join("recording/a-directory"));
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    for file in [
        "recording/named.xml",
        "linked/secret.xml",
        "recording/a-directory",
    ] {
        let laid = copy.recorded(&source, &recording(&[("prefs.xml", file)]));
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains("no recorded file may be either")),
            "{file}: {laid:?}"
        );
    }
    assert_eq!(held_at(&copy, "prefs.xml"), None);
}

#[test]
fn recorded_files_and_starting_files_together_stay_within_the_bounds() {
    let many = Scratch::new("throwaway-recorded-many");
    for index in 0..MOST_FILES {
        put(&many, &format!("config/recyclarr/{index}.yml"), b"x");
    }
    put(&many, "recording/one.xml", b"x");
    let copy = Throwaway::of(of(&many), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    let laid = copy.recorded(&many, &recording(&[("one.xml", "recording/one.xml")]));
    assert!(
        laid.as_ref()
            .is_err_and(|why| why.contains("pass 64 files")),
        "{laid:?}"
    );

    let heavy = Scratch::new("throwaway-recorded-heavy");
    let half = usize::try_from(MOST_BYTES / 2).unwrap_or_default();
    put(&heavy, "config/recyclarr/a.bin", &vec![0; half]);
    put(&heavy, "recording/b.bin", &vec![0; half + 1]);
    put(&heavy, "recording/c.bin", &vec![0; half]);
    let copy = Throwaway::of(of(&heavy), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    let laid = copy.recorded(&heavy, &recording(&[("b.bin", "recording/b.bin")]));
    assert!(
        laid.as_ref().is_err_and(|why| why.contains("bytes")),
        "{laid:?}"
    );
    assert_eq!(
        copy.recorded(&heavy, &recording(&[("c.bin", "recording/c.bin")])),
        Ok(())
    );
}

#[cfg(unix)]
#[test]
fn a_recorded_file_that_cannot_be_looked_at_or_read_is_refused_rather_than_taken_as_absent() {
    use std::os::unix::fs::PermissionsExt as _;
    let source = Scratch::new("throwaway-recorded-unlooked");
    put(&source, "recording/prefs.xml", b"x");
    let copy = Throwaway::of(of(&source), &lemonfiber_fixtures::ports::Chance::cycling());
    assert!(copy.is_ok());
    let Ok(copy) = copy else { return };
    let recording_at = source.join("recording");
    let _ = std::fs::set_permissions(&recording_at, std::fs::Permissions::from_mode(0o000));
    let looked = std::fs::symlink_metadata(recording_at.join("prefs.xml")).is_ok();
    let laid = copy.recorded(&source, &recording(&[("prefs.xml", "recording/prefs.xml")]));
    let _ = std::fs::set_permissions(&recording_at, std::fs::Permissions::from_mode(0o755));
    if !looked {
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains("the recorded file could not be read")),
            "{laid:?}"
        );
    }

    let file = recording_at.join("prefs.xml");
    let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000));
    let readable = std::fs::read(&file).is_ok();
    let laid = copy.recorded(&source, &recording(&[("prefs.xml", "recording/prefs.xml")]));
    let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644));
    if !readable {
        assert!(
            laid.as_ref()
                .is_err_and(|why| why.contains("the recorded file could not be read")),
            "{laid:?}"
        );
    }
}

/// A copy of the files `source` ships, recorded over each of `replaced`, a path among them
/// to a file beneath the source.
fn replacing(source: &Scratch, replaced: &[(&str, &str)]) -> Result<Throwaway, String> {
    Throwaway::recording(
        Starting {
            root: source,
            service: SERVICE,
        },
        &recording(replaced),
        &lemonfiber_fixtures::ports::Chance::cycling(),
    )
}

#[test]
fn a_replaced_starting_file_is_written_from_its_replacement_with_each_secret_it_names() {
    let source = Scratch::new("throwaway-replaced");
    put(
        &source,
        lemonfiber_bundle::MANIFEST,
        crate::plugin::program::tests::declaring_a_key().as_bytes(),
    );
    let shipped = b"dht: true\nkey: {{secret:api-key}}\n";
    put(&source, "config/recyclarr/inner/app.yml", shipped);
    put(
        &source,
        "config/recyclarr/other.yml",
        b"key: {{secret:api-key}}\n",
    );
    put(
        &source,
        "recording/app.yml",
        b"dht: false\nkey: {{secret:api-key}}\n",
    );

    let copy = replacing(&source, &[("inner/app.yml", "recording/app.yml")]);

    assert!(copy.is_ok(), "{copy:?}");
    let Ok(copy) = copy else { return };
    let minted = copy
        .written()
        .find(|(secret, _)| *secret == "api-key")
        .map(|(_, value)| value.to_owned())
        .unwrap_or_default();
    assert_eq!(minted.len(), 32, "{minted:?}");
    assert_eq!(
        held_at(&copy, "inner/app.yml"),
        Some(format!("dht: false\nkey: {minted}\n").into_bytes())
    );
    assert_eq!(
        held_at(&copy, "other.yml"),
        Some(format!("key: {minted}\n").into_bytes())
    );
    assert_eq!(
        std::fs::read(source.join("config/recyclarr/inner/app.yml")).ok(),
        Some(shipped.to_vec()),
        "the plugin's own starting file is left as shipped"
    );
}

#[test]
fn a_replacement_where_no_starting_file_lies_or_that_is_not_there_is_refused_naming_the_path() {
    let source = Scratch::new("throwaway-replaced-nothing");
    put(&source, "config/recyclarr/includes/a.yml", b"a\n");
    put(&source, "recording/a.yml", b"b\n");
    for path in ["absent.yml", "includes", "../recyclarr/includes/a.yml"] {
        let refused = replacing(&source, &[(path, "recording/a.yml")]);
        assert!(
            refused
                .as_ref()
                .is_err_and(|why| why.contains(path) && why.contains("no starting file lies there")),
            "{path}: {refused:?}"
        );
    }
    let absent = replacing(&source, &[("includes/a.yml", "recording/absent.yml")]);
    assert!(
        absent.as_ref().is_err_and(|why| why
            .contains("recording/absent.yml is not there, so nothing is laid at includes/a.yml")),
        "{absent:?}"
    );
}

#[test]
fn starting_files_stay_within_the_bytes_they_may_weigh_once_one_is_replaced() {
    let source = Scratch::new("throwaway-replaced-heavy");
    let half = usize::try_from(MOST_BYTES / 2).unwrap_or_default();
    put(&source, "config/recyclarr/a.bin", &vec![0; half]);
    put(&source, "config/recyclarr/b.bin", b"b");
    put(&source, "recording/fits.bin", &vec![0; half]);
    put(&source, "recording/over.bin", &vec![0; half + 1]);
    put(&source, "recording/beside.bin", b"c");

    let over = replacing(&source, &[("b.bin", "recording/over.bin")]);
    assert!(
        over.as_ref().is_err_and(|why| why.contains("bytes")),
        "{over:?}"
    );

    let fits = replacing(&source, &[("b.bin", "recording/fits.bin")]);
    assert!(fits.is_ok(), "{fits:?}");
    let beside = fits
        .and_then(|copy| copy.recorded(&source, &recording(&[("c.bin", "recording/beside.bin")])));
    assert!(
        beside.as_ref().is_err_and(|why| why.contains("bytes")),
        "a recorded file is weighed beside what the replacement weighs: {beside:?}"
    );
}
