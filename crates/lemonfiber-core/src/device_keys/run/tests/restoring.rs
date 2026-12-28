//! The device keys a restore holds revoked in its copy, and what it tells of them once it stands.

use super::super::{restored, revoke, spent};
use super::{a_machine, config, journaled, kept, registered};
use crate::device_keys::Kept;
use crate::journal::Kind;

#[tokio::test]
async fn a_restore_revokes_every_device_key_and_says_why() {
    let (ctx, _) = a_machine("restored");
    registered(&ctx, "pixel").await;
    let today = config(&ctx).join(crate::device_keys::FILE);
    let copy = config(&ctx).join("copy.json");
    let gone = spent(&today, &copy, ctx.stamp()).unwrap_or_default();
    assert!(
        kept(&ctx).active("pixel").is_some(),
        "only the copy is written"
    );
    let copied: Kept = crate::settings::kept::read(&copy).unwrap_or_default();
    assert!(copied.keys.len() == 1 && copied.active("pixel").is_none());
    assert_eq!(gone.len(), 1);

    assert!(restored(&ctx, &gone).await.is_ok());

    assert!(journaled(&ctx).contains(&Kind::DeviceKeyRevoked {
        name: "pixel".to_owned()
    }));
    assert!(crate::app::outbox::load(&ctx)
        .history()
        .into_iter()
        .any(|alert| alert.meaning.contains("backup was restored")));
}

/// A device key of the backup that this machine has no record of stands no more than one it
/// has, one revoked before the restore is not told of again, and no record is made of none.
#[tokio::test]
async fn a_copy_holds_every_device_key_of_the_backup_revoked() {
    let (ctx, _) = a_machine("spent");
    registered(&ctx, "pixel").await;
    let today = config(&ctx).join(crate::device_keys::FILE);
    let copy = config(&ctx).join("copy.json");
    let mut held = kept(&ctx);
    let mut unknown = held.clone().keys;
    for record in &mut unknown {
        record.name = "older".to_owned();
        record.fingerprint = "cd".repeat(32);
    }
    held.keys.extend(unknown);
    assert!(crate::settings::kept::written(&copy, &held).is_ok());
    assert!(revoke(&ctx, "pixel").await.is_ok());

    let gone = spent(&today, &copy, ctx.stamp()).unwrap_or_default();

    let names: Vec<&str> = gone.iter().map(|record| record.name.as_str()).collect();
    assert_eq!(names, ["older"]);
    let copied: Kept = crate::settings::kept::read(&copy).unwrap_or_default();
    assert!(copied
        .keys
        .iter()
        .all(crate::device_keys::Record::is_revoked));
    let nothing = config(&ctx).join("nothing");
    let gone = spent(&nothing, &nothing, ctx.stamp());
    assert!(gone.is_ok_and(|gone| gone.is_empty()));
    assert!(!nothing.exists());
}
