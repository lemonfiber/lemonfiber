use super::{OwedRightCheck, CHECK};
use crate::accesses::Accesses;
use crate::app::Ctx;
use crate::config::paths::ACCESSES;
use crate::doctor::open_accounts::tests::{machine, said};
use crate::doctor::Check as _;
use crate::instant::Instant;
use crate::ports::service::Member;
use crate::test_support::media;

/// Account `id`, which administers the media server where `administers`.
fn account(id: &str, administers: bool) -> Member {
    let mut member = media::member(id, &format!("somebody-{id}"), true);
    member.access.administrator = administers;
    member
}

/// Each of `ids` put on record in `ctx` as owed the right.
fn owing(ctx: &Ctx, ids: &[&str]) {
    let mut held = Accesses::default();
    for id in ids {
        held.accounts.entry((*id).to_owned()).or_default().owed = Some(Instant::EPOCH);
    }
    crate::app::record::keep_beside(ctx, ACCESSES, &held);
}

async fn found(ctx: &Ctx) -> Vec<(String, String)> {
    said(&OwedRightCheck::new(ctx.clone()).run().await)
}

/// Only an account that is owed the right and is without it is named, switched off or not, with
/// since when and what gives it back.
#[tokio::test]
async fn an_account_left_without_its_right_is_named_with_what_gives_it_back() {
    let mut off = account("3", false);
    off.access.disabled = true;
    let accounts = [
        account("1", false),
        account("2", true),
        off,
        account("4", false),
    ];
    let ctx = machine("owed", Some(&accounts));
    owing(&ctx, &["1", "2", "3", "gone"]);

    let found = found(&ctx).await;

    let names: Vec<&str> = found.iter().map(|(check, _)| check.as_str()).collect();
    assert_eq!(names, ["services.owed-right.1", "services.owed-right.3"]);
    assert!(found.iter().all(|(_, words)| words.contains("OPEN-2")));
    assert!(found
        .first()
        .is_some_and(|(_, words)| words.contains("lemonfiber reissue somebody-1")
            && words.contains("1970-01-01")));
}

/// Nobody is named where nothing is on record, nothing is owed, or whoever was owed the right has
/// it.
#[tokio::test]
async fn nobody_is_named_who_has_what_they_are_owed() {
    let accounts = [account("1", true)];
    for (tag, owed) in [
        ("owed-unrecorded", None),
        ("owed-none", Some(&[][..])),
        ("owed-given-back", Some(&["1"][..])),
    ] {
        let ctx = machine(tag, Some(&accounts));
        if let Some(owed) = owed {
            owing(&ctx, owed);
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
async fn what_cannot_be_read_leaves_the_right_not_known() {
    let unread = machine("owed-unread", Some(&[account("1", false)]));
    let env = unread.settings.env_file.clone().unwrap_or_default();
    assert!(std::fs::write(env.with_file_name(ACCESSES), "not a record").is_ok());
    let silent = machine("owed-silent", None);
    owing(&silent, &["1"]);
    let mut without = machine("owed-serverless", None);
    owing(&without, &["1"]);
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
