use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::erasing::Erasing;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::walking::Walking;

use super::{admits, critical, pulled_into, space};
use crate::config::Settings;
use crate::platform::Environment;
use crate::ports::filesystem::{FsKind, Identity, StorageFacts};
use crate::ports::occupancy::Occupant;
use crate::ports::service::Seeded;
use crate::space::{Level, Role, Room, Standing};
use crate::test_support::{SeedFs, a_context, env_without_password, nowhere, torrent};

/// A walked file with a given number of names pointing at it.
fn file(path: &str, bytes: u64, inode: u64, links: u64) -> Occupant {
    Occupant {
        path: PathBuf::from(path),
        bytes,
        identity: Some(Identity { file: inode, links }),
    }
}

/// A volume of a terabyte with the given room left.
fn facts(available: u64) -> StorageFacts {
    StorageFacts {
        point: PathBuf::from("/srv"),
        kind: FsKind::classify("ext4"),
        removable: false,
        available,
        total: 1_000_000_000_000,
    }
}

/// Settings naming a data location, and nothing else.
fn measuring() -> Settings {
    Settings {
        data_root: Some(PathBuf::from("/srv/media")),
        ..Settings::default()
    }
}

/// The tree every case here walks: one download that was imported and one that
/// nothing ever took.
fn a_tree() -> Vec<Occupant> {
    vec![
        file("/srv/media/downloads/Imported/a.mkv", 8_000, 41, 2),
        file("/srv/media/films/Imported/a.mkv", 8_000, 41, 2),
        file("/srv/media/downloads/Never.Taken/b.mkv", 3_000, 42, 1),
    ]
}

/// A context measuring a volume with the given room left, over the tree above.
fn measuring_a_volume(available: u64) -> crate::app::Ctx {
    a_context()
        .settings(measuring())
        .build()
        .with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(facts(available))))
        .with_occupancy(Walking::holding(a_tree()))
}

#[tokio::test]
async fn a_machine_with_no_data_location_is_told_to_set_one() {
    let ctx = a_context().build();
    let refused = space(&ctx, None, &[]).await;
    assert!(refused.is_err_and(|problem| problem.code == crate::space::NOWHERE_TO_MEASURE));
}

#[tokio::test]
async fn a_data_location_that_will_not_be_read_is_a_refusal_rather_than_an_empty_disk() {
    // Reporting nothing on the disk would read as an empty disk, which is the
    // opposite of what an unreadable one means.
    let ctx = a_context()
        .settings(measuring())
        .build()
        .with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(facts(500))))
        .with_occupancy(Walking::refusing("permission denied"));
    let refused = space(&ctx, None, &[]).await;
    assert!(
        refused.is_err_and(|problem| problem.code == crate::space::WALK_REFUSED
            && problem.detail.as_deref() == Some("permission denied"))
    );
}

#[tokio::test]
async fn the_reckoning_measures_the_volume_and_walks_what_is_on_it() {
    // Asserted through the answer rather than unwrapped out of it: a closure
    // for the case that cannot happen is a line no run ever reaches, and the
    // coverage gate counts it against a file every one of whose cases passed.
    let reckoned = space(&measuring_a_volume(900_000_000_000), None, &[]).await;
    assert!(
        reckoned.is_ok_and(|reckoned| {
            let headings: Vec<String> = reckoned
                .consumption
                .iter()
                .map(|line| line.category.heading())
                .collect();
            reckoned.level == Level::Ample
                && !reckoned.halted
                && reckoned.reclaimed.is_none()
                && headings.contains(&"downloads".to_owned())
                && headings.contains(&"films".to_owned())
        }),
        "an ample volume, walked, with nothing asked for and nothing taken"
    );
}

#[tokio::test]
async fn a_full_volume_halts_what_would_fetch_more_and_says_what_it_protects() {
    let ctx = measuring_a_volume(500);
    assert!(
        space(&ctx, None, &[])
            .await
            .is_ok_and(|reckoned| reckoned.halted)
    );

    let refused = admits(&ctx).await;
    assert!(refused.is_err_and(
        |problem| problem.code == crate::space::HALTED && problem.meaning.contains("database")
    ));
}

