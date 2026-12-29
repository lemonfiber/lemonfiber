use std::path::{Path, PathBuf};

use super::{verdict, ServicesRoomCheck, CHECK};
use crate::doctor::{Category, Check, Verdict};
use crate::instant::Instant;
use crate::ports::filesystem::{FsKind, StorageFacts};
use crate::space::{Role, Volume};

const GIB: u64 = 1024 * 1024 * 1024;

/// A volume of a terabyte mounted at `point`, `free` bytes of it left.
fn volume(role: Role, point: &str, free: u64) -> Volume {
    let facts = StorageFacts {
        kind: FsKind::classify("ext4"),
        removable: false,
        total: 1024 * GIB,
        available: free,
        point: PathBuf::from(point),
    };
    Volume::measured(
        role,
        &Path::new(point).join("files"),
        &facts,
        0,
        Instant::from_seconds(1),
    )
}

/// What the check says of a films' disk with room and the services' own with `free` left.
fn apart(free: u64) -> Verdict {
    verdict(&[
        volume(Role::Data, "/films", 500 * GIB),
        volume(Role::Services, "/", free),
    ])
}

/// **The services' disk is judged by itself**, however much room the films have: low warns,
/// and too little to start again fails.
#[test]
fn a_services_disk_of_its_own_is_judged_by_the_same_floors() {
    assert!(matches!(apart(200 * GIB), Verdict::Pass { note: Some(_) }));
    assert!(matches!(apart(10 * GIB), Verdict::Pass { .. }));

    let low = apart(9 * GIB);
    assert!(
        matches!(&low, Verdict::Warn(said) if said.summary.contains('9')
            && said.meaning.contains("/files")),
        "{low:?}"
    );

    for free in [2 * GIB - 1, 100 * 1024 * 1024, 0] {
        let critical = apart(free);
        assert!(
            matches!(&critical, Verdict::Fail(said) if said.summary.contains("may not come back")
                && said.meaning.contains("until there is room again")),
            "{free}: {critical:?}"
        );
    }
}

/// **One disk is warned about once**, as the films' disk; what keeps a service from starting
/// again is said all the same.
#[test]
fn one_disk_is_warned_about_once_and_still_fails_where_a_service_would_not_come_back() {
    let shared = |free| {
        verdict(&[
            volume(Role::Data, "/", free),
            volume(Role::Services, "/", free),
        ])
    };

    assert!(matches!(shared(9 * GIB), Verdict::Pass { .. }));
    assert!(matches!(shared(GIB), Verdict::Fail(_)));
}

/// A disk that could not be read is not one with room, and services with no files yet have
/// no disk to judge.
#[tokio::test]
async fn what_could_not_be_measured_is_said_rather_than_passed() {
    let mut unread = volume(Role::Services, "/", GIB);
    unread.free = None;
    unread.level = crate::space::Level::Unknown;
    assert!(matches!(verdict(&[unread]), Verdict::Unverified { .. }));
    assert!(matches!(
        verdict(&[volume(Role::Data, "/", GIB)]),
        Verdict::Skipped { .. }
    ));

    let check = ServicesRoomCheck::new(crate::test_support::a_context().build());
    assert_eq!(check.category(), Category::Storage);
    let found = check.run().await;
    assert!(
        matches!(found.as_slice(), [one] if one.check == CHECK),
        "{found:?}"
    );
}
