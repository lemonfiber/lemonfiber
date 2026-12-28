use crate::refusing::tests::siblings::{refused_at, running};

/// Where a page's pictures are served from.
const SERVED: &str = "pictures = \"/app/public/icons\"\n";

#[test]
fn the_page_a_dashboards_speaker_applies_may_say_where_its_pictures_are_served_from() {
    let itself = running(&format!("speaks = [\"dashboard.show@1\"]\n{SERVED}"), &[]);
    assert!(
        refused_at(&itself, "komga", "pictures").is_empty(),
        "{itself:?}"
    );
    let fronted = running(
        "speaks = [\"dashboard.show@1\"]\nfronts = \"komga-page\"\n",
        &[("komga-page", SERVED)],
    );
    assert!(
        refused_at(&fronted, "komga-page", "pictures").is_empty(),
        "{fronted:?}"
    );
}

#[test]
fn any_other_service_saying_so_is_refused() {
    for (added, siblings, id) in [
        (SERVED.to_owned(), vec![], "komga"),
        (
            format!("speaks = [\"dashboard.show@1\"]\nfronts = \"komga-page\"\n{SERVED}"),
            vec![("komga-page", "")],
            "komga",
        ),
        (
            "speaks = [\"dashboard.show@1\"]\n".to_owned(),
            vec![("komga-page", SERVED)],
            "komga-page",
        ),
    ] {
        let said = running(&added, &siblings);
        assert!(
            matches!(
                refused_at(&said, id, "pictures").as_slice(),
                [one] if one.contains("no speaker of dashboard.show@1 applies")
            ),
            "{added}: {said:?}"
        );
    }
}

#[test]
fn where_the_pictures_are_served_from_is_held_to_what_a_mount_may_land_on() {
    for (at, why) in [
        ("app/icons", "not the root"),
        ("/", "not the root"),
        ("/data/icons", "is inside the data mount"),
        ("/config", "is the target of another mount"),
    ] {
        let said = running(
            &format!("speaks = [\"dashboard.show@1\"]\npictures = \"{at}\"\n"),
            &[],
        );
        assert!(
            refused_at(&said, "komga", "pictures")
                .iter()
                .any(|one| one.contains(why)),
            "{at}: {said:?}"
        );
    }
}

#[test]
fn the_page_a_dashboards_speaker_applies_saying_nothing_is_refused() {
    for (added, siblings, id) in [
        ("speaks = [\"dashboard.show@1\"]\n", vec![], "komga"),
        (
            "speaks = [\"dashboard.show@1\"]\nfronts = \"komga-page\"\n",
            vec![("komga-page", "")],
            "komga-page",
        ),
    ] {
        let said = running(added, &siblings);
        assert!(
            matches!(
                refused_at(&said, id, "pictures").as_slice(),
                [one] if one.contains("is missing on the service whose page")
            ),
            "{added}: {said:?}"
        );
    }
}