#[tokio::test]
async fn a_volume_with_room_lets_new_work_start() {
    assert!(admits(&measuring_a_volume(900_000_000_000)).await.is_ok());
}

#[tokio::test]
async fn a_disk_nobody_could_measure_does_not_stop_work_on_a_guess() {
    // A machine with no data location configured has filled nothing, and a halt
    // is a claim about a volume rather than about the absence of a reading.
    let ctx = a_context().build();
    assert!(
        space(&ctx, None, &[]).await.is_err(),
        "and the reading still says so"
    );
    assert!(admits(&ctx).await.is_ok());
}

/// A context whose torrent client, moved into its plugin, answers with one completed
/// download of that name, and whose disk is the tree above with room to spare.
///
/// `scratch` names the directory this run keeps its own files in, and every
/// caller passes a different one: those files are written to a real disk and
/// the cases run at the same time, so two sharing a directory would be one
/// wiping the other's while it was reading it.
fn holding_one(name: &str, scratch: &str) -> crate::app::Ctx {
    let http = Fake::by_path(vec![seeding(name)]);
    let env = env_without_password(scratch);
    torrent::reaching(
        a_context()
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                ..measuring()
            })
            .holding(env)
            .build()
            .with_http(http)
            .with_filesystem(Arc::new(
                SeedFs::keyed(None).with_facts(facts(900_000_000_000)),
            ))
            .with_occupancy(Walking::holding(a_tree())),
    )
}

/// The route answering the torrent client's adapter's `seeding` with one completed
/// download called `name`, three thousand bytes and nothing uploaded.
fn seeding(name: &str) -> (&'static str, Answer) {
    (
        torrent::operation("seeding"),
        torrent::answered(&vec![Seeded {
            name: name.to_owned(),
            bytes: 3_000,
            ratio: 0,
        }]),
    )
}

#[tokio::test]
async fn a_download_nothing_ever_linked_is_named_as_costing_nothing() {
    let reckoned = space(&holding_one("Never.Taken", "space-named"), None, &[]).await;
    assert!(
        reckoned.is_ok_and(|reckoned| reckoned
            .candidates
            .iter()
            .any(|candidate| candidate.standing == Standing::NeverImported)),
        "one name on disk is one nothing ever imported"
    );
}

#[tokio::test]
async fn nothing_is_removed_until_an_answer_arrives_and_then_only_what_was_offered() {
    let erasing = Erasing::willing();
    let ctx =
        holding_one("Never.Taken", "space-offered").with_eraser(Arc::clone(&erasing) as Arc<_>);

    assert!(space(&ctx, None, &[]).await.is_ok());
    assert!(
        erasing.asked().is_empty(),
        "a reading removes nothing, whatever it found"
    );

    let taken = answered(&ctx).await;
    assert_eq!(
        erasing.asked(),
        vec![PathBuf::from("/srv/media/downloads/Never.Taken/b.mkv")],
        "the imported one is not touched"
    );
    assert!(
        taken.is_ok_and(|taken| taken.reclaimed.is_some_and(|reclaimed| {
            reclaimed.bytes == 3_000 && reclaimed.left.is_empty() && !reclaimed.rehearsed
        }))
    );
}

#[tokio::test]
async fn what_could_not_be_removed_is_reported_rather_than_counted_as_freed() {
    let erasing = Erasing::refusing("permission denied");
    let ctx =
        holding_one("Never.Taken", "space-refused").with_eraser(Arc::clone(&erasing) as Arc<_>);
    let taken = answered(&ctx).await;
    assert!(
        taken.is_ok_and(
            |taken| taken.reclaimed.is_some_and(|reclaimed| reclaimed.bytes == 0
                && reclaimed.gone.is_empty()
                && reclaimed
                    .left
                    .first()
                    .is_some_and(|left| left.why == "permission denied"))
        )
    );
}

#[tokio::test]
async fn a_rehearsal_says_what_would_go_and_takes_nothing() {
    let erasing = Erasing::willing();
    let ctx = holding_one("Never.Taken", "space-rehearsed")
        .with_eraser(Arc::clone(&erasing) as Arc<_>)
        .rehearsing();
    let taken = answered(&ctx).await;
    assert!(erasing.asked().is_empty(), "a rehearsal removes nothing");
    assert!(
        taken.is_ok_and(|taken| taken.reclaimed.is_some_and(|reclaimed| {
            reclaimed.rehearsed && reclaimed.gone.len() == 1 && reclaimed.bytes == 3_000
        })),
        "and says so, rather than reporting what it would take as freed"
    );
}

