use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::super::{came_up, waited, NO_DATA_LOCATION};
use super::{forgotten, kept, point};
use crate::app::Ctx;
use crate::config::paths::Paths;
use crate::config::Settings;
use crate::error::Problem;
use crate::ports::filesystem::{Presence, Volume};
use crate::stack::compose::Action;
use crate::test_support::a_context;
use lemonfiber_fixtures::mounted::Mounts;
use lemonfiber_fixtures::scratch::Scratch;

const LIBRARY: &str = "/Volumes/Media/library";

/// A machine keeping its library at `location`, over `mounts`.
fn machine(name: &str, location: &str, mounts: &Arc<Mounts>) -> (Scratch, Paths, Ctx) {
    let held = Scratch::named(&format!("mounted-{name}"));
    let paths = Paths::rooted(&held.join("config"), &held.join("data"));
    let ctx = a_context()
        .settings(Settings {
            env_file: Some(paths.env_file()),
            stack_dir: Some(paths.stack()),
            data_root: Some(PathBuf::from(location)),
            ..Settings::default()
        })
        .build()
        .with_volume(Arc::clone(mounts) as Arc<dyn Volume>);
    (held, paths, ctx)
}

async fn starting(ctx: &Ctx) -> Result<(), Box<Problem>> {
    waited(ctx, &Action::Up, 2, Duration::ZERO).await
}

#[tokio::test]
async fn a_mount_point_is_the_highest_directory_on_the_same_volume() {
    let mounts = Arc::new(Mounts::default()).mounted("/Volumes/Media", Presence::On(7));
    let at = |path: &'static str| {
        let mounts = Arc::clone(&mounts);
        async move { point(mounts.as_ref(), Path::new(path)).await }
    };
    assert_eq!(at(LIBRARY).await, Some("/Volumes/Media".into()));
    assert_eq!(at("/srv/media").await, Some("/".into()));

    for found in [Presence::Gone, Presence::Unknown] {
        let _ = mounts.mounted("/Volumes", found);
        assert_eq!(at(LIBRARY).await, None, "what is above cannot be told");
        let _ = mounts.mounted("/Volumes/Media", found);
        assert_eq!(at(LIBRARY).await, None);
        let _ = mounts.mounted("/Volumes/Media", Presence::On(7));
    }
}

/// A drive that left its mount point behind refuses the start, naming both places and both
/// ways out, until it is back or its location is named again.
#[tokio::test]
async fn a_mount_point_left_behind_is_not_the_drive() {
    let mounts = Arc::new(Mounts::default()).mounted("/Volumes/Media", Presence::On(7));
    let (_held, paths, ctx) = machine("left-behind", LIBRARY, &mounts);
    kept(&ctx).await;
    assert!(starting(&ctx).await.is_ok());

    mounts.unmounted("/Volumes/Media");
    let refused = starting(&ctx).await.err();
    assert_eq!(refused.as_ref().map(|one| one.code), Some(NO_DATA_LOCATION));
    let said = refused.map(|one| format!("{one:?}")).unwrap_or_default();
    assert!(said.contains("was on /Volumes/Media"), "{said}");
    assert!(said.contains("is now on /,"), "{said}");
    assert!(
        said.contains(&format!("config set DATA_ROOT {LIBRARY}")),
        "{said}"
    );

    let _ = mounts.mounted("/Volumes/Media", Presence::On(8));
    assert!(
        starting(&ctx).await.is_ok(),
        "another number, the same mount"
    );

    mounts.unmounted("/Volumes/Media");
    forgotten(&paths);
    assert!(starting(&ctx).await.is_ok());
}

/// Nothing is refused that is not sure: nothing kept, another location, a location that was
/// always on the system disk, one that gained a mount, and one whose mount cannot be told.
#[tokio::test]
async fn a_start_is_refused_only_where_the_mount_is_known_to_be_gone() {
    let bare = Arc::new(Mounts::default());
    let (_held, _, ctx) = machine("never-kept", LIBRARY, &bare);
    assert!(starting(&ctx).await.is_ok());
    kept(&ctx).await;
    assert!(starting(&ctx).await.is_ok(), "always on the system disk");
    let _ = bare.mounted("/Volumes/Media", Presence::On(7));
    assert!(starting(&ctx).await.is_ok(), "gained a mount");

    kept(&ctx).await;
    bare.unmounted("/Volumes/Media");
    let mut elsewhere = ctx.clone();
    elsewhere.settings.data_root = Some("/srv/media".into());
    assert!(starting(&elsewhere).await.is_ok(), "another location");
    let _ = bare.mounted("/Volumes", Presence::Unknown);
    assert!(starting(&ctx).await.is_ok(), "cannot be told");
    kept(&ctx).await;
    bare.unmounted("/Volumes");
    assert!(starting(&ctx).await.is_err(), "what was kept stayed");
}

#[tokio::test]
async fn a_machine_with_no_data_location_keeps_nothing() {
    let (_held, paths, mut ctx) = machine("none", LIBRARY, &Arc::new(Mounts::default()));
    ctx.settings.data_root = None;
    kept(&ctx).await;
    assert!(!paths.data_mount().exists());
}

/// A drive that goes while a start runs is said once the start came up, and where it was
/// mounted stays kept, so no later start takes what it left behind for the drive.
#[tokio::test]
async fn a_drive_that_goes_while_a_start_runs_is_said_and_stays_kept() {
    let mounts = Arc::new(Mounts::default()).mounted("/Volumes/Media", Presence::On(7));
    let (_held, paths, ctx) = machine("went", LIBRARY, &mounts);
    assert!(came_up(&ctx).await.is_ok());
    let before = std::fs::read_to_string(paths.data_mount()).ok();
    assert!(before
        .as_ref()
        .is_some_and(|kept| kept.contains("/Volumes/Media")));

    mounts.unmounted("/Volumes/Media");
    let said = came_up(&ctx).await.err();
    assert!(
        said.as_ref().is_some_and(|one| one.code == NO_DATA_LOCATION
            && one
                .summary
                .contains("went away while the stack was starting")),
        "{said:?}"
    );
    kept(&ctx).await;
    assert_eq!(std::fs::read_to_string(paths.data_mount()).ok(), before);
    assert!(
        starting(&ctx).await.is_err(),
        "and the next start is refused"
    );

    let _ = mounts.mounted("/Volumes/Media", Presence::On(8));
    assert!(came_up(&ctx).await.is_ok(), "back on the same mount");
}

#[tokio::test]
async fn a_start_with_no_data_location_has_nothing_to_look_at_again() {
    let (_held, _, mut ctx) = machine("came-up-none", LIBRARY, &Arc::new(Mounts::default()));
    ctx.settings.data_root = None;
    assert!(came_up(&ctx).await.is_ok());
}
