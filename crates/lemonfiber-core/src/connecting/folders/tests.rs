use lemonfiber_fixtures::scratch::Scratch;

use super::{held, is_whole, within, Held, LONGEST, LOOKED_AT};

#[test]
fn only_a_whole_path_holding_nothing_unseen_is_one() {
    for given in [
        "/",
        "/media",
        "/srv/my films",
        r"D:\Media",
        "D:/Media",
        r"\\nas\media",
    ] {
        assert!(is_whole(given), "{given:?}");
    }
    for given in [
        "",
        "media",
        "./media",
        "~/media",
        "D:media",
        "1:/media",
        "/srv/../etc",
        "/srv/./media",
        r"D:\Media\..\Windows",
        "/srv/me\ndia",
        "/srv/me\u{202e}dia",
        "/srv/me\u{200b}dia",
        "/srv/me\u{3164}dia",
    ] {
        assert!(!is_whole(given), "{given:?}");
    }
    let long = |letters| format!("/{}", "a".repeat(letters));
    assert!(is_whole(&long(LONGEST - 1)));
    assert!(!is_whole(&long(LONGEST)));
}

#[test]
fn a_step_is_added_as_the_computer_that_names_the_folder_writes_it() {
    for (folder, whole) in [
        ("/srv/media", "/srv/media/movies"),
        ("/srv/media/", "/srv/media/movies"),
        ("/", "/movies"),
        (r"/srv/a\b", r"/srv/a\b/movies"),
        (r"D:\Media", r"D:\Media\movies"),
        (r"D:\", r"D:\movies"),
        ("D:/Media", "D:/Media/movies"),
        (r"\\nas\media", r"\\nas\media\movies"),
    ] {
        assert_eq!(within(folder, "movies"), whole);
    }
}

#[test]
fn the_nearest_file_is_named_and_a_folder_without_one_holds_nothing() {
    let scratch = Scratch::new("folder-held");
    let folder = scratch.join("movies");
    assert_eq!(held(&folder), Held::Nothing);

    let film = folder.join("Sintel (2010)");
    assert!(std::fs::create_dir_all(&film).is_ok());
    assert!(std::fs::write(folder.join(".hidden"), "").is_ok());
    assert_eq!(held(&folder), Held::Nothing);

    assert!(std::fs::write(film.join("Sintel.mkv"), "").is_ok());
    assert_eq!(
        held(&folder),
        Held::File("Sintel (2010)/Sintel.mkv".to_owned())
    );

    assert!(std::fs::write(folder.join("Near.mkv"), "").is_ok());
    assert_eq!(held(&folder), Held::File("Near.mkv".to_owned()));
}

#[test]
fn a_folder_that_cannot_be_read_through_is_never_said_to_be_empty() {
    let scratch = Scratch::new("folder-unread");
    let file = scratch.join("a-file");
    assert!(std::fs::write(&file, "").is_ok());
    assert_eq!(held(&file), Held::Unread);

    let odd = scratch.join("odd");
    assert!(std::fs::create_dir_all(&odd).is_ok());
    assert!(std::fs::write(odd.join("a\u{200b}b.mkv"), "").is_ok());
    assert_eq!(held(&odd), Held::Unread);

    let many = scratch.join("many");
    assert!(std::fs::create_dir_all(&many).is_ok());
    for nth in 0..=LOOKED_AT {
        assert!(std::fs::write(many.join(format!(".{nth}")), "").is_ok());
    }
    assert_eq!(held(&many), Held::Unread);
}

#[cfg(unix)]
#[test]
fn a_link_and_a_name_that_is_no_text_are_not_asked_about() {
    use std::os::unix::ffi::OsStrExt;

    let scratch = Scratch::new("folder-linked");
    let film = scratch.join("a.mkv");
    assert!(std::fs::write(&film, "").is_ok());
    let linked = scratch.join("linked");
    assert!(std::fs::create_dir_all(&linked).is_ok());
    assert!(std::os::unix::fs::symlink(&film, linked.join("b.mkv")).is_ok());
    assert_eq!(held(&linked), Held::Nothing);

    let named = linked.join(std::ffi::OsStr::from_bytes(b"\xff.mkv"));
    if std::fs::write(named, "").is_ok() {
        assert_eq!(held(&linked), Held::Unread);
    }
}
