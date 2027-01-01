//! What was held against the version an undo takes off, while the one coming back answers.

use lemonfiber_fixtures::support::a_password;

use super::{house, installed, keeping_out, recorded};
use crate::app::plugins::conformance::{against, held, laid_again, witness};
use crate::app::staying::Staying;
use crate::app::targets::{hosted, last_refused, refused_now};
use crate::test_support::media;

/// The version coming back is asked who is in its data whatever the one undone answered outside
/// its contract. Where that one comes on again, what was held against it is held again, and
/// nothing the other gave cause for.
#[tokio::test(start_paused = true)]
async fn an_answer_kept_against_the_version_undone_keeps_the_one_coming_back_from_nothing() {
    let (ctx, http) = house("closed-answering", true);
    assert!(recorded(&ctx, &a_password()));
    let plugin = installed(&ctx).map(|one| one.plugin).unwrap_or_default();
    let manifest = ctx.stack.manifest();
    let manifest = manifest.unwrap_or_else(|why| unreachable!("{why}"));
    let setting = hosted(&ctx, &manifest).map(|server| server.setting);
    let setting = setting.unwrap_or_default();
    let newer = witness(&ctx, &plugin, "identity.source", None);
    newer.nonconforming("household", "the newer one");
    let before = held(&ctx).unwrap_or_default();
    let staying = Staying {
        now: Some(vec![media::member("a7f3", "Ada", true)]),
        removed: vec!["b8e4".to_owned()],
    };

    let Some((came, out)) = keeping_out(&ctx, &staying).await else {
        unreachable!("the media server is installed");
    };

    assert_eq!(came, Ok(()));
    let withdrawn = media::asked_about(&http.requests(), "withdraw");
    assert_eq!(withdrawn, ["b8e4"]);
    assert_eq!(against(&ctx, &plugin, "identity.source"), None);

    let older = witness(&ctx, &plugin, "media.serve", Some(&setting));
    older.nonconforming("playing", "the older one");
    refused_now(&ctx, &setting);
    assert!(last_refused(&ctx, &setting));
    let Some(lifted) = out.lifted else {
        unreachable!("the version coming back was asked");
    };
    laid_again(&ctx, lifted);

    assert_eq!(before.len(), 1);
    assert_eq!(held(&ctx).ok(), Some(before));
    assert!(!last_refused(&ctx, &setting));
}