/// An answer is spent only on the reading it was given for. Given for any other, it
/// is refused by name and nothing is taken.
#[tokio::test]
async fn an_answer_to_another_reading_is_refused_and_takes_nothing() {
    let erasing = Erasing::willing();
    let ctx =
        holding_one("Never.Taken", "space-another").with_eraser(Arc::clone(&erasing) as Arc<_>);
    let standing = space(&ctx, None, &[])
        .await
        .map(|reckoned| reckoned.agreement);

    let refused = space(&ctx, Some("00000000".to_owned()), &[]).await;

    assert!(erasing.asked().is_empty(), "nothing was taken");
    assert!(refused.is_err_and(|problem| {
        problem.code == crate::error::codes::space::ANOTHER_OFFER
            && problem.status() == 400
            && problem
                .remedies
                .first()
                .and_then(|remedy| remedy.detail.as_deref())
                .is_some_and(|detail| standing.is_ok_and(|name| detail.ends_with(&name)))
    }));
}

/// An answer narrowed to what its offer holds takes it; narrowed to anything else it is
/// refused, naming the word, and nothing is taken.
#[tokio::test]
async fn an_answer_narrows_only_to_what_its_offer_holds() {
    let erasing = Erasing::willing();
    let ctx =
        holding_one("Never.Taken", "space-narrowed").with_eraser(Arc::clone(&erasing) as Arc<_>);
    let offer = space(&ctx, None, &[])
        .await
        .map(|reckoned| reckoned.agreement)
        .ok();

    let refused = space(&ctx, offer.clone(), &["seeding".to_owned()]).await;

    assert!(erasing.asked().is_empty(), "nothing was taken");
    assert!(refused.is_err_and(|problem| {
        problem.code == crate::error::codes::space::NOT_ON_OFFER
            && problem.summary.starts_with("seeding")
    }));

    let taken = space(&ctx, offer, &["orphaned".to_owned()]).await;

    assert!(taken.is_ok_and(|reckoned| {
        reckoned
            .reclaimed
            .is_some_and(|reclaimed| !reclaimed.gone.is_empty())
    }));
    assert!(!erasing.asked().is_empty());
}

#[tokio::test]
async fn a_download_the_operator_already_answered_for_is_left_alone() {
    // The marker is the answer they gave the queue check rather than one of this
    // command's own: having said once that an item is theirs to manage is having
    // said it, and asking again somewhere else would be this product forgetting.
    let ctx = holding_one("Never.Taken", "space-answered");
    let beside = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name("accepted.json"));
    assert!(beside.is_some(), "the scratch machine keeps its answers");
    if let Some(at) = beside {
        let _ = std::fs::write(&at, "{\"checks\":[\"queue.Never.Taken\"]}");
    }

    let reckoned = space(&ctx, None, &[]).await;
    assert!(
        reckoned.is_ok_and(|reckoned| reckoned.candidates.iter().all(|candidate| {
            candidate.standing == Standing::LeftAlone && !candidate.offered()
        })),
        "what they answered for is never named as waste"
    );
}

/// A queue holding one item the curator has stopped making progress on.
fn stalled() -> Answer {
    crate::test_support::curators::answered(&crate::ports::service::Queue {
        total: 1,
        items: vec![crate::ports::service::Queued {
            title: "Never.Taken".to_owned(),
            status: "warning".to_owned(),
            state: "importPending".to_owned(),
            message: Some("No space left on device".to_owned()),
            download_id: None,
            grabs: 1,
        }],
    })
}

