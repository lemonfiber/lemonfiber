use super::{chosen, judged, own, Unfit, GENERIC, MOST_BYTES};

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
    let set = ["generic.png", "sonarr.png", "komga.png"];
    let holding = |more: &'static str| move |name: &str| set.contains(&name) || name == more;

    let without = holding("");
    assert_eq!(chosen("sonarr", None, &without), "sonarr.png");
    assert_eq!(chosen("reader", Some("komga.png"), &without), "komga.png");
    assert_eq!(chosen("reader", None, &without), GENERIC);
    assert_eq!(chosen("sonarr", Some("gone.png"), &without), GENERIC);
    for elsewhere in ["mdi-television", "sonarr.svg", "https://example.com/a.png"] {
        assert_eq!(chosen("sonarr", Some(elsewhere), &without), "sonarr.png");
        assert_eq!(chosen("reader", Some(elsewhere), &without), GENERIC);
    }

    let with = holding("reader.own.png");
    assert_eq!(chosen("reader", Some("komga.png"), &with), own("reader"));
}

#[test]
fn a_plugins_own_picture_is_shown_for_no_other_service() {
    let held = |name: &str| name == "reader.own.png";

    assert_eq!(chosen("reader-sidecar", None, &held), GENERIC);
    assert_eq!(chosen("other", Some("reader.png"), &held), GENERIC);
}
