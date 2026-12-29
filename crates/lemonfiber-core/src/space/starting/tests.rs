use std::path::PathBuf;
use std::sync::Arc;

use super::{once_stopped, to_come_on, to_start_again, Writes, MIB};
use crate::app::Ctx;
use crate::error::codes::space::NO_ROOM_TO_START;
use crate::ports::filesystem::{FsKind, StorageFacts};
use crate::test_support::{
    a_placed, an_installed, beside_contracted_requests, SeedFs, CONTRACTED_REQUESTS,
};

/// A machine whose one disk has `free` bytes left, running a service that says it needs
/// `needs` MiB to start, where it says anything.
fn machine(name: &str, needs: Option<u32>, (free, total): (u64, u64)) -> Ctx {
    let http = lemonfiber_fixtures::http::Fake::by_path(Vec::new());
    let ctx = beside_contracted_requests(name, true, http);
    let mut placed = a_placed(CONTRACTED_REQUESTS, &["request.intake"], Some(8080));
    placed.needs_free_mib = needs;
    let mut register = crate::plugin::Register::empty();
    let _ = register.record(an_installed("intake", vec![placed]));
    if let Some(kept) = crate::app::plugins::kept_at(&ctx) {
        let _ = std::fs::write(kept, register.to_json().unwrap_or_default());
    }
    ctx.with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(StorageFacts {
        point: PathBuf::from("/"),
        kind: FsKind::classify("ext4"),
        removable: false,
        available: free,
        total,
    })))
}

/// The service each case asks about.
fn asked() -> Vec<String> {
    vec![CONTRACTED_REQUESTS.to_owned()]
}

/// **A service with a byte too little is not stopped**, and one with exactly enough is, the
/// refusal naming the service, what it needs and what is free.
#[tokio::test]
async fn a_service_that_would_not_start_again_is_not_stopped() {
    let enough = machine("room-enough", Some(2048), (2048 * MIB, 4096 * MIB));
    assert!(to_start_again(&enough, &asked(), &[]).await.is_ok());
    assert_eq!(once_stopped(&enough, &asked()).await, None);

    let short = machine("room-short", Some(2048), (2048 * MIB - 1, 4096 * MIB));
    let refused = to_start_again(&short, &asked(), &[]).await.err();
    assert!(
        refused
            .as_ref()
            .is_some_and(|refused| refused.code == NO_ROOM_TO_START
                && refused.summary.contains(CONTRACTED_REQUESTS)
                && refused.summary.starts_with("Nothing was stopped")),
        "{refused:?}"
    );
    assert!(once_stopped(&short, &asked())
        .await
        .is_some_and(|said| said.contains("does not start again until there is room")));
}

/// **What the act writes there first counts**: room for the service alone is not enough.
#[tokio::test]
async fn what_an_act_writes_on_the_same_disk_counts_as_used() {
    let ctx = machine("room-writes", Some(2048), (2100 * MIB, 4096 * MIB));
    let writes = |bytes| Writes {
        at: PathBuf::from("/backups"),
        bytes,
    };

    assert!(to_start_again(&ctx, &asked(), &[writes(52 * MIB)])
        .await
        .is_ok());
    assert!(
        to_start_again(&ctx, &asked(), &[writes(52 * MIB), writes(MIB)])
            .await
            .is_err()
    );
}

/// A service that says nothing of room, one that is not asked about, and a disk that cannot
/// be read refuse nothing.
#[tokio::test]
async fn nothing_is_refused_without_a_need_and_a_reading() {
    let silent = machine("room-silent", None, (0, 4096 * MIB));
    assert!(to_start_again(&silent, &asked(), &[]).await.is_ok());

    let short = machine("room-other", Some(2048), (0, 4096 * MIB));
    assert!(to_start_again(&short, &["another".to_owned()], &[])
        .await
        .is_ok());

    let unread = machine("room-unread", Some(2048), (0, 0));
    assert!(to_start_again(&unread, &asked(), &[]).await.is_ok());
}

/// **What a version coming on needs is what that version says**, whatever the installed one
/// says of it.
#[tokio::test]
async fn a_version_that_comes_on_is_judged_by_what_it_needs_itself() {
    let ctx = machine("room-coming", None, (2047 * MIB, 4096 * MIB));
    let coming = |needs| {
        let mut placed = a_placed(CONTRACTED_REQUESTS, &[], Some(8080));
        placed.needs_free_mib = needs;
        an_installed("intake", vec![placed])
    };

    assert!(to_come_on(&ctx, &coming(Some(2047)), &[]).await.is_ok());
    assert!(to_come_on(&ctx, &coming(Some(2048)), &[]).await.is_err());
    assert!(to_come_on(&ctx, &coming(None), &[]).await.is_ok());
}
