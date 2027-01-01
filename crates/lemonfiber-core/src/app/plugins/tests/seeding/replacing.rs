//! Replacing the upstream key lemonfiber minted, where the service's settings hold it now.

use super::*;
use crate::credential::{Reach, Rotation, Settled};

/// The minted key's credential, by the setting a message names it with.
const CREDENTIAL: &str = "komga:upstream-key";

/// What rotating the minted key comes to in `ctx`.
pub(super) async fn rotating(ctx: &Ctx) -> Option<Rotation> {
    crate::app::credentials::credentials(
        ctx,
        crate::app::command::Asking::Rotate {
            credential: CREDENTIAL.to_owned(),
            agreement: None,
        },
    )
    .await
    .ok()
    .and_then(|inventory| inventory.rotated)
}

/// Where the seeded upstream keeps its settings in `ctx`'s stack.
pub(super) fn starting_of(ctx: &Ctx) -> PathBuf {
    stack_of(ctx).join("config/komga/application.yml")
}

/// The upstream's settings once it has run, holding `key`.
pub(super) fn settled(key: &str) -> String {
    format!("server:\n  port: 25600\nkomga:\n  api-key: {key}\n  remember: true\n")
}

/// A context the seeded plugin is installed into, its upstream's settings rewritten as a
/// run leaves them, with the key it minted.
pub(super) async fn installed(name: &str) -> (Ctx, String) {
    let ctx = seeding(name);
    let _ = installing(&ctx, &shipped(name)).await;
    let key = minted(&ctx).unwrap_or_default();
    let _ = std::fs::write(starting_of(&ctx), settled(&key));
    (ctx, key)
}

/// What a refused rotation said, or nothing where it was not refused.
fn refusal(rotation: Option<&Rotation>) -> Option<String> {
    match &rotation?.settled {
        Settled::Refused { detail } => Some(detail.why()),
        _ => None,
    }
}

/// How far `rotation` reached `consumer`, where it names it.
fn reach(rotation: Option<&Rotation>, consumer: &str) -> Option<Reach> {
    rotation?
        .consumers
        .iter()
        .find(|one| one.consumer == consumer)
        .map(|one| one.reach.clone())
}

