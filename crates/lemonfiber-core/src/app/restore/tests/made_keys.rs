//! What a restore leaves of the media server keys lemonfiber remembers having made.

use std::sync::Arc;

use super::super::{run, Consent};
use super::{holding_a_device_key, kept};
use crate::app::fixtures::{FakeArchive, CURRENT};
use crate::app::keeping_out::made;
use crate::archive::Fault;
use crate::backup::SCHEMA;

/// Once anything was overwritten the stream guard is owed what it enforces, with every key
/// remembered still; a restore refused before that leaves nothing to hand it.
#[tokio::test]
async fn a_restore_leaves_the_guard_owed_every_key_remembered() {
    for (name, extract, owed) in [
        ("restore-made-keys", Ok(()), true),
        (
            "restore-made-keys-stopped",
            Err(Fault::new("disk full").once_committed()),
            true,
        ),
        (
            "restore-made-keys-refused",
            Err(Fault::new("disk full")),
            false,
        ),
    ] {
        let vault = Arc::new(FakeArchive {
            extract,
            ..FakeArchive::holding(CURRENT, SCHEMA)
        });
        let (ctx, _) = holding_a_device_key(name, "/srv/media", &vault);
        assert!(made::changed(&ctx, |record| record.kept_already(&["old".to_owned()])).is_ok());

        let _ = run(&ctx, &kept(), false, &Consent::Standing).await;

        let record = made::kept(&ctx);
        assert_eq!(record.hashes(), vec!["old"], "{name}");
        assert_eq!(record.owed, owed, "{name}");
    }
}
