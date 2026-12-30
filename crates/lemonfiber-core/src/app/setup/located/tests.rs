use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicUsize;

use super::located;
use crate::ports::filesystem::StorageFacts;
use lemonfiber_fixtures::probing::{Probing, AMPLE, CAPACITY};

/// A machine whose every path is on the disk mounted at `point`, the first `missing` of
/// those asked for not being there.
fn on(point: &str, missing: usize) -> Probing {
    let linking = Probing::linking();
    Probing {
        missing_leaves: AtomicUsize::new(missing),
        facts: StorageFacts {
            point: PathBuf::from(point),
            available: AMPLE,
            total: CAPACITY,
            ..linking.facts
        },
        ..linking
    }
}

/// What setup says of `/Volumes/Media/library` on `machine`.
async fn said(machine: &Probing) -> String {
    let disk = located(machine, Path::new("/Volumes/Media/library")).await;
    disk.said()
}

#[tokio::test]
async fn a_location_on_a_disk_of_its_own_is_said_with_where_that_is_and_what_is_free() {
    assert_eq!(
        said(&on("/Volumes/Media", 0)).await,
        "/Volumes/Media/library is on the disk mounted at /Volumes/Media, with 500.0 GiB free."
    );
}

/// A drive that is not there leaves its location on the system disk, whether its mount point
/// stayed behind or went with it.
#[tokio::test]
async fn a_location_on_the_system_disk_is_said_to_be_there() {
    for missing in [0, 2] {
        assert_eq!(
            said(&on("/", missing)).await,
            "/Volumes/Media/library is on the system disk, the one this computer runs from (/), \
             with 500.0 GiB free."
        );
    }
}

#[tokio::test]
async fn a_disk_that_cannot_be_read_is_said_to_be_that_and_never_full() {
    for unread in [Probing::linking(), on("/", usize::MAX)] {
        let disk = located(&unread, Path::new("/Volumes/Media/library")).await;
        assert_eq!(disk.available, None);
        assert!(!disk.system, "{disk:?}");
        assert_eq!(
            disk.said(),
            "The disk /Volumes/Media/library is on could not be read."
        );
    }
}