#[tokio::test]
async fn a_replaced_upstream_key_is_written_where_the_old_one_stands_and_handed_to_the_adapter() {
    let (ctx, before) = installed("seeded-replaced").await;

    let rotated = rotating(&ctx).await;
    assert!(
        rotated
            .as_ref()
            .is_some_and(|rotation| matches!(rotation.settled, Settled::Replaced { .. })),
        "{rotated:?}"
    );

    let after = minted(&ctx).unwrap_or_default();
    assert_eq!(after.len(), 32);
    assert_ne!(after, before);
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
    assert_eq!(
        read(&stack_of(&ctx).join("config/komga-adapter/upstream.json")),
        format!(r#"{{"api_key":"{after}"}}"#)
    );
    assert_eq!(
        reach(rotated.as_ref(), "komga-adapter"),
        Some(Reach::Updated)
    );
    assert!(journalled(&ctx).iter().any(|change| matches!(
        &change.kind,
        crate::journal::Kind::Secret { name, previous: Some(_), .. } if name == "komga:upstream-key"
    )));
}

#[tokio::test]
async fn a_plugin_whose_key_was_replaced_is_removed_writing_none_of_its_files_again() {
    let (ctx, _) = installed("seeded-replaced-removed").await;
    let rotated = rotating(&ctx).await;
    assert!(
        rotated
            .as_ref()
            .is_some_and(|rotation| matches!(rotation.settled, Settled::Replaced { .. })),
        "{rotated:?}"
    );

    let removed = removing(&ctx, "komga").await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(removal(removed).map(|one| one.removed), Some(true));
    assert!(
        !stack_of(&ctx)
            .join("config/komga-adapter/upstream.json")
            .exists()
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_replacement_a_file_naming_it_could_not_take_is_not_called_replaced() {
    use std::os::unix::fs::PermissionsExt;
    let (ctx, _) = installed("seeded-replaced-unwritable").await;
    let upstream = stack_of(&ctx).join("config/komga-adapter/upstream.json");
    let _ = std::fs::set_permissions(&upstream, std::fs::Permissions::from_mode(0o400));

    let rotated = rotating(&ctx).await;
    let _ = std::fs::set_permissions(&upstream, std::fs::Permissions::from_mode(0o600));

    assert!(
        rotated.as_ref().is_some_and(|rotation| matches!(
            &rotation.settled,
            Settled::ReplacedUnproven { detail }
                if detail.contains("komga-adapter")
                    && detail.contains("lemonfiber credentials --rotate komga:upstream-key writes")
        )),
        "{rotated:?}"
    );
    assert!(matches!(
        reach(rotated.as_ref(), "komga-adapter"),
        Some(Reach::Failed { .. })
    ));
    assert_eq!(
        read(&starting_of(&ctx)),
        settled(&minted(&ctx).unwrap_or_default())
    );
}

#[tokio::test]
async fn a_replacement_whose_line_the_service_took_away_is_refused_and_keeps_the_old_key() {
    let (ctx, before) = installed("seeded-unreplaced").await;
    let _ = std::fs::write(starting_of(&ctx), "server:\n  port: 25600\n");

    let rotated = rotating(&ctx).await;
    assert!(
        refusal(rotated.as_ref()).is_some_and(|said| said.contains("application.yml")),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before));
    assert_eq!(read(&starting_of(&ctx)), "server:\n  port: 25600\n");
}

#[tokio::test]
async fn a_replacement_whose_settings_file_is_gone_is_refused_and_keeps_the_old_key() {
    let (ctx, before) = installed("seeded-replaced-gone").await;
    let _ = std::fs::remove_file(starting_of(&ctx));

    let rotated = rotating(&ctx).await;
    assert!(
        refusal(rotated.as_ref()).is_some_and(|said| said.contains("is not there")),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before));
}

#[cfg(unix)]
#[tokio::test]
async fn a_replacement_whose_settings_file_is_a_link_is_refused_and_writes_nothing_through_it() {
    let (ctx, before) = installed("seeded-replaced-linked").await;
    let elsewhere = lemonfiber_fixtures::scratch::Scratch::new("seeded-replaced-elsewhere");
    let target = elsewhere.path().join("application.yml");
    let _ = std::fs::write(&target, settled(&before));
    let _ = std::fs::remove_file(starting_of(&ctx));
    let _ = std::os::unix::fs::symlink(&target, starting_of(&ctx));

    let rotated = rotating(&ctx).await;
    assert!(
        refusal(rotated.as_ref()).is_some_and(|said| said.contains("reached through a link")),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&target), settled(&before));
}

/// A settings file whose directory is a link the service planted is not written through,
/// however ordinary the file at its end.
#[cfg(unix)]
#[tokio::test]
async fn a_replacement_whose_settings_directory_is_a_link_is_refused_and_writes_nothing_through_it()
{
    let (ctx, before) = installed("seeded-replaced-linked-directory").await;
    let elsewhere = lemonfiber_fixtures::scratch::Scratch::new("seeded-replaced-directory");
    let _ = std::fs::write(elsewhere.path().join("application.yml"), settled(&before));
    let config = stack_of(&ctx).join("config/komga");
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::os::unix::fs::symlink(elsewhere.path(), &config);

    let rotated = rotating(&ctx).await;

    assert!(refusal(rotated.as_ref()).is_some(), "{rotated:?}");
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(
        read(&elsewhere.path().join("application.yml")),
        settled(&before)
    );
}

/// A settings file a replacement writes the new key into is the service owner's alone.
#[cfg(unix)]
#[tokio::test]
async fn a_settings_file_a_replacement_writes_is_its_owners_alone() {
    use std::os::unix::fs::PermissionsExt as _;
    let (ctx, before) = installed("seeded-replaced-mode").await;
    let _ = std::fs::set_permissions(starting_of(&ctx), std::fs::Permissions::from_mode(0o644));

    let rotated = rotating(&ctx).await;

    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before, "{rotated:?}");
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
    assert_eq!(
        std::fs::metadata(starting_of(&ctx))
            .map(|held| held.permissions().mode() & 0o777)
            .ok(),
        Some(0o600)
    );
}

