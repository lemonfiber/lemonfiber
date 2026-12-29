use std::collections::BTreeSet;
use std::path::PathBuf;

use lemonfiber_core::ports::filesystem::{FsKind, Identity, StorageFacts};
use lemonfiber_core::ports::occupancy::Occupant;
use lemonfiber_core::ports::service::Seeded;
use lemonfiber_core::space::{
    reckon, Candidate, Gone, Left, Measured, Reckoning, Reclaimed, Role, Stalled, Standing, Survey,
    Tally, Volume, RATIO_CONSEQUENCE,
};

use super::{letting, reckoning};

/// A walked file with a given number of names pointing at it.
fn file(path: &str, bytes: u64, inode: u64, links: u64) -> Occupant {
    Occupant {
        path: PathBuf::from(path),
        bytes,
        identity: Some(Identity { file: inode, links }),
    }
}

/// A volume with the given room left, reached the given way.
fn volume(role: Role, at: &str, available: u64, kind: &str, committed: u64) -> Volume {
    Volume::measured(
        role,
        &PathBuf::from(at),
        &StorageFacts {
            point: PathBuf::from("/srv"),
            kind: FsKind::classify(kind),
            removable: false,
            available,
            total: 1_000_000_000_000,
        },
        committed,
        lemonfiber_core::instant::Instant::from_seconds(1_700_000_000),
    )
}

/// The files the stack below holds beneath its data root.
fn on_disk() -> Vec<Occupant> {
    vec![
        file("/srv/media/downloads/Imported/a.mkv", 8_000, 41, 2),
        file("/srv/media/films/Imported/a.mkv", 8_000, 41, 2),
        file("/srv/media/downloads/Never.Taken/b.mkv", 3_000, 42, 1),
    ]
}

/// The stack with its data root walked again, now holding `files`, folded the way a
/// reckoning folds a walk: knowing what the client holds before it begins.
fn walked(mut measured: Measured, files: Vec<Occupant>) -> Measured {
    let held = measured.held.iter().map(|download| download.name.clone());
    let mut survey = Survey::beneath(&measured.root, held.collect::<Vec<String>>());
    for occupant in files {
        survey.add(occupant);
    }
    measured.data = survey;
    measured
}

/// A stack whose disk holds one imported file and one nothing ever took.
fn a_stack() -> Measured {
    let measured = Measured {
        volumes: vec![volume(
            Role::Data,
            "/srv/media",
            40_000_000_000,
            "ext4",
            35_000_000_000,
        )],
        root: PathBuf::from("/srv/media"),
        data: Survey::default(),
        services: Tally::default(),
        landing: 35_000_000_000,
        held: vec![
            Seeded {
                name: "Imported".to_owned(),
                bytes: 8_000,
                ratio: 175,
            },
            Seeded {
                name: "Never.Taken".to_owned(),
                bytes: 3_000,
                ratio: 0,
            },
        ],
        awaited: BTreeSet::new(),
        stalled: Vec::new(),
        marked: BTreeSet::new(),
    };
    walked(measured, on_disk())
}

/// What the report reads as.
fn said(reckoned: &Reckoning) -> String {
    reckoning(reckoned).text()
}

#[test]
fn when_it_runs_out_is_read_before_anything_else() {
    let text = said(&reckon(&a_stack()));
    let projected = text.find("still to land").unwrap_or(usize::MAX);
    let went = text.find("Where the room went").unwrap_or(0);
    assert!(
        projected < went,
        "the question somebody came here for is first:\n{text}"
    );
    assert!(text.contains("the data location"), "{text}");
}

#[test]
fn a_shared_file_reads_as_both_figures_and_what_the_sharing_saved() {
    let text = said(&reckon(&a_stack()));
    assert!(text.contains("on the disk"), "{text}");
    assert!(text.contains("saved by linking"), "{text}");
}

