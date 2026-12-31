use lemonfiber_core::model::{Carried, CarriedOver, Outside, Spared, Uncarried};

use super::{said, spared};

fn carried(links: usize, aside: Option<&str>) -> Carried {
    Carried {
        service: "books".to_owned(),
        volume: "0a0a".to_owned(),
        to: "/srv/mounts/books/library".to_owned(),
        files: 3,
        bytes: 2048,
        links: (0..links).map(|one| format!("link-{one}")).collect(),
        aside: aside.map(str::to_owned),
    }
}

#[test]
fn nothing_carried_over_is_nothing_said() {
    assert_eq!(said(&CarriedOver::default()).text(), "");
}

#[test]
fn what_was_carried_is_named_with_its_size_and_how_to_clear_the_old_copy_up() {
    let over = CarriedOver {
        carried: vec![carried(0, None)],
        ..CarriedOver::default()
    };

    let said = said(&over).text();

    for part in [
        "3 files (2.0 KiB)",
        "/srv/mounts/books/library",
        "docker volume rm 0a0a",
        "Do not use docker volume prune",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
    assert!(
        !said.contains("Links") && !said.contains("earlier copy"),
        "{said}"
    );
}

#[test]
fn links_left_out_are_counted_and_the_first_of_them_named() {
    for (links, more) in [(2, false), (7, true)] {
        let over = CarriedOver {
            carried: vec![carried(links, Some("/srv/mounts/books/library.kept-1"))],
            ..CarriedOver::default()
        };

        let said = said(&over).text();

        assert!(
            said.contains(&format!("Left out: {links} (link-0, link-1")),
            "{said}"
        );
        assert_eq!(said.contains("and 2 more"), more, "{said}");
        assert!(said.contains("library.kept-1"), "{said}");
    }
}

#[test]
fn what_was_not_carried_is_named_with_why() {
    let outside = Outside {
        service: "books".to_owned(),
        volume: "0a0a".to_owned(),
        to: "/srv/mounts/books/library".to_owned(),
    };
    let over = CarriedOver {
        uncarried: vec![Uncarried {
            service: "tv".to_owned(),
            why: "the disk is full".to_owned(),
            remedy: "Free 1 GiB".to_owned(),
        }],
        outside: vec![outside.clone()],
        lost: vec![outside],
        ..CarriedOver::default()
    };

    let said = said(&over).text();

    for part in [
        "the disk is full",
        "Free 1 GiB",
        "held others already",
        "is gone",
    ] {
        assert!(said.contains(part), "{part}: {said}");
    }
}

#[test]
fn a_directory_that_stays_is_named_with_what_it_holds() {
    let said = spared(&[Spared {
        service: "books".to_owned(),
        at: "/srv/mounts/books/library".to_owned(),
        files: 3,
        bytes: 2048,
    }])
    .text();

    assert!(
        said.contains("/srv/mounts/books/library stays") && said.contains("3 files (2.0 KiB)"),
        "{said}"
    );
}
