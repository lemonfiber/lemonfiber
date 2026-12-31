//! What a restore does to where the data location was mounted.

use super::*;

/// Where the data location was mounted is kept over a restore that leaves it where it was, as it
/// names it or once it is re-pointed, and over one refused for naming it elsewhere.
#[tokio::test]
async fn a_restore_that_leaves_the_location_where_it_was_keeps_its_mount() {
    for (root, repoint, lands) in [
        ("/srv/media", false, true),
        ("/mnt/elsewhere", true, true),
        ("/mnt/elsewhere", false, false),
    ] {
        let dir = scratch(&format!("restore-mount-{repoint}-{lands}"));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
        let ctx = rooted_at(&dir, root, &vault);
        let mount = Paths::at(&dir, &dir).data_mount();
        assert!(std::fs::write(&mount, "{}").is_ok());

        let said = run(&ctx, &kept(), repoint, &Consent::Standing).await;

        assert_eq!(said.is_ok(), lands, "{root}, re-pointed: {repoint}");
        assert!(mount.exists(), "{root}, re-pointed: {repoint}");
    }
}

/// A restore re-pointed at this machine's own location while the drive is unplugged and its
/// folder is left behind keeps where the drive was, so the next start is refused.
#[tokio::test]
async fn a_restore_repointed_over_a_folder_left_behind_still_refuses_the_next_start() {
    use crate::app::engine::grounded::{mounted, once};
    use crate::ports::filesystem::Presence;
    use lemonfiber_fixtures::mounted::Mounts;

    let dir = scratch("restore-left-behind");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());
    let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
    let mounts = Arc::new(Mounts::default()).mounted("/Volumes/Media", Presence::On(9));
    let mut ctx = rooted_at(&dir, "/Volumes/Media/library", &vault).with_volume(mounts.clone());
    let paths = Paths::at(&dir, &dir);
    ctx.settings.env_file = Some(paths.env_file());
    ctx.settings.stack_dir = Some(paths.stack());
    mounted::kept(&ctx).await;
    assert!(paths.data_mount().exists());
    mounts.unmounted("/Volumes/Media");

    let said = run(&ctx, &kept(), true, &Consent::Standing).await;

    let now = said
        .ok()
        .and_then(|said| said.done?.relocated)
        .map(|moved| moved.now);
    assert_eq!(now.as_deref(), Some("/Volumes/Media/library"));
    assert!(paths.data_mount().exists());
    assert!(once(&ctx).await.is_err(), "the folder is not the drive");
}