#[test]
fn which_lines_an_answer_takes_is_marked_beside_them_rather_than_inferred() {
    // The scope of what is being agreed to belongs on the same screen as the
    // figures. The line that costs nothing carries the mark; the one that costs
    // a tracker's opinion does not.
    let text = said(&reckon(&a_stack()));
    let marked: Vec<&str> = text
        .lines()
        .filter(|line| line.contains("what answering the offer takes"))
        .collect();
    assert_eq!(marked.len(), 1, "{text}");
    assert!(
        marked
            .first()
            .is_some_and(|line| line.contains("nothing ever took these")),
        "{text}"
    );
}

#[test]
fn what_removing_a_seeding_torrent_costs_is_beside_it_rather_than_afterwards() {
    let text = said(&reckon(&a_stack()));
    let ratio = text.find("ratio of 1.75").unwrap_or(usize::MAX);
    let cost = text.find("cost the account").unwrap_or(usize::MAX);
    assert!(ratio < cost, "the cost follows the figure:\n{text}");
    assert!(
        text.contains("nothing ever linked this into a library"),
        "and the one that costs nothing says so:\n{text}"
    );
}

#[test]
fn nothing_is_removed_without_an_answer_and_the_offer_says_what_it_excludes() {
    let reckoned = reckon(&a_stack());
    let text = said(&reckoned);
    assert!(text.contains("Nothing was removed."), "{text}");
    assert!(
        text.contains(&format!("lemonfiber space --offer {}", reckoned.agreement)),
        "the answer is the offer's own name: {text}"
    );
    assert!(text.contains("never a torrent still seeding"), "{text}");
}

#[test]
fn a_full_disk_says_what_stopping_protects() {
    let mut measured = a_stack();
    measured.volumes = vec![volume(Role::Data, "/srv/media", 1_000, "ext4", 0)];
    let text = said(&reckon(&measured));
    assert!(text.contains("Nothing new is being fetched"), "{text}");
    assert!(text.contains("database"), "{text}");
    assert!(text.contains("if it fills"), "{text}");
}

#[test]
fn a_reading_across_a_share_is_dated_rather_than_presented_as_now() {
    let mut measured = a_stack();
    measured.volumes = vec![volume(Role::Data, "/mnt/nas", 40_000_000_000, "nfs", 0)];
    let text = said(&reckon(&measured));
    assert!(text.contains("across a network share"), "{text}");
    assert!(
        text.contains("as it stood at 2023-11-14T22:13:20 UTC"),
        "{text}"
    );
}

#[test]
fn a_volume_nobody_could_read_says_so_rather_than_showing_a_figure() {
    let mut measured = a_stack();
    measured.volumes = vec![Volume::measured(
        Role::Data,
        &PathBuf::from("/srv/media"),
        &StorageFacts {
            point: PathBuf::new(),
            kind: FsKind::classify(""),
            removable: false,
            available: 0,
            total: 0,
        },
        0,
        lemonfiber_core::instant::Instant::EPOCH,
    )];
    let text = said(&reckon(&measured));
    assert!(text.contains("could not be read"), "{text}");
}

#[test]
fn an_import_that_stopped_says_to_free_room_before_retrying() {
    let mut measured = a_stack();
    measured.stalled = vec![Stalled {
        name: "Never.Taken".to_owned(),
        said: Some("No space left on device".to_owned()),
    }];
    let text = said(&reckon(&measured));
    assert!(text.contains("Stopped part-way"), "{text}");
    assert!(text.contains("No space left on device"), "{text}");
    assert!(text.contains("written so far"), "{text}");
    assert!(text.contains("before retrying"), "{text}");
}

#[test]
fn an_import_that_stopped_with_nothing_written_names_no_figure() {
    let mut measured = a_stack();
    measured.stalled = vec![Stalled {
        name: "Unheard.Of".to_owned(),
        said: None,
    }];
    let text = said(&reckon(&measured));
    assert!(text.contains("Unheard.Of"), "{text}");
    assert!(!text.contains("written so far"), "{text}");
}

