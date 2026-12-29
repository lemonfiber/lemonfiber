use lemonfiber_fixtures::scratch::Scratch;

use super::{read, MOST_BYTES, MOST_FILES};

/// A plugin's source of this test's own, its service `syncer` shipping `files` as its
/// recording files.
fn shipping(tag: &str, files: &[(&str, &[u8])]) -> Scratch {
    let root = Scratch::new(&format!("left-{tag}"));
    for (path, bytes) in files {
        let at = root.join("recordings/syncer/files").join(path);
        let _ = at.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(at, bytes);
    }
    root
}

#[test]
fn a_service_shipping_no_recording_files_has_none_and_one_shipping_them_has_each_sorted() {
    let none = shipping("none", &[]);
    let some = shipping("some", &[("b/two.json", b"2"), ("a.json", b"1")]);

    assert_eq!(read(&none, "syncer"), Ok(Vec::new()));
    assert_eq!(
        read(&some, "syncer"),
        Ok(vec![
            ("a.json".to_owned(), b"1".to_vec()),
            ("b/two.json".to_owned(), b"2".to_vec()),
        ])
    );
}

#[test]
fn recording_files_past_either_bound_are_refused_naming_the_service() {
    let named: Vec<String> = (0..=MOST_FILES).map(|at| format!("{at}.json")).collect();
    let many: Vec<(&str, &[u8])> = named
        .iter()
        .map(|path| (path.as_str(), b"{}".as_slice()))
        .collect();
    let heavy = vec![b'x'; usize::try_from(MOST_BYTES).unwrap_or(usize::MAX) + 1];

    for root in [
        shipping("many", &many),
        shipping("heavy", &[("heavy.bin", heavy.as_slice())]),
    ] {
        assert_eq!(
            read(&root, "syncer"),
            Err(format!(
                "service syncer's recording files pass {MOST_FILES} files or {MOST_BYTES} bytes"
            ))
        );
    }
}

#[cfg(unix)]
#[test]
fn a_link_among_the_recording_files_is_refused() {
    let root = shipping("linked", &[("one.json", b"{}")]);
    let _ = std::os::unix::fs::symlink(
        root.join("recordings/syncer/files/one.json"),
        root.join("recordings/syncer/files/two.json"),
    );

    assert!(
        read(&root, "syncer").is_err_and(|why| why.contains("two.json is a link")),
        "{:?}",
        read(&root, "syncer")
    );
}