#[tokio::test]
async fn an_import_that_has_stopped_is_named_with_what_is_on_disk_for_it() {
    // The service is answering, so what it says about its own queue is what the
    // report carries — verbatim, because a permission denial or a full disk in
    // its own words is worth more than any reading of one.
    use crate::test_support::adapted;
    use crate::test_support::curators::ALL;
    let http = Fake::by_path(vec![
        seeding("Never.Taken"),
        (crate::test_support::curators::curated("queue"), stalled()),
    ]);
    let env = env_without_password("space-stalled");
    let mut ctx = torrent::reaching(
        a_context()
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                ..measuring()
            })
            .build()
            .with_http(http)
            .with_filesystem(Arc::new(
                SeedFs::keyed(None).with_facts(facts(900_000_000_000)),
            ))
            .with_occupancy(Walking::holding(a_tree())),
    );
    for curator in ALL {
        curator.moved_in(&ctx);
    }
    ctx.seams.engine = Arc::new(torrent::running().alongside(adapted::running(&ALL)));

    // A service still waiting for it is also what stops it being called waste,
    // whatever the filesystem says about how many names point at its file — so
    // both halves are asserted over the one answer.
    let reckoned = space(&ctx, None, &[]).await;
    assert!(
        reckoned.is_ok_and(|reckoned| {
            reckoned.interrupted.iter().any(|stopped| {
                stopped.name == "Never.Taken"
                    && stopped.said == "No space left on device"
                    && stopped.partial == 3_000
            }) && reckoned
                .candidates
                .iter()
                .all(|candidate| !candidate.offered())
        }),
        "the import that stopped is named with what is on disk, and offered to nobody"
    );
}

#[tokio::test]
async fn a_stack_that_cannot_be_read_at_all_is_a_refusal_rather_than_an_empty_one() {
    let ctx = a_context()
        .over(nowhere())
        .settings(measuring())
        .build()
        .with_filesystem(Arc::new(
            SeedFs::keyed(None).with_facts(facts(900_000_000_000)),
        ))
        .with_occupancy(Walking::holding(a_tree()));
    assert!(space(&ctx, None, &[]).await.is_err());
}

#[tokio::test]
async fn a_stack_with_nowhere_to_read_its_services_files_measures_the_data_alone() {
    // An embedded stack that has not been materialised has no project directory,
    // so there is no directory the services keep their own files in to measure —
    // which is a volume absent from the report rather than one reported as empty.
    let ctx = a_context()
        .over(crate::stack::Source::Embedded(&crate::stack::BUNDLED))
        .settings(measuring())
        .build()
        .with_filesystem(Arc::new(
            SeedFs::keyed(None).with_facts(facts(900_000_000_000)),
        ))
        .with_occupancy(Walking::holding(a_tree()));
    let reckoned = space(&ctx, None, &[]).await;
    assert!(
        reckoned.is_ok_and(|reckoned| reckoned.volumes.len() == 1
            && reckoned
                .consumption
                .iter()
                .all(|line| line.category.heading() != "the services' own files")),
        "one volume, and no line for files there is nowhere to keep"
    );
}

/// What the services keep in their own configuration is measured on a line of its own,
/// apart from the media, on a machine whose guards ask its curators, none of which can be
/// asked what it is waiting for.
#[tokio::test]
async fn the_services_own_files_are_measured_on_a_line_of_their_own() {
    let env = env_without_password("space-services");
    let ctx = crate::test_support::guards::moved(
        a_context()
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                ..measuring()
            })
            .build(),
    );
    let kept = crate::app::targets::project_directory(&ctx.stack, None)
        .map(|project| super::services_config_dir(&project).join("sonarr/sonarr.db"))
        .unwrap_or_default();
    let mut tree = a_tree();
    tree.push(Occupant {
        path: kept,
        bytes: 500,
        identity: Some(Identity { file: 43, links: 1 }),
    });
    let ctx = ctx
        .with_filesystem(Arc::new(
            SeedFs::keyed(None).with_facts(facts(900_000_000_000)),
        ))
        .with_occupancy(Walking::holding(tree));

    let reckoned = space(&ctx, None, &[]).await;

    assert!(
        reckoned.is_ok_and(|reckoned| reckoned
            .consumption
            .iter()
            .any(|line| line.category.heading() == "the services' own files")
            && reckoned.interrupted.is_empty()),
        "a line for the files the services keep, and no import stalled"
    );
}

/// The offer read and then answered by name, as a surface that asks twice does.
async fn answered(
    ctx: &crate::app::Ctx,
) -> Result<crate::space::Reckoning, Box<crate::error::Problem>> {
    let offer = space(ctx, None, &[])
        .await
        .map(|reckoned| reckoned.agreement)
        .ok();
    space(ctx, offer, &[]).await
}