#[test]
fn an_answered_run_says_what_went_and_what_would_not() {
    let taken = Reckoning {
        reclaimed: Some(Reclaimed {
            rehearsed: false,
            gone: vec!["/srv/media/downloads/Never.Taken/b.mkv".to_owned()],
            bytes: 3_000,
            left: vec![Left {
                at: "/srv/media/downloads/Held/a.rar".to_owned(),
                why: "permission denied".to_owned(),
            }],
        }),
        ..reckon(&a_stack())
    };
    let text = said(&taken);
    assert!(text.contains("Removed, freeing"), "{text}");
    assert!(text.contains("removed by hand"), "{text}");
    assert!(text.contains("permission denied"), "{text}");
}

#[test]
fn an_answered_run_that_took_nothing_says_nothing_went() {
    let taken = Reckoning {
        reclaimed: Some(Reclaimed {
            rehearsed: false,
            gone: Vec::new(),
            bytes: 0,
            left: Vec::new(),
        }),
        ..reckon(&a_stack())
    };
    assert!(said(&taken).contains("Nothing was removed."));
}

/// A rehearsed cleanup took nothing, so it is labelled as one and says what would
/// have gone rather than reporting it as room freed.
#[test]
fn a_rehearsed_run_says_what_would_have_gone_and_frees_nothing() {
    let rehearsed = Reckoning {
        reclaimed: Some(Reclaimed {
            rehearsed: true,
            gone: vec!["/srv/media/downloads/Never.Taken/b.mkv".to_owned()],
            bytes: 3_000,
            left: Vec::new(),
        }),
        ..reckon(&a_stack())
    };
    let text = said(&rehearsed);
    assert!(text.contains("Rehearsed: nothing was removed."), "{text}");
    assert!(text.contains("Never.Taken/b.mkv"), "{text}");
    assert!(!text.contains("Removed, freeing"), "{text}");
}

#[test]
fn a_disk_with_nothing_reclaimable_says_so_rather_than_offering_nothing() {
    let text = said(&reckon(&Measured::default()));
    assert!(
        text.contains("Nothing here can be got back for free."),
        "{text}"
    );
}

#[test]
fn what_the_operator_asked_to_be_left_alone_says_so_and_carries_no_ratio() {
    let mut measured = a_stack();
    measured.marked = BTreeSet::from(["Never.Taken".to_owned()]);
    let text = said(&reckon(&measured));
    assert!(
        text.contains("you asked for this one to be left alone"),
        "{text}"
    );
    assert!(text.contains("left alone at your request"), "{text}");
    assert!(
        !text.contains("what answering the offer takes"),
        "nothing on offer, so nothing is marked as taken: {text}"
    );
}

#[test]
fn a_torrent_that_downloaded_nothing_is_said_rather_than_shown_as_a_number() {
    let mut measured = a_stack();
    measured.held = vec![Seeded {
        name: "Imported".to_owned(),
        bytes: 8_000,
        ratio: u32::MAX,
    }];
    let text = said(&reckon(&measured));
    assert!(text.contains("given back more than it ever took"), "{text}");
    assert!(!text.contains("ratio of 42"), "{text}");
}

#[test]
fn a_disk_whose_only_reclaimable_room_is_seeding_invites_no_answer() {
    // Everything here is reclaimable and none of it is on offer, which is the
    // case that would read as an invitation if the offer were decided by there
    // being anything reclaimable at all.
    let mut measured = a_stack();
    measured.held = vec![Seeded {
        name: "Imported".to_owned(),
        bytes: 8_000,
        ratio: 175,
    }];
    let measured = walked(
        measured,
        vec![file("/srv/media/downloads/Imported/a.mkv", 8_000, 41, 2)],
    );
    let text = said(&reckon(&measured));
    assert!(text.contains("still seeding"), "{text}");
    assert!(
        text.contains("Nothing here can be got back for free."),
        "{text}"
    );
    assert!(!text.contains("--offer"), "{text}");
}

