use super::{cut_off, CHECK};
use crate::accesses::Accesses;
use crate::app::Ctx;
use crate::config::paths::ACCESSES;
use crate::doctor::open_accounts::tests::{machine, said};
use crate::instant::Instant;
use crate::test_support::media;

/// A removal begun of each of `ids` on record in `ctx`.
fn begun(ctx: &Ctx, ids: &[&str]) {
    let mut held = Accesses::default();
    for id in ids {
        let access = held.accounts.entry((*id).to_owned()).or_default();
        access.name = format!("somebody-{id}");
        access.removing = Some(Instant::EPOCH);
    }
    crate::app::record::keep_beside(ctx, ACCESSES, &held);
}

/// What the check says, beside the one on what a reset left.
async fn found(ctx: &Ctx) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for check in cut_off(ctx) {
        found.extend(said(&check.run().await));
    }
    found.retain(|(name, _)| name.starts_with(CHECK));
    found
}

/// Somebody the media server holds no more is named with the command that finishes it, and one it
/// still holds is not.
#[tokio::test]
async fn an_unfinished_removal_is_named_with_what_finishes_it() {
    let ctx = machine("halved", Some(&[media::member("1", "somebody-1", true)]));
    begun(&ctx, &["1", "2"]);

    let found = found(&ctx).await;

    assert!(
        matches!(found.as_slice(), [(check, words)] if check == "services.half-removed.2"
            && words.contains("REMOVE-8")
            && words.contains("lemonfiber remove somebody-2")),
        "{found:?}"
    );
}

/// Nobody is named where none was begun, or whoever it was begun of is still in the household.
#[tokio::test]
async fn nobody_is_named_whose_removal_is_not_halfway() {
    let accounts = [media::member("1", "somebody-1", true)];
    for (tag, ids) in [("halved-none", None), ("halved-here", Some(["1"]))] {
        let ctx = machine(tag, Some(&accounts));
        if let Some(ids) = ids {
            begun(&ctx, &ids);
        }

        assert_eq!(
            found(&ctx).await,
            [(CHECK.to_owned(), "pass".to_owned())],
            "{tag}"
        );
    }
}

/// Where the record or the media server cannot be read, or there is none to ask, it is not known.
#[tokio::test]
async fn what_cannot_be_read_leaves_a_removal_not_known() {
    let unread = machine("halved-unread", None);
    let env = unread.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(env.with_file_name(ACCESSES), "not a record").is_ok());
    let silent = machine("halved-silent", None);
    begun(&silent, &["1"]);
    let mut without = machine("halved-serverless", None);
    begun(&without, &["1"]);
    without.stack = crate::test_support::nowhere();

    for ctx in [unread, silent, without] {
        let found = found(&ctx).await;
        assert!(
            matches!(found.as_slice(), [(check, words)] if check == CHECK
                && words.starts_with("unknown")),
            "{found:?}"
        );
    }
}
