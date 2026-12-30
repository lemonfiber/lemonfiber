use std::path::Path;

use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::stored::{stored, Job, Left, Removal, Service, Stored};
use lemonfiber_core::uninstall::Backups;

use super::kept;

fn a_layout() -> Paths {
    Paths::rooted(
        Path::new("/home/op/.config"),
        Path::new("/home/op/.local/share"),
    )
}

fn shown(removal: Removal) -> String {
    kept(&stored(&a_layout(), removal)).text()
}

#[test]
fn a_listing_names_the_two_directories_and_everything_under_them() {
    let said = shown(Removal::NotAsked);
    assert!(said.contains("/home/op/.config/lemonfiber"), "{said}");
    assert!(said.contains("/home/op/.local/share/lemonfiber"), "{said}");
    assert!(said.contains("the settings file"), "{said}");
    assert!(said.contains("why "), "{said}");
}

#[test]
fn what_holds_a_credential_says_so_beside_its_name() {
    let said = shown(Removal::NotAsked);
    assert!(
        said.contains("the settings file — holds a credential"),
        "{said}"
    );
}

#[test]
fn what_is_not_lemonfibers_is_said_under_the_list_rather_than_left_out() {
    let said = shown(Removal::NotAsked);
    assert!(
        said.contains("Not lemonfiber's, and never removed:"),
        "{said}"
    );
    assert!(said.contains("your library and your downloads"), "{said}");
}

/// The consequence before the question: what would go is on the screen, and the
/// line saying nothing has gone is under it.
#[test]
fn an_unconfirmed_run_lists_what_would_go_and_says_nothing_went() {
    let said = shown(Removal::Unconfirmed);
    assert!(
        said.starts_with("Removing everything lemonfiber keeps"),
        "{said}"
    );
    assert!(said.contains("/home/op/.config/lemonfiber"), "{said}");
    assert!(
        said.ends_with("Nothing was removed. Add --confirm to remove it."),
        "{said}"
    );
}

/// Through the printer rather than by calling this module, because what a
/// terminal draws is what the printer chose for the outcome — an arm nothing
/// reaches renders nowhere, however good the renderer under it is.
#[test]
fn the_printer_reaches_this_renderer_for_this_outcome() {
    let report = stored(&a_layout(), Removal::NotAsked);
    let drawn = crate::render::shaped(&lemonfiber_core::app::Outcome::Stored(report)).text();
    assert!(
        drawn.contains("What lemonfiber keeps on this machine"),
        "{drawn}"
    );
    assert!(drawn.contains("the settings file"), "{drawn}");
}

/// A report naming nothing beside it says nothing about it, rather than opening
/// a heading with no rows under it.
#[test]
fn a_report_with_nothing_beside_it_says_nothing_about_that() {
    let bare = Stored {
        beside: Vec::new(),
        ..stored(&a_layout(), Removal::NotAsked)
    };
    let said = kept(&bare).text();
    assert!(!said.contains("Not lemonfiber's"), "{said}");
    assert!(said.contains("the settings file"), "{said}");
}

#[test]
fn a_confirmed_run_names_what_went_and_what_was_left_alone() {
    let said = shown(Removal::Done {
        gone: vec!["/home/op/.config/lemonfiber".to_owned()],
        left: Vec::new(),
    });
    assert!(said.contains("Removed:"), "{said}");
    assert!(said.contains("/home/op/.config/lemonfiber"), "{said}");
    assert!(said.contains("Your library, your downloads"), "{said}");
}

/// A directory that would not go is named with what the machine said about it.
/// Being told everything was removed and finding one still there is being told
/// something false.
#[test]
fn a_directory_that_would_not_go_is_named_with_the_reason() {
    let said = shown(Removal::Done {
        gone: Vec::new(),
        left: vec![Left {
            at: "/home/op/.local/share/lemonfiber".to_owned(),
            why: "permission denied".to_owned(),
        }],
    });
    assert!(said.starts_with("Nothing was removed."), "{said}");
    assert!(said.contains("removed by hand"), "{said}");
    assert!(said.contains("permission denied"), "{said}");
}

#[test]
fn what_would_go_names_each_services_files_that_no_backup_is_made_and_what_still_runs() {
    let with = |running: Option<Vec<String>>, removal: Removal| {
        kept(&Stored {
            services: vec![Service {
                service: "sonarr".to_owned(),
                at: vec!["/srv/stack/config/sonarr".to_owned()],
            }],
            running,
            ..stored(&a_layout(), removal)
        })
        .text()
    };

    let silent = with(None, Removal::Unconfirmed);
    for said in [
        "own files would go for good",
        "/srv/stack/config/sonarr",
        "makes no backup first",
        "/home/op/.local/share/lemonfiber/backups",
        "Docker did not answer",
    ] {
        assert!(silent.contains(said), "{said}: {silent}");
    }
    let running = with(Some(vec!["sonarr".to_owned()]), Removal::Unconfirmed);
    assert!(running.contains("Still running: sonarr."), "{running}");
    assert!(running.contains("lemonfiber down"), "{running}");
    let stopped = with(Some(Vec::new()), Removal::Unconfirmed);
    assert!(!stopped.contains("Still running"), "{stopped}");
    assert!(!stopped.contains("Docker did not answer"), "{stopped}");
    let listed = with(None, Removal::NotAsked);
    assert!(
        listed.contains("Each service's own files, its settings"),
        "{listed}"
    );
    assert!(!listed.contains("makes no backup"), "{listed}");
}

