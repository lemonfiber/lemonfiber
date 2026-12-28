use crate::refusing::tests::{names, said, with};

/// What is said of the fixture's service providing `provides` and naming `through`.
fn naming(provides: &str, through: &str) -> Vec<String> {
    said(&with(&format!("signs_in_through = {through}\n")).replace(
        "provides    = [\"media.serve\", \"komga:kobo-sync\"]",
        &format!("provides    = [\"{provides}\"]"),
    ))
}

/// Whether anything of what is `said` is about the field.
fn about_it(said: &[String]) -> bool {
    names(said, &["signs_in_through"])
}

#[test]
fn a_request_service_may_name_each_media_server_it_signs_a_household_in_through() {
    let said = naming("request.intake", "[\"jellyfin\", \"emby\", \"plex\"]");

    assert!(!about_it(&said), "{said:?}");
}

#[test]
fn a_service_that_takes_no_requests_may_not_name_one() {
    let said = naming("media.serve", "[\"jellyfin\"]");

    assert!(
        names(&said, &["signs_in_through", "provides request.intake"]),
        "{said:?}"
    );
}

#[test]
fn an_empty_list_one_named_twice_and_one_unknown_are_each_refused() {
    for (through, why) in [
        ("[]", "names no media server"),
        ("[\"emby\", \"emby\"]", "names emby twice"),
        ("[\"kodi\"]", "names kodi, which is not a media server"),
    ] {
        let said = naming("request.intake", through);

        assert!(names(&said, &["signs_in_through", why]), "{said:?}");
    }
}
