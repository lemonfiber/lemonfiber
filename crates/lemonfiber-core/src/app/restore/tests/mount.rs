//! What a restore does to where the data location was mounted.

use super::*;

/// Where the data location was mounted is kept over a restore that leaves it where it was, as it
/// names it or once it is re-pointed, and forgotten where the restored settings move it.
#[tokio::test]
async fn a_restore_forgets_the_mount_only_where_it_moves_the_location() {
    for (root, repoint, kept_mount) in [
        ("/srv/media", false, true),
        ("/mnt/elsewhere", true, true),
        ("/mnt/elsewhere", false, false),
    ] {
        let dir = scratch(&format!("restore-mount-{repoint}-{kept_mount}"));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let vault = Arc::new(FakeArchive::holding(CURRENT, SCHEMA));
        let ctx = rooted_at(&dir, root, &vault);
        let mount = Paths::at(&dir, &dir).data_mount();
        assert!(std::fs::write(&mount, "{}").is_ok());

        let said = run(&ctx, &kept(), repoint, &Consent::Standing).await;

        assert!(said.is_ok());
        assert_eq!(mount.exists(), kept_mount, "{root}, re-pointed: {repoint}");
    }
}
