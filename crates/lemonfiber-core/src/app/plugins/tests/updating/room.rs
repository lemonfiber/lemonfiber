//! The room a service needs to start, asked for before an update or its undo stops anything.

use std::path::PathBuf;
use std::sync::Arc;

use super::super::{counted, next, on, refused, source, updating};
use super::keeping::{held, kept, machine, EARLIER, NEWER};
use super::undoing::{describing, last, moved, why};
use crate::app::putting_back::undo;
use crate::app::Ctx;
use crate::error::codes::space::NO_ROOM_TO_START;
use crate::ports::filesystem::{FsKind, StorageFacts};
use crate::test_support::SeedFs;

/// The bytes in one MiB.
const MIB: u64 = 1024 * 1024;

/// `ctx` whose one disk has `free` bytes left.
fn with_free(ctx: Ctx, free: u64) -> Ctx {
    ctx.with_filesystem(Arc::new(SeedFs::keyed(None).with_facts(StorageFacts {
        point: PathBuf::from("/"),
        kind: FsKind::classify("ext4"),
        removable: false,
        available: free,
        total: 8192 * MIB,
    })))
}

/// The next version, which needs 2048 MiB to start.
fn needing() -> String {
    next().replace(
        "takes_data  = true\n",
        "takes_data  = true\nneeds_free_mib = 2048\n",
    )
}

/// **An update whose version would not start on what is left is refused before anything
/// stops**, the copy it keeps first counting as used.
#[tokio::test]
async fn an_update_without_the_room_to_come_on_is_refused_with_nothing_touched() {
    let ctx = with_free(machine("room-update").await, 2048 * MIB);
    let coming = source("room-update-next", &needing());

    let (code, said) = refused(updating(&ctx, &coming).await);

    assert_eq!(code, NO_ROOM_TO_START.to_string(), "{said}");
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert!(kept(&ctx).is_empty());

    let roomy = with_free(ctx, 2100 * MIB);
    assert_eq!(counted(updating(&roomy, &coming).await), Some(1));
    assert_eq!(held(&roomy).as_deref(), Some(NEWER));
}

/// **An undo counts the data that comes back beside the data that goes**, since both lie there
/// until the one takes the other's place.
#[tokio::test]
async fn an_undo_is_judged_by_both_copies_it_holds_at_once() {
    let ctx = moved("room-undo").await;
    describing(&ctx, |aside| {
        if let Some(serde_json::Value::Object(placed)) = aside.pointer_mut("/was/services/0") {
            placed.insert("needs_free_mib".to_owned(), serde_json::json!(2048));
        }
        if let Some(weighs) = aside.pointer_mut("/weighs") {
            *weighs = serde_json::json!({ "komga": 100 * MIB });
        }
    });
    let ctx = with_free(ctx, 2100 * MIB);

    let refused = undo(&ctx, last(&ctx)).await.err();

    assert_eq!(
        refused.as_ref().map(|one| one.code),
        Some(NO_ROOM_TO_START),
        "{}",
        why(refused)
    );
    assert_eq!(held(&ctx).as_deref(), Some(NEWER));

    let ctx = with_free(ctx, 2200 * MIB);
    let undone = undo(&ctx, last(&ctx)).await;
    assert!(undone.is_ok(), "{}", why(undone.err()));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
}
