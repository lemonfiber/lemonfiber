use super::{is_icon, is_picture, no_icon, wrong};

#[test]
fn a_picture_is_a_png_by_a_plain_name() {
    for good in [
        "sonarr.png",
        "nzbhydra2.png",
        "uptime-kuma.png",
        "komga.own.png",
        "9.png",
    ] {
        assert!(is_picture(good), "{good}");
    }
    for bad in [
        "",
        ".png",
        "..png",
        "-a.png",
        "sonarr",
        "sonarr.svg",
        "sonarr.webp",
        "Sonarr.png",
        "sonarr.PNG",
        "mdi-magnet",
        "si-plex",
        "a/b.png",
        "../a.png",
        "a\\b.png",
        "a b.png",
        "https://example.com/a.png",
        "//example.com/a.png",
        "a.png?x",
        "a.png\n",
    ] {
        assert!(!is_picture(bad), "{bad:?}");
    }
}

#[test]
fn a_label_beginning_with_a_letter_is_a_container_s_name() {
    for good in ["bazarr", "a", "subtitles-1", "x9"] {
        assert_eq!(wrong(good), None, "{good}");
    }
}

#[test]
fn a_name_that_is_no_label_or_reads_as_a_number_is_refused_saying_why() {
    for (bad, why) in [
        ("", "not one DNS label"),
        ("Bazarr", "not one DNS label"),
        ("bazarr-", "not one DNS label"),
        ("baz.arr", "not one DNS label"),
        (&"a".repeat(64), "not one DNS label"),
        ("77e670703184", "does not begin with a letter"),
        ("1e5", "does not begin with a letter"),
        ("-bazarr", "not one DNS label"),
        ("inf", "reads as a number"),
        ("infinity", "reads as a number"),
        ("nan", "reads as a number"),
    ] {
        assert!(
            wrong(bad).is_some_and(|said| said.contains(why)),
            "{bad}: {:?}",
            wrong(bad)
        );
    }
}

#[test]
fn an_icon_is_from_the_dashboards_own_set_and_anything_else_is_refused_saying_what_is() {
    for good in [
        "sonarr.png",
        "sonarr.svg",
        "sonarr.webp",
        "mdi-magnet",
        "si-plex",
    ] {
        assert!(is_icon(good), "{good}");
        assert_eq!(no_icon(good), None, "{good}");
    }
    for bad in [
        "",
        "sonarr",
        ".png",
        "mdi-",
        "Sonarr.png",
        "https://example.com/sonarr.png",
        "//example.com/sonarr.png",
        "/icons/sonarr.png",
        "{{HOMEPAGE_VAR_ICON}}",
        "{{ x }}.png",
        "hl-sonarr",
        "favicon",
    ] {
        assert!(!is_icon(bad), "{bad:?}");
        assert!(
            no_icon(bad).is_some_and(|said| {
                said.contains(&format!("{bad:?}"))
                    && said.contains(".png, .svg or .webp")
                    && said.contains("never an address")
            }),
            "{bad:?}"
        );
    }
}