#[tokio::test]
async fn a_service_reading_the_key_from_its_environment_is_handed_it_in_its_secrets_file() {
    let name = "seeded-replaced-environment";
    let ctx = seeding(name);
    let at = shipped(name);
    let _ = std::fs::write(
        at.join("plugin.toml"),
        seeded().replacen(
            "config_path = \"/app/data\"\n",
            "config_path = \"/app/data\"\n\n[service.env]\nKOMGA_TZ = \"UTC\"\nKOMGA_KEY = { secret = \"upstream-key\" }\n",
            1,
        ),
    );
    let _ = installing(&ctx, &at).await;
    let before = minted(&ctx).unwrap_or_default();
    let _ = std::fs::write(starting_of(&ctx), settled(&before));
    let file = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name("env").join("komga.env"))
        .unwrap_or_default();
    assert!(read(&file).contains(&before), "{}", read(&file));

    let rotated = rotating(&ctx).await;
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    assert!(
        read(&file).contains(&after) && !read(&file).contains(&before),
        "{}",
        read(&file)
    );
    assert_eq!(
        rotated.map(|rotation| rotation
            .consumers
            .into_iter()
            .filter(|one| one.consumer == "komga" && one.reach == Reach::Updated)
            .count()),
        Some(2)
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_replacement_whose_kept_starting_files_cannot_be_read_is_refused() {
    let (ctx, before) = installed("seeded-replaced-unkept").await;
    let kept = crate::app::plugins::kept::root(&ctx, "komga").unwrap_or_default();
    let _ = std::os::unix::fs::symlink(
        kept.join("config/komga/application.yml"),
        kept.join("config/komga/linked.yml"),
    );

    let rotated = rotating(&ctx).await;
    assert!(
        refusal(rotated.as_ref())
            .is_some_and(|said| said.contains("no starting file may be either")),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before));
}

