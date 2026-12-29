//! What a run goes by once it removed its own settings.

use std::path::Path;

use super::*;

/// The settings a run removed itself are not ones that went missing under it.
#[tokio::test]
async fn a_run_that_removed_its_settings_goes_on_as_one_nobody_set_up() {
    let held = lemonfiber_fixtures::scratch::Scratch::named("uninstall-unset");
    let paths = crate::config::paths::Paths::rooted(&held.join("config"), &held.join("data"));
    assert!(std::fs::create_dir_all(paths.config_dir()).is_ok());
    assert!(std::fs::write(paths.env_file(), "").is_ok());
    let ctx = crate::test_support::a_context()
        .build()
        .surrounded_by(crate::config::Surroundings {
            paths: Some(paths.clone()),
            ..crate::config::Surroundings::default()
        });
    assert!(std::fs::remove_dir_all(paths.config_dir()).is_ok());
    assert!(ctx.as_it_stands(false).await.is_err());

    assert!(confirmed(&ctx, Tier::Stop).await.is_some());

    assert!(ctx.as_it_stands(false).await.is_ok());
}

/// Jobs that cannot be read are no reason to stay: the list says it is short, and the removal
/// goes on and names them with how to see which there are.
#[tokio::test]
async fn jobs_that_cannot_be_read_are_said_before_and_after_and_hold_nothing_up() {
    let manager =
        lemonfiber_fixtures::hosting::Hosting::with(crate::ports::hosting::Manager::Systemd);
    manager.hide("it is locked");
    let ctx = a_machine().with_hosting(manager as Arc<dyn crate::ports::Host>);

    let manifest = read(&ctx, Tier::Configuration).await;
    assert!(manifest.is_some_and(|manifest| manifest
        .confidence
        .unread
        .iter()
        .any(|why| why.contains("it is locked"))));

    let removal = confirmed(&ctx, Tier::Configuration).await;
    let left = removal.as_ref().map(left).unwrap_or_default();
    assert!(
        left.iter()
            .any(|one| one.by_hand == "lemonfiber hosting" && one.why.contains("it is locked")),
        "{removal:?}"
    );
}

/// A job this installation put on the machine comes off it once its settings go.
#[tokio::test]
async fn a_job_of_this_installation_comes_off_with_its_settings() {
    let manager =
        lemonfiber_fixtures::hosting::Hosting::with(crate::ports::hosting::Manager::Systemd);
    let mut held = lemonfiber_fixtures::hosting::Hosting::installed(
        "upkeep",
        crate::ports::hosting::Standing::Running,
    );
    held.output = Some(layout().hosted().join("upkeep.log"));
    manager.hold("upkeep", held);
    let ctx = a_machine().with_hosting(manager.clone() as Arc<dyn crate::ports::Host>);

    let removal = confirmed(&ctx, Tier::Configuration).await;

    assert!(removal.is_some());
    assert_eq!(manager.withdrawn(), ["upkeep"]);
}

/// Where the file that has a media folder watched is, in the folder `media`.
fn resting(media: &str) -> PathBuf {
    PathBuf::from(ROOT)
        .join("media")
        .join(media)
        .join(".lemonfiber")
}

/// A machine whose media folders hold `files`, taking everything away through `eraser`.
fn a_house(files: SeedFs, eraser: &Arc<Erasing>) -> Ctx {
    a_machine()
        .with_filesystem(Arc::new(files))
        .with_eraser(Arc::clone(eraser) as Arc<dyn Eraser>)
}

/// The files lemonfiber put in empty media folders are named among what goes with the
/// configuration and go with it; one that holds anything else is neither named nor touched,
/// and no other tier names one.
#[tokio::test]
async fn the_files_in_media_folders_go_with_the_settings_where_they_are_unchanged() {
    let words = crate::seed::resting::words();
    let held = || {
        SeedFs::keyed(None)
            .holding(resting("movies"), &[words])
            .holding(resting("tv"), &["my own notes"])
    };
    let eraser = Erasing::willing();
    let ctx = a_house(held(), &eraser);

    let manifest = read(&ctx, Tier::Configuration).await;
    let files = manifest
        .as_ref()
        .map(|manifest| named(manifest, ".lemonfiber"))
        .unwrap_or_default();
    assert!(
        matches!(files.as_slice(), [one] if one.goes() && Path::new(&one.name) == resting("movies")),
        "{files:?}"
    );
    assert!(confirmed(&ctx, Tier::Configuration).await.is_some());
    let asked = eraser.asked();
    assert!(asked.contains(&resting("movies")), "{asked:?}");
    assert!(!asked.contains(&resting("tv")), "{asked:?}");

    let stopped = read(&ctx, Tier::Stop).await;
    assert!(stopped.is_some_and(|manifest| named(&manifest, ".lemonfiber").is_empty()));
}

/// A file somebody wrote in after the list was read stays, and is said to have stayed.
#[tokio::test]
async fn a_file_changed_after_it_was_listed_is_left_and_named() {
    let words = crate::seed::resting::words();
    let files = SeedFs::keyed(None).holding(resting("movies"), &[words, "my own notes"]);
    let eraser = Erasing::willing();
    let ctx = a_house(files, &eraser);

    let asked = Removing::surveying(Tier::Configuration).confirmed(true);
    let removal = answer(&ctx, asked).await.map(|answered| answered.removal);

    let left = removal.as_ref().map(left).unwrap_or_default();
    assert!(
        left.iter()
            .any(|one| Path::new(&one.name) == resting("movies") && one.why.contains("no longer")),
        "{removal:?}"
    );
    assert!(!eraser.asked().contains(&resting("movies")));
}

/// Where only the backups are left, lemonfiber's own two directories are taken without being
/// named as gone, the backups stay, and none is made of nothing.
#[tokio::test]
async fn a_removal_with_only_the_backups_left_names_nothing_as_gone() {
    let held = Scratch::named("only-backups");
    let paths = Paths::rooted(&held.join("config"), &held.join("data"));
    let backups = paths.backups();
    assert!(std::fs::create_dir_all(&backups).is_ok());
    assert!(std::fs::write(backups.join("lemonfiber-full-1.tar.gz"), "an archive").is_ok());
    let vault = Arc::new(crate::app::fixtures::FakeArchive::roomy());
    let eraser = Erasing::willing();
    let mut ctx = running(Lifecycle::Exited, Health::None)
        .with_eraser(Arc::clone(&eraser) as Arc<dyn Eraser>)
        .with_archives(crate::archive::Archiving {
            paths: paths.clone(),
            vault: Arc::clone(&vault) as Arc<dyn crate::archive::Vault>,
        });
    ctx.seams.engine = Arc::new(Reporting::holding(&[], Lifecycle::Exited, Health::None));

    let removal = confirmed(&ctx, Tier::Configuration).await;

    assert!(
        matches!(&removal, Some(Removal::Complete { gone, backups: Some(left), .. })
            if gone.is_empty() && left.archives == 1),
        "{removal:?}"
    );
    assert!(vault.writes().is_empty(), "a backup was made of nothing");
    let asked = eraser.asked();
    assert!(
        asked.contains(&paths.config_dir().to_path_buf()),
        "{asked:?}"
    );
    assert!(
        eraser
            .left_standing()
            .iter()
            .any(|(tree, left)| tree == paths.data_dir() && left.contains(&backups)),
        "{asked:?}"
    );
}
