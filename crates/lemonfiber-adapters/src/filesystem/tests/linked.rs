//! Nothing outside a directory is read or written through what Windows makes as a link.

use std::os::windows::fs::{symlink_dir, symlink_file};
use std::path::{Path, PathBuf};

use lemonfiber_ports::filesystem::{Confined, Readable};

use super::super::{Beneath, Disk, FileSystem as _};
use super::confined;

/// A junction at `at`, which leads to the directory `to`.
fn junction(to: &Path, at: &Path) -> bool {
    std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([at, to])
        .stdout(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[tokio::test]
async fn nothing_outside_the_directory_is_read_or_written_through_a_link() {
    let (dir, owned, secret) = confined();
    assert!(symlink_file(&secret, owned.join("file.ini")).is_ok());
    assert!(symlink_dir(&*dir, owned.join("linked")).is_ok());
    assert!(junction(&dir, &owned.join("joined")));

    let out: [PathBuf; 5] = [
        secret.clone(),
        owned.join("..").join("..").join("secret"),
        owned.join("file.ini"),
        owned.join("linked").join("secret"),
        owned.join("joined").join("secret"),
    ];
    for path in &out {
        assert!(path.exists(), "{path:?} leads nowhere");
        assert_eq!(
            Disk.read_beneath(path, &owned).await,
            Beneath::Escaped,
            "{path:?}"
        );
        assert_eq!(
            Confined::read(&Disk, path, &owned),
            Beneath::Escaped,
            "{path:?}"
        );
        assert!(Disk.bytes(path, &owned).is_err(), "{path:?}");
        assert!(Disk.overwrite(path, &owned, b"ours").is_err(), "{path:?}");
        assert!(
            Disk.written(path, &owned, b"ours", Readable::Shared)
                .is_err(),
            "{path:?}"
        );
    }
    for folder in ["linked", "joined"] {
        let at = owned.join(folder).join("new");
        assert!(Disk.make_beneath(&at, &owned).await.is_err(), "{at:?}");
        assert!(
            Disk.put_in_empty(&at, &owned, "a line").await.is_err(),
            "{at:?}"
        );
        assert!(!at.exists(), "{at:?}");
    }
    assert_eq!(
        std::fs::read_to_string(&secret).ok().as_deref(),
        Some("the host's own")
    );
}