#[tokio::test]
async fn a_replacement_with_nowhere_to_keep_the_store_is_refused_and_keeps_the_old_key() {
    let (mut ctx, before) = installed("seeded-replaced-nowhere").await;
    ctx.settings.stack_dir = None;

    let rotated = rotating(&ctx).await;
    assert_eq!(
        refusal(rotated.as_ref()),
        Some(crate::config::store::Failure::Nowhere.to_string()),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
}

#[tokio::test]
async fn a_rehearsed_replacement_says_what_it_would_write_and_replaces_nothing() {
    let (mut ctx, before) = installed("seeded-replaced-rehearsed").await;
    ctx.dry_run = true;

    let rotated = rotating(&ctx).await;
    assert!(
        rotated.as_ref().is_some_and(|rotation| matches!(
            &rotation.settled,
            Settled::Rehearsed { detail, .. } if detail.contains("Nothing was replaced")
                && detail.contains(&format!(
                    "{} at the placeholder for secret upstream-key in the plain form, the \
                     service's secrets file",
                    starting_of(&ctx).display()
                ))
        )),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
}

#[tokio::test]
async fn a_replacement_with_no_stack_directory_is_refused_and_keeps_the_old_key() {
    let (mut ctx, before) = installed("seeded-replaced-stackless").await;
    ctx.stack = crate::test_support::embedded();
    ctx.settings.stack_dir = None;

    let rotated = rotating(&ctx).await;
    assert!(
        refusal(rotated.as_ref()).is_some_and(|said| said.contains("no stack directory")),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before));
}

#[tokio::test]
async fn a_replacement_the_machine_has_no_random_bytes_for_is_refused_and_keeps_the_old_key() {
    let (mut ctx, before) = installed("seeded-replaced-unminted").await;
    ctx.seams.random = std::sync::Arc::new(lemonfiber_fixtures::ports::Chance::exactly(None));

    let rotated = rotating(&ctx).await;
    assert_eq!(
        refusal(rotated.as_ref()).as_deref(),
        Some(crate::plugin::seeding::UNMINTED),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
}

#[tokio::test]
async fn a_replacement_the_store_will_not_take_is_refused_before_any_file_is_written() {
    let (ctx, before) = installed("seeded-replaced-unstored").await;
    assert!(super::super::unrewritable(
        &crate::settings::secrets_at(&ctx).unwrap_or_default()
    ));

    let rotated = rotating(&ctx).await;
    assert!(refusal(rotated.as_ref()).is_some(), "{rotated:?}");
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
}

#[tokio::test]
async fn an_adapter_the_new_key_cannot_be_handed_to_is_named_as_not_reached() {
    let (ctx, _) = installed("seeded-replaced-unhanded").await;
    let upstream = stack_of(&ctx).join("config/komga-adapter/upstream.json");
    let _ = std::fs::remove_file(&upstream);
    let _ = std::fs::create_dir_all(upstream.join("held"));

    let rotated = rotating(&ctx).await;
    assert!(
        matches!(
            reach(rotated.as_ref(), "komga-adapter"),
            Some(Reach::Failed { .. })
        ),
        "{rotated:?}"
    );
    assert_eq!(
        read(&starting_of(&ctx)),
        settled(&minted(&ctx).unwrap_or_default())
    );
}

#[tokio::test]
async fn a_minted_key_nothing_holds_yet_is_said_to_be_minted_at_install() {
    let (ctx, _) = installed("seeded-unheld-listed").await;
    let _ = std::fs::remove_file(crate::settings::secrets_at(&ctx).unwrap_or_default());

    let inventory = crate::app::credentials::credentials(&ctx, crate::app::command::Asking::Read)
        .await
        .ok();
    let held = inventory
        .iter()
        .flat_map(|inventory| inventory.held.iter())
        .find(|held| held.setting == CREDENTIAL);
    assert!(
        held.is_some_and(|held| held
            .location
            .contains("mints it when the plugin is installed")
            && held.origin == crate::credential::Origin::Lemonfiber),
        "{held:?}"
    );
}

/// The journal entry that recorded writing the new key into the upstream's settings.
fn seeded_in(ctx: &Ctx) -> Option<crate::journal::Change> {
    journalled(ctx)
        .into_iter()
        .rfind(|change| matches!(change.kind, crate::journal::Kind::Seeded { .. }))
}

/// A context the seeded plugin is installed into and its minted key then replaced twice, a
/// minute apart, so the second is a run of nothing but the replacement: the key it
/// replaced and the one that replaced it.
async fn replaced(name: &str) -> (Ctx, String, String) {
    let (mut ctx, _) = installed(name).await;
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    let _ = rotating(&ctx).await;
    let before = minted(&ctx).unwrap_or_default();
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(120);
    let _ = rotating(&ctx).await;
    let after = minted(&ctx).unwrap_or_default();
    (ctx, before, after)
}

/// A key replaced twice keeps no value from before the second replacement, so putting both
/// back stops short; the removal forgets the key all the same and says nothing is left of it.
#[tokio::test]
async fn a_plugin_whose_key_was_replaced_twice_is_removed_leaving_no_value_of_it() {
    let (ctx, before, after) = replaced("seeded-replaced-twice-removed").await;
    assert_ne!(after, before);

    let removed = removing(&ctx, "komga").await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(minted(&ctx), None);
    let store = crate::settings::secrets_at(&ctx)
        .map(|at| read(&at))
        .unwrap_or_default();
    assert!(!store.contains(&before) && !store.contains(&after));
    let left = removal(removed)
        .map(|one| one.went_back.left)
        .unwrap_or_default();
    assert!(
        left.iter().all(|one| one.target != "komga:upstream-key"),
        "{left:?}"
    );
    assert!(!starting_of(&ctx).exists());
}

#[tokio::test]
async fn a_plugin_whose_service_wrote_its_settings_since_a_replacement_is_removed() {
    let (ctx, _) = installed("seeded-replaced-since-removed").await;
    let _ = rotating(&ctx).await;
    let since = format!("{}  theme: dark\n", read(&starting_of(&ctx)));
    let _ = std::fs::write(starting_of(&ctx), since);

    let own = stack_of(&ctx).join("config/komga/database.sqlite");
    let _ = std::fs::write(&own, "theirs");

    let mut reading = ctx.clone();
    reading.dry_run = true;
    let said = removal(removing(&reading, "komga").await)
        .map(|one| one.went_back.reversed)
        .unwrap_or_default();
    let removed = removing(&ctx, "komga").await;

    assert!(
        said.iter().any(
            |undo| matches!(&undo.action, crate::journal::Action::Delete { path }
            if *path == starting_of(&ctx).display().to_string())
        ),
        "the reading does not say the settings file goes: {said:?}"
    );
    assert!(removed.is_ok(), "{removed:?}");
    let back = removal(removed)
        .map(|one| one.went_back)
        .unwrap_or_default();
    assert!(back.left.is_empty(), "{:?}", back.left);
    assert!(
        back.noted
            .iter()
            .any(|one| one.target.ends_with("config/komga")),
        "what the service wrote itself is not named: {:?}",
        back.noted
    );
    assert_eq!(read(&own), "theirs");
    assert_eq!(minted(&ctx), None);
    assert!(!starting_of(&ctx).exists());
}

/// A settings file the plugin did not make stays when it goes, holding what it held last.
#[tokio::test]
async fn a_removal_leaves_a_file_that_stays_as_the_replacement_wrote_it() {
    let name = "seeded-replaced-stays-as-written";
    let ctx = seeding(name);
    let standing = starting_of(&ctx);
    let _ = standing.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(&standing, settled("theirs"));
    let _ = installing(&ctx, &shipped(name)).await;
    let _ = rotating(&ctx).await;
    let after = minted(&ctx).unwrap_or_default();
    assert_eq!(read(&standing), settled(&after));

    let removed = removing(&ctx, "komga").await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(minted(&ctx), None);
    assert_eq!(read(&standing), settled(&after));
}

/// A settings file the plugin did not make stays when it goes, so a change to it is judged.
#[tokio::test]
async fn a_removal_is_refused_over_a_file_that_stays_and_was_written_since_a_replacement() {
    let name = "seeded-replaced-stays";
    let ctx = seeding(name);
    let standing = starting_of(&ctx);
    let _ = standing.parent().map(std::fs::create_dir_all);
    let _ = std::fs::write(&standing, settled("theirs"));
    let _ = installing(&ctx, &shipped(name)).await;
    let _ = rotating(&ctx).await;
    let since = settled("chosen-since");
    let _ = std::fs::write(&standing, &since);

    let refused = removing(&ctx, "komga").await.err();

    assert!(
        refused.is_some_and(|problem| problem
            .meaning
            .contains("holds something other than the value this change wrote")),
        "the removal was not refused"
    );
    assert_eq!(read(&standing), since);
}

#[tokio::test]
async fn a_replacement_records_the_settings_file_it_wrote_by_a_checksum_alone() {
    let (ctx, _, after) = replaced("seeded-recorded").await;

    let path = starting_of(&ctx).display().to_string();
    assert_eq!(
        seeded_in(&ctx).map(|change| change.kind),
        Some(crate::journal::Kind::Seeded {
            path,
            plugin: "komga".to_owned(),
            secret: "upstream-key".to_owned(),
            written: crate::materialised::checksum(settled(&after).as_bytes()),
        })
    );
    let journal = crate::app::targets::layout(&ctx)
        .map(|paths| read(&paths.journal()))
        .unwrap_or_default();
    assert!(!journal.is_empty() && !journal.contains(&after));
}

#[tokio::test]
async fn a_replacement_put_back_writes_the_old_key_back_where_the_service_keeps_it() {
    let (ctx, before, after) = replaced("seeded-reseeded").await;
    assert_ne!(after, before);

    let run = seeded_in(&ctx).map(|change| change.at);
    let reversal =
        crate::app::putting_back::undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(reversal.is_ok(), "{reversal:?}");
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
    assert_eq!(
        read(&stack_of(&ctx).join("config/komga-adapter/upstream.json")),
        format!(r#"{{"api_key":"{before}"}}"#)
    );
}

#[tokio::test]
async fn a_settings_file_written_since_the_replacement_is_not_written_over_putting_it_back() {
    let (ctx, _, after) = replaced("seeded-reseeded-since").await;
    let since = settled("chosen-since");
    let _ = std::fs::write(starting_of(&ctx), &since);

    let run = seeded_in(&ctx).map(|change| change.at);
    let reversal =
        crate::app::putting_back::undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(
        reversal.as_ref().err().is_some_and(|problem| problem
            .meaning
            .contains("holds something other than the value this change wrote")),
        "{reversal:?}"
    );
    assert_eq!(read(&starting_of(&ctx)), since);
    assert_eq!(minted(&ctx), Some(after));
}

#[cfg(unix)]
#[tokio::test]
async fn a_settings_file_that_became_a_link_is_not_written_through_putting_it_back() {
    let (ctx, _, after) = replaced("seeded-reseeded-linked").await;
    let elsewhere = lemonfiber_fixtures::scratch::Scratch::new("seeded-reseeded-elsewhere");
    let target = elsewhere.path().join("application.yml");
    let _ = std::fs::write(&target, settled(&after));
    let _ = std::fs::remove_file(starting_of(&ctx));
    let _ = std::os::unix::fs::symlink(&target, starting_of(&ctx));

    let run = seeded_in(&ctx).map(|change| change.at);
    let reversal =
        crate::app::putting_back::undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(
        reversal
            .as_ref()
            .err()
            .is_some_and(|problem| problem.meaning.contains("reached through a link")),
        "{reversal:?}"
    );
    assert_eq!(read(&target), settled(&after));
}

#[tokio::test]
async fn a_settings_file_gone_since_the_replacement_is_left_gone_putting_it_back() {
    let (ctx, before, _) = replaced("seeded-reseeded-gone").await;
    let _ = std::fs::remove_file(starting_of(&ctx));

    let run = seeded_in(&ctx).map(|change| change.at);
    let reversal =
        crate::app::putting_back::undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(reversal.is_ok(), "{reversal:?}");
    assert_eq!(minted(&ctx), Some(before));
    assert!(!starting_of(&ctx).exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_settings_file_that_cannot_be_written_back_is_named_putting_it_back() {
    use std::os::unix::fs::PermissionsExt as _;
    let (ctx, _, after) = replaced("seeded-reseeded-unwritable").await;
    let _ = std::fs::set_permissions(starting_of(&ctx), std::fs::Permissions::from_mode(0o400));

    let run = seeded_in(&ctx).map(|change| change.at);
    let reversal =
        crate::app::putting_back::undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;
    let _ = std::fs::set_permissions(starting_of(&ctx), std::fs::Permissions::from_mode(0o600));

    assert!(
        reversal.as_ref().err().is_some_and(|problem| problem.code
            == crate::error::codes::setup::NOT_REWOUND
            && problem
                .detail
                .as_deref()
                .is_some_and(|said| said.contains("application.yml"))),
        "{reversal:?}"
    );
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
}

#[tokio::test]
async fn a_settings_file_no_longer_among_the_kept_starting_files_is_named_putting_it_back() {
    let (ctx, _, after) = replaced("seeded-reseeded-dropped").await;
    let kept = crate::app::plugins::kept::root(&ctx, "komga").unwrap_or_default();
    assert!(std::fs::remove_file(kept.join("config/komga/application.yml")).is_ok());

    let run = seeded_in(&ctx).map(|change| change.at);
    let refused =
        crate::app::putting_back::undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked)
            .await
            .err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.meaning.contains("no longer say which line")),
        "{refused:?}"
    );
    assert_eq!(minted(&ctx), Some(after.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
}

#[cfg(unix)]
#[tokio::test]
async fn a_settings_file_whose_kept_starting_files_cannot_be_read_is_named_putting_it_back() {
    let (ctx, _, after) = replaced("seeded-reseeded-unkept").await;
    let kept = crate::app::plugins::kept::root(&ctx, "komga").unwrap_or_default();
    let _ = std::os::unix::fs::symlink(
        kept.join("config/komga/application.yml"),
        kept.join("config/komga/linked.yml"),
    );

    let run = seeded_in(&ctx).map(|change| change.at);
    let reversal =
        crate::app::putting_back::undo(&ctx, run, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(
        reversal
            .as_ref()
            .err()
            .is_some_and(|problem| problem.meaning.contains("no starting file may be either")),
        "{reversal:?}"
    );
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
}

mod stopping;
mod undoing;
