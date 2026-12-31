//! A settled setting or secret holds the stack while it changes anything, and reading what a
//! change would come to waits for nobody.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::remembering::Remembering;
use tokio::time::Instant;

use crate::app::engine::{claimed, released, LOCKFILE};
use crate::app::{Ctx, Entered, Settling};
use crate::ports::FileSystem;
use crate::settings::run::settings;
use crate::test_support::{a_context, env_without_password};

/// How long the operation in the way takes.
const TAKES: Duration = Duration::from_secs(30);

/// A stack nothing holds, and where a claim on it stands.
fn stack(named: &str) -> (Arc<Remembering>, Ctx) {
    let files = Arc::new(Remembering::default());
    let ctx = a_context()
        .settings(crate::config::Settings {
            env_file: Some(env_without_password(named).to_path_buf()),
            ..crate::config::Settings::default()
        })
        .filesystem(Arc::clone(&files) as Arc<dyn FileSystem>)
        .build();
    (files, ctx)
}

/// How long `asked` took behind a backup that holds the stack for [`TAKES`].
async fn behind_a_backup(ctx: &Ctx, asked: &Settling) -> Duration {
    let backup = claimed(ctx, "backup").await;
    let backup = backup.unwrap_or_else(|why| unreachable!("nothing holds it: {why:?}"));
    let began = Instant::now();
    let ((), took) = tokio::join!(
        async {
            tokio::time::sleep(TAKES).await;
            released(backup).await;
        },
        async {
            let _ = settings(ctx, asked).await;
            began.elapsed()
        }
    );
    took
}

/// Setting `comics:mode`, having `agreed` to an offer or not.
fn setting(agreed: Option<&str>) -> Settling {
    Settling::Set {
        values: std::iter::once(("comics:mode".to_owned(), "fast".to_owned())).collect(),
        agreement: agreed.map(str::to_owned),
    }
}

#[tokio::test(start_paused = true)]
async fn a_change_that_was_agreed_to_and_a_secret_wait_for_the_stack_and_give_it_back() {
    let secret = Settling::Secret {
        secret: "comics:token".to_owned(),
        value: Entered::new("made-up".to_owned()),
    };
    for (named, asked) in [
        ("settings-hold-set", setting(Some("an offer"))),
        ("settings-hold-secret", secret),
    ] {
        let (files, ctx) = stack(named);

        assert!(behind_a_backup(&ctx, &asked).await >= TAKES, "{named}");

        let env = ctx.settings.env_file.clone().unwrap_or_default();
        assert_eq!(files.at(&env.with_file_name(LOCKFILE)), None, "{named}");
    }
}

#[tokio::test(start_paused = true)]
async fn reading_the_settings_or_what_a_change_would_do_waits_for_nobody() {
    for (named, asked) in [
        ("settings-read", Settling::Read),
        ("settings-offered", setting(None)),
    ] {
        let (_, ctx) = stack(named);

        assert_eq!(
            behind_a_backup(&ctx, &asked).await,
            Duration::ZERO,
            "{named}"
        );
    }
}