#[test]
fn what_is_left_after_a_removal_is_said_to_be_only_the_backups() {
    let left = Backups {
        at: "/srv/backups".to_owned(),
        archives: 2,
        bytes: 2_000,
        newest: None,
        puts_back: None,
        newest_made: None,
        marked: Vec::new(),
        alone: true,
        by_hand: "rm -rf /srv/backups".to_owned(),
    };
    let with = |removal: Removal| {
        kept(&Stored {
            only_backups: Some(left.clone()),
            ..stored(&a_layout(), removal)
        })
        .text()
    };
    let only = "Only your backups are left of what lemonfiber keeps on this machine, in \
                /srv/backups: 2 archives";
    assert!(with(Removal::NotAsked).starts_with(only));
    assert!(with(Removal::Unconfirmed).starts_with(only));
    let done = with(Removal::Done {
        gone: vec!["/srv".to_owned()],
        left: Vec::new(),
    });
    assert!(!done.contains(only), "{done}");
}

#[test]
fn the_jobs_are_named_with_what_a_removal_does_with_each() {
    let job = |name: &str, kept: Option<&str>| Job {
        name: name.to_owned(),
        what: "brings the stack back".to_owned(),
        kept: kept.map(str::to_owned),
    };
    let with = |jobs: Option<Vec<Job>>, removal: Removal| {
        kept(&Stored {
            jobs,
            ..stored(&a_layout(), removal)
        })
        .text()
    };
    let done = || Removal::Done {
        gone: vec!["/home/op/.config/lemonfiber".to_owned()],
        left: Vec::new(),
    };
    let both = || Some(vec![job("boot", None), job("watch", Some("it is a rig's"))]);

    for (removal, says) in [
        (Removal::NotAsked, "keeps running for lemonfiber:"),
        (Removal::Unconfirmed, "which would be taken off:"),
        (done(), "Jobs taken off this machine:"),
    ] {
        let said = with(both(), removal);
        assert!(said.contains(says), "{said}");
        assert!(said.contains("  boot — brings the stack back"), "{said}");
        assert!(said.contains("  watch — it is a rig's"), "{said}");
    }

    let none = with(Some(Vec::new()), Removal::Unconfirmed);
    assert!(!none.contains("Jobs"), "{none}");
    let unread = with(None, Removal::Unconfirmed);
    assert!(unread.contains("could not be read"), "{unread}");
}

/// Where Docker does not answer, both the listing before the yes and the answer say how the
/// containers are removed, and the answer does not claim they are untouched.
#[test]
fn a_removal_that_cannot_see_the_containers_says_how_they_go() {
    let unseen = |removal| {
        kept(&Stored {
            unseen: Some(lemonfiber_core::uninstall::Unseen {
                said: "Docker does not answer.".to_owned(),
                clean_up: "docker rm -f these".to_owned(),
                in_place: vec!["/stack/config/sonarr".to_owned()],
            }),
            agreement: Some("0f0f0f0f".to_owned()),
            ..stored(&a_layout(), removal)
        })
        .text()
    };

    let asked = unseen(Removal::Unconfirmed);
    assert!(asked.contains("add --unseen 0f0f0f0f"), "{asked}");
    assert!(asked.contains("lost for good"), "{asked}");
    for removal in [
        Removal::Unconfirmed,
        Removal::Done {
            gone: vec!["/data".to_owned()],
            left: Vec::new(),
        },
    ] {
        let said = unseen(removal);
        assert!(said.contains("docker rm -f these"), "{said}");
        assert!(said.contains("  /stack/config/sonarr"), "{said}");
        assert!(!said.contains("the containers are untouched"), "{said}");
    }
}

/// Where Docker does not answer, the listing names the yes that removes it all the same.
#[test]
fn a_removal_docker_says_nothing_of_names_its_own_yes() {
    let asked = kept(&Stored {
        agreement: Some("0f0f0f0f".to_owned()),
        ..stored(&a_layout(), Removal::Unconfirmed)
    })
    .text();
    assert!(asked.contains("Start Docker and add --confirm"), "{asked}");
    assert!(asked.contains("add --unseen 0f0f0f0f"), "{asked}");
    assert!(asked.contains("lost for good"), "{asked}");
}
