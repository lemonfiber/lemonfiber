use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;

use super::super::{waited, NO_DATA_LOCATION};
use super::{forgotten, kept, point};
use crate::app::Ctx;
use crate::config::paths::Paths;
use crate::config::Settings;
use crate::error::Problem;
use crate::ports::filesystem::{Presence, Volume};
use crate::stack::compose::Action;
use crate::test_support::a_context;
use lemonfiber_fixtures::scratch::Scratch;

const LIBRARY: &str = "/Volumes/Media/library";

/// A machine whose system disk holds every directory but those beneath a mount of its own.
#[derive(Default)]
struct Mounts(Mutex<BTreeMap<PathBuf, Presence>>);

impl Mounts {
    fn mounted(self: &Arc<Self>, point: &str, found: Presence) -> Arc<Self> {
        if let Ok(mut mounts) = self.0.lock() {
            mounts.insert(PathBuf::from(point), found);
        }
        Arc::clone(self)
    }

    fn unmounted(&self, point: &str) {
        if let Ok(mut mounts) = self.0.lock() {
            mounts.remove(Path::new(point));
        }
    }
}

#[async_trait]
impl Volume for Mounts {
    async fn presence(&self, path: &Path) -> Presence {
        self.0
            .lock()
            .ok()
            .and_then(|mounts| {
                let above = path.ancestors().find_map(|one| mounts.get(one));
                above.copied()
            })
            .unwrap_or(Presence::On(1))
    }
}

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
        mounts.mounted("/Volumes", found);
        assert_eq!(at(LIBRARY).await, None, "what is above cannot be told");
        mounts.mounted("/Volumes/Media", found);
        assert_eq!(at(LIBRARY).await, None);
        mounts.mounted("/Volumes/Media", Presence::On(7));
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

    mounts.mounted("/Volumes/Media", Presence::On(8));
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
    bare.mounted("/Volumes/Media", Presence::On(7));
    assert!(starting(&ctx).await.is_ok(), "gained a mount");

    kept(&ctx).await;
    bare.unmounted("/Volumes/Media");
    let mut elsewhere = ctx.clone();
    elsewhere.settings.data_root = Some("/srv/media".into());
    assert!(starting(&elsewhere).await.is_ok(), "another location");
    bare.mounted("/Volumes", Presence::Unknown);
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