#[test]
fn a_file_far_out_of_line_with_the_rest_is_pointed_at() {
    let floor = 20 * 1024 * 1024 * 1024;
    let mut files = on_disk();
    for number in 0..9 {
        files.push(file(
            &format!("/srv/media/films/ordinary-{number}.mkv"),
            floor / 20,
            100 + number,
            1,
        ));
    }
    files.push(file("/srv/media/films/A.Remux.mkv", floor * 2, 200, 1));
    let measured = walked(a_stack(), files);
    let text = said(&reckon(&measured));
    assert!(text.contains("Far larger than anything else"), "{text}");
    assert!(text.contains("A.Remux.mkv"), "{text}");
    assert!(text.contains("times the middle file"), "{text}");
}

#[test]
fn a_projection_nobody_could_work_out_says_so() {
    // A volume whose free space could not be read still has a queue committed to
    // it, and the line about that queue must not invent what will be left.
    let unreadable = Volume {
        projected: None,
        committed: 5_000,
        ..volume(Role::Data, "/srv/media", 0, "", 0)
    };
    let mut measured = a_stack();
    measured.volumes = vec![unreadable];
    assert!(said(&reckon(&measured)).contains("nobody could work out"));
}

/// The offer over one seeding download, which is what every case below reads.
fn an_offer() -> lemonfiber_core::space::Letting {
    lemonfiber_core::space::letting::offering(Candidate {
        name: "Imported".to_owned(),
        bytes: 8_000,
        standing: Standing::Seeding { ratio: 175 },
        consequence: Some(RATIO_CONSEQUENCE.to_owned()),
    })
}

/// What one offer says, as one string.
fn offered(offer: &lemonfiber_core::space::Letting) -> String {
    letting(offer).text()
}

/// The cost comes before the way to answer, and the way to answer is the name.
#[test]
fn an_offer_puts_what_it_costs_above_the_only_way_to_agree_to_it() {
    let offer = an_offer();
    let printed = offered(&offer);
    let cost = printed.find("ratio");
    let answer = printed.find(offer.agreement.as_str());

    assert!(
        printed.contains("still seeding at a ratio of 1.75"),
        "{printed}"
    );
    assert!(
        printed.contains("library"),
        "what stays is said too: {printed}"
    );
    assert!(printed.contains("stop-seeding"), "{printed}");
    assert!(
        cost.is_some() && answer.is_some() && cost < answer,
        "nobody reaches the name to answer with without passing the cost: {printed}"
    );
    assert!(
        printed.contains("Nothing has been removed"),
        "an offer is not a removal: {printed}"
    );
}

/// A torrent is named by whoever made it, so its name in the command to copy is one word the
/// shell reads nothing in.
#[cfg(unix)]
#[test]
fn a_download_named_as_a_command_is_one_word_of_the_command_to_answer_with() {
    let mut offer = an_offer();
    offer.download.name = "A film $(id)".to_owned();

    let printed = offered(&offer);

    assert!(
        printed.contains("lemonfiber stop-seeding 'A film $(id)' --offer "),
        "{printed}"
    );
}

/// A rehearsal says what would go and is not read as a download that went.
#[test]
fn a_rehearsal_and_a_removal_do_not_read_alike() {
    let rehearsed = lemonfiber_core::space::Letting {
        gone: Some(Gone {
            name: "Imported".to_owned(),
            bytes: 8_000,
            rehearsed: true,
        }),
        ..an_offer()
    };
    let taken = lemonfiber_core::space::Letting {
        gone: Some(Gone {
            name: "Imported".to_owned(),
            bytes: 8_000,
            rehearsed: false,
        }),
        ..an_offer()
    };

    assert!(offered(&rehearsed).contains("Nothing was asked"));
    assert!(offered(&taken).contains("no longer seeding"));
    assert_ne!(offered(&rehearsed), offered(&taken));
}

/// A download nothing ever imported is offered without a consequence to weigh.
#[test]
fn one_that_costs_nothing_is_offered_with_nothing_to_weigh() {
    let free = lemonfiber_core::space::letting::offering(Candidate {
        name: "Never.Taken".to_owned(),
        bytes: 3_000,
        standing: Standing::NeverImported,
        consequence: None,
    });
    let printed = offered(&free);
    assert!(printed.contains("loses nothing"), "{printed}");
    assert!(!printed.contains("ratio"), "{printed}");
}
