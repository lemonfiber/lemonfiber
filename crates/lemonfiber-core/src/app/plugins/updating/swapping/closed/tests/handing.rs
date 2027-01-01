//! The administrator's credential, handed to the media server's adapter wherever a version of its
//! plugin is put on or back on.

use lemonfiber_fixtures::passwords::{a_password, another_password};

use lemonfiber_contract::adapter::UPSTREAM_FILE;

use super::{house, installed, recorded};
use crate::app::plugins::updating::restored;
use crate::app::targets::handed_again;
use crate::instant::Instant;
use crate::test_support::media;

/// The adapter of the media server is given the administrator's credential again wherever a
/// version is put on or back on, since no copy of its directory holds one: the one held now,
/// where it was replaced since. Where the store, the stack or the file is in the way, that is
/// said.
#[tokio::test(start_paused = true)]
async fn a_version_put_on_is_given_the_administrators_credential_again() {
    let (mut ctx, _) = house("closed-handed", true);
    ctx.settings.data_root = Some("/srv/media".into());
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let at = crate::plugin::configuration(&stack, media::ADAPTER).join(UPSTREAM_FILE);
    let was = installed(&ctx).unwrap_or_else(|| unreachable!("the media server is installed"));
    let manifest = ctx.stack.manifest();
    let manifest = manifest.unwrap_or_else(|why| unreachable!("{why}"));
    let handed = || std::fs::read_to_string(&at).is_ok_and(|text| text.contains(&a_password()));
    assert!(recorded(&ctx, &a_password()));
    assert!(std::fs::remove_file(&at).is_ok());

    assert_eq!(handed_again(&ctx, &manifest, &was), Ok(()));
    assert!(handed());

    assert!(recorded(&ctx, &another_password()));
    assert!(std::fs::remove_file(&at).is_ok());
    let stamp = Instant::from_seconds(1);
    let _ = restored(&ctx, (&was, &was, &[]), &stack, stamp).await;
    assert!(std::fs::read_to_string(&at).is_ok_and(|text| text.contains(&another_password())));
    assert!(!handed());

    let mut unread = ctx.clone();
    unread.stack = crate::test_support::nowhere();
    assert!(
        !restored(&unread, (&was, &was, &[]), &stack, stamp)
            .await
            .placed
    );

    assert!(std::fs::remove_file(&at).is_ok());
    assert!(std::fs::create_dir_all(at.join("in-the-way")).is_ok());
    let unwritten = super::super::super::handed(&ctx, (&manifest, &was, &stack));
    assert!(unwritten.is_err());
    assert!(std::fs::remove_dir_all(&at).is_ok());

    let secrets = crate::settings::secrets_at(&ctx).unwrap_or_default();
    assert!(std::fs::remove_file(&secrets).is_ok());
    assert!(std::fs::create_dir(&secrets).is_ok());
    assert!(handed_again(&ctx, &manifest, &was).is_err());
    assert!(
        !restored(&ctx, (&was, &was, &[]), &stack, stamp)
            .await
            .placed
    );
    assert!(!at.exists());
}