/// Where the engine in these cases says it keeps its images.
const ENGINE_ROOT: &str = "/var/lib/docker";

/// A context on `environment` whose engine keeps its images under [`ENGINE_ROOT`], on a
/// volume of a terabyte with `available` left.
fn pulling_onto(environment: Environment, available: u64) -> crate::app::Ctx {
    a_context()
        .environment(environment)
        .images(Pulled::keeping(Vec::new(), ENGINE_ROOT))
        .build()
        .with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(facts(available))))
}

#[tokio::test]
async fn a_full_engine_store_refuses_the_pull_and_names_where_it_is() {
    let refused = pulled_into(&pulling_onto(Environment::LinuxNative, 500)).await;

    assert!(refused.is_err_and(
        |problem| problem.code == crate::space::HALTED && problem.meaning.contains(ENGINE_ROOT)
    ));
}

#[tokio::test]
async fn the_engine_store_is_measured_where_the_engine_says_it_keeps_its_images() {
    let room = pulled_into(&pulling_onto(Environment::LinuxNative, 900_000_000_000)).await;

    assert!(matches!(
        room,
        Ok(Room::Measured { volume }) if volume.at == ENGINE_ROOT && volume.role == Role::Images
    ));
}

#[tokio::test]
async fn an_engine_inside_a_virtual_machine_is_unverified_and_no_host_disk_is_read_for_it() {
    for environment in [
        Environment::MacOs,
        Environment::LinuxDesktop,
        Environment::Windows,
    ] {
        let room = pulled_into(&pulling_onto(environment, 500)).await;

        assert!(
            matches!(room, Ok(Room::Unverified { .. })),
            "{environment:?}: {room:?}"
        );
    }
}

#[tokio::test]
async fn an_engine_on_another_machine_is_unverified() {
    let ctx = a_context()
        .environment(Environment::LinuxNative)
        .images(Pulled::keeping(Vec::new(), ENGINE_ROOT))
        .settings(Settings {
            docker: crate::ports::docker::Target::at(
                "ssh://media@nas.local",
                crate::ports::docker::Origin::Variable,
            ),
            ..Settings::default()
        })
        .build()
        .with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(facts(500))));

    assert!(matches!(
        pulled_into(&ctx).await,
        Ok(Room::Unverified { .. })
    ));
}

#[tokio::test]
async fn an_engine_that_cannot_say_where_it_keeps_its_images_is_unverified_never_enough() {
    for images in [Pulled::holding(Vec::new()), Pulled::unreachable("refused")] {
        let ctx = a_context()
            .environment(Environment::LinuxNative)
            .images(images)
            .build()
            .with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(facts(500))));

        assert!(matches!(
            pulled_into(&ctx).await,
            Ok(Room::Unverified { .. })
        ));
    }
}

#[tokio::test]
async fn an_engine_store_that_cannot_be_read_is_unverified_never_enough() {
    let ctx = a_context()
        .environment(Environment::LinuxNative)
        .images(Pulled::keeping(Vec::new(), ENGINE_ROOT))
        .build()
        .with_filesystem(Arc::new(SeedFs::keyed(None)));

    assert!(matches!(
        pulled_into(&ctx).await,
        Ok(Room::Unverified { reason }) if reason.contains(ENGINE_ROOT)
    ));
}

#[tokio::test]
async fn a_data_location_the_next_thing_will_not_fit_on_is_critical_and_one_with_room_is_not() {
    assert!(critical(&measuring_a_volume(1_000_000_000)).await);
    assert!(!critical(&measuring_a_volume(900_000_000_000)).await);
    assert!(!critical(&a_context().build()).await);
}

/// The services' own disk explains one that does not start only where too little is left on it.
#[tokio::test]
async fn a_full_services_disk_is_named_as_why_a_service_does_not_start() {
    let said = |free: u64| async move { super::no_room_to_start(&measuring_a_volume(free)).await };

    assert!(
        said(1_000_000_000)
            .await
            .is_some_and(|said| said.starts_with("only "))
    );
    assert_eq!(said(900_000_000_000).await, None);
}
