use lemonfiber_core::model::{Adrift, Carried, CarriedOver, Outside, Spared, Uncarried};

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
        unread: false,
        lacks: None,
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
        "in the Docker volume 0a0a",
        "do not use docker volume prune",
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
        beside: "/srv/mounts/books/library-from-volume".to_owned(),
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

    assert!(said.starts_with("LOOK AT THIS: books"), "{said}");
    for part in [
        "the disk is full",
        "Free 1 GiB",
        "library-from-volume",
        "Keep the volume until",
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
        unread: false,
        aside: false,
    }])
    .text();

    assert!(
        said.contains("/srv/mounts/books/library stays") && said.contains("3 files (2.0 KiB)"),
        "{said}"
    );
}

#[test]
fn a_volume_nobody_has_is_named_with_how_to_get_its_files_out() {
    let over = CarriedOver {
        adrift: vec![Adrift {
            volume: "0a0a".to_owned(),
            files: 3,
            bytes: 2048,
            empty: vec!["/srv/mounts/books/library".to_owned()],
        }],
        ..CarriedOver::default()
    };

    let said = said(&over).text();

    assert!(said.contains("cannot be told"), "{said}");
    assert!(said.contains("-v 0a0a:/from:ro"), "{said}");
}

#[test]
fn files_the_version_that_runs_does_not_read_are_said_to_be_so() {
    let unread = Carried {
        unread: true,
        ..carried(0, None)
    };
    let over = CarriedOver {
        carried: vec![unread],
        ..CarriedOver::default()
    };

    let said = said(&over).text();

    assert!(said.contains("does not read them"), "{said}");
}

#[test]
fn files_without_the_one_the_service_finds_them_by_are_said_to_go_unlisted() {
    let lacking = Carried {
        lacks: Some("metadata.db".to_owned()),
        ..carried(0, None)
    };
    let over = CarriedOver {
        carried: vec![lacking],
        ..CarriedOver::default()
    };

    let said = said(&over).text();

    assert!(
        said.contains("metadata.db, which is not among them")
            && said.contains("will not list them")
            && said.contains("add them again in books itself"),
        "{said}"
    );
}

#[test]
fn an_engine_nobody_could_ask_is_said() {
    let over = CarriedOver {
        unasked: true,
        ..CarriedOver::default()
    };

    assert!(said(&over).text().contains("could not be reached"));
}

#[test]
fn files_left_in_their_volume_are_named_with_how_to_get_them_out() {
    let one = |to: &str| Outside {
        service: "books".to_owned(),
        volume: "0a0a".to_owned(),
        to: to.to_owned(),
        beside: to.to_owned(),
    };
    for (to, is_told) in [("/srv/mounts/books/library", true), ("", false)] {
        let over = CarriedOver {
            left: vec![one(to)],
            ..CarriedOver::default()
        };

        let said = said(&over).text();

        assert!(said.contains("stay in the Docker volume 0a0a"), "{said}");
        assert_eq!(said.contains("To copy them out"), is_told, "{said}");
    }
}

#[test]
fn a_service_that_waits_for_a_refused_one_names_that_one_and_no_reason_of_its_own() {
    use lemonfiber_core::model::{LeftOut, Wanted};
    let left = [LeftOut {
        service: "qbittorrent".to_owned(),
        runs_on: false,
        wants: Wanted::Service {
            service: "gluetun".to_owned(),
        },
    }];
    let over = CarriedOver {
        left_out: left.to_vec(),
        ..CarriedOver::default()
    };

    let said = said(&over).text();

    assert!(
        said.contains("qbittorrent is not started: it waits for gluetun, which it runs through"),
        "{said}"
    );
    assert_eq!(
        super::left_out(&left).text(),
        said,
        "status says it the same"
    );
}

#[test]
fn files_put_aside_before_are_named_as_that() {
    let said = spared(&[Spared {
        service: "books".to_owned(),
        at: "/srv/mounts/books/library.kept-5".to_owned(),
        files: 3,
        bytes: 2048,
        unread: false,
        aside: true,
    }])
    .text();

    assert!(
        said.contains("library.kept-5 stays: files of books"),
        "{said}"
    );
    assert!(said.contains("put aside before"), "{said}");
}
