//! A plugin whose upstream answers to a credential lemonfiber mints, seeded into its
//! starting file and handed to its adapter.

use super::proving::verdicts;
use super::speaking::{adapting, speaking};
use super::*;
use crate::instant::Instant;

/// The adapter's upstream key, minted, in the starting file and in `upstream.json`.
fn seeded() -> String {
    speaking().replace(
        "fronts      = \"komga\"\n",
        "fronts      = \"komga\"\nupstream    = { api_key = { secret = \"upstream-key\" } }\n",
    ) + "\n[[secret]]\nid     = \"upstream-key\"\nof     = \"komga\"\nminted = true\nwhy    = \
         \"The key the adapter signs in to Komga with\"\n"
}

/// The seeded plugin's source, its upstream's starting file naming the key.
fn shipped(name: &str) -> lemonfiber_fixtures::scratch::Scratch {
    let at = source(name, &seeded());
    let _ = std::fs::create_dir_all(at.join("config/komga"));
    let _ = std::fs::write(
        at.join("config/komga/application.yml"),
        "komga:\n  api-key: {{secret:upstream-key}}\n",
    );
    let _ = std::fs::write(at.join("config/komga/theme.css"), "body {}\n");
    at
}

/// The value the store holds for the minted key, where it holds one.
fn minted(ctx: &Ctx) -> Option<String> {
    crate::settings::secrets_at(ctx)
        .and_then(|at| crate::settings::Secrets::at(&at).ok())
        .and_then(|held| held.value("komga:upstream-key").map(str::to_owned))
}

/// A context the seeded plugin installs into.
fn seeding(name: &str) -> Ctx {
    adapting(
        name,
        &[("komga-adapter", "127.0.0.1", 8080)],
        r#"["media.serve@1"]"#,
    )
}

/// A secret declared a password is minted as one at install: 32 characters holding every
/// class a password rule asks for, written into the starting file and handed to the adapter
/// as it was made.
#[tokio::test]
async fn a_secret_declared_a_password_is_minted_as_one_at_install() {
    let name = "seeded-password";
    let ctx = seeding(name);
    let source = shipped(name);
    let declared = std::fs::read_to_string(source.join(lemonfiber_bundle::MANIFEST))
        .unwrap_or_default()
        .replace("minted = true", "minted = \"password\"");
    let _ = std::fs::write(source.join(lemonfiber_bundle::MANIFEST), declared);

    let outcome = installing(&ctx, &source).await;
    assert!(
        verdicts(outcome)
            .iter()
            .all(|verdict| came_to(verdict.as_ref()) == "passed"),
        "the seeded plugin was not installed"
    );

    let made = minted(&ctx).unwrap_or_default();
    assert_eq!(made.len(), 32);
    for class in [
        u8::is_ascii_uppercase,
        u8::is_ascii_lowercase,
        u8::is_ascii_digit,
        |one: &u8| b"-_.~".contains(one),
    ] {
        assert!(made.bytes().any(|one| class(&one)));
    }
    assert_eq!(
        read(&stack_of(&ctx).join("config/komga-adapter/upstream.json")),
        format!(r#"{{"api_key":"{made}"}}"#)
    );
}

#[tokio::test]
async fn the_upstream_key_is_minted_written_into_its_starting_file_and_handed_to_the_adapter() {
    let ctx = seeding("seeded-installed");
    let outcome = installing(&ctx, &shipped("seeded-installed")).await;
    assert!(
        verdicts(outcome)
            .iter()
            .all(|verdict| came_to(verdict.as_ref()) == "passed"),
        "the seeded plugin was not installed"
    );

    let key = minted(&ctx).unwrap_or_default();
    assert_eq!(key.len(), 32, "{key:?}");
    assert!(key
        .chars()
        .all(|digit| digit.is_ascii_hexdigit() && !digit.is_ascii_uppercase()));

    let stack = stack_of(&ctx);
    let starting = stack.join("config/komga/application.yml");
    assert_eq!(read(&starting), format!("komga:\n  api-key: {key}\n"));
    assert_eq!(
        read(&stack.join("config/komga-adapter/upstream.json")),
        format!(r#"{{"api_key":"{key}"}}"#)
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |at: &std::path::Path| {
            std::fs::metadata(at)
                .map(|held| held.permissions().mode() & 0o777)
                .ok()
        };
        assert_eq!(mode(&starting), Some(0o600));
        assert!(
            mode(&stack.join("config/komga/theme.css")).is_some_and(|bits| bits & 0o044 != 0),
            "a starting file naming no secret is readable by whoever the service runs as"
        );
    }
    assert!(
        journalled(&ctx).iter().any(|change| matches!(
            &change.kind,
            crate::journal::Kind::Secret { name, from, previous: None, .. }
                if name == "komga:upstream-key" && from == "minted"
        )),
        "the minted key was not journalled by its fingerprint"
    );
}

/// A service whose starting files name no secret can be put back at its first start once its
/// plugin's source is gone, as the request service is.
#[tokio::test]
async fn an_install_keeps_the_files_a_service_first_starts_with_where_none_names_a_secret() {
    let name = "plain-starting";
    let ctx = seeding(name);
    let at = source(name, &speaking());
    let _ = std::fs::create_dir_all(at.join("config/komga"));
    let _ = std::fs::write(at.join("config/komga/settings.json"), "{}\n");
    let outcome = installing(&ctx, &at).await;
    assert!(outcome.is_ok(), "{outcome:?}");
    let _ = std::fs::remove_dir_all(at.path());
    let stack = stack_of(&ctx);
    let settings = stack.join("config/komga/settings.json");
    assert_eq!(read(&settings), "{}\n");
    let _ = std::fs::remove_file(&settings);

    let register = super::super::read(&ctx);
    let installed = register
        .ok()
        .and_then(|held| held.installed().first().cloned());
    let Some(installed) = installed else {
        unreachable!("the plugin is on record");
    };
    let files = super::super::writing::first_files(&ctx, &installed, "komga");
    let laid = files.and_then(|files| super::super::writing::laid(&ctx, &installed, &stack, files));

    assert_eq!(laid, Ok(()));
    assert_eq!(read(&settings), "{}\n");
}

/// Its adapter is handed the key the removal forgets, and is owed no file again for it.
#[tokio::test]
async fn a_plugin_whose_adapter_is_handed_a_minted_key_is_removed_with_the_key() {
    let ctx = seeding("seeded-removed");
    let installed = installing(&ctx, &shipped("seeded-removed")).await;
    assert!(installed.is_ok(), "{installed:?}");
    assert!(minted(&ctx).is_some(), "no key was minted");

    let removed = removing(&ctx, "komga").await;

    assert!(removed.is_ok(), "{removed:?}");
    assert_eq!(removal(removed).map(|one| one.removed), Some(true));
    assert_eq!(minted(&ctx), None);
    assert!(!stack_of(&ctx)
        .join("config/komga-adapter/upstream.json")
        .exists());
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// Putting its install back forgets the key it minted, and writes no file that would hold it.
#[tokio::test]
async fn an_install_put_back_by_its_stamp_forgets_the_key_and_hands_the_adapter_none() {
    let ctx = seeding("seeded-undone");
    let installed = installing(&ctx, &shipped("seeded-undone")).await;
    assert!(installed.is_ok(), "{installed:?}");
    let stamp = journalled(&ctx)
        .into_iter()
        .find(|change| matches!(change.kind, crate::journal::Kind::Secret { .. }))
        .map(|change| change.at);
    assert!(stamp.is_some(), "no key was minted");

    let undone =
        crate::app::putting_back::undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
            .await;

    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(minted(&ctx), None);
    assert!(!stack_of(&ctx)
        .join("config/komga-adapter/upstream.json")
        .exists());
}

/// An install whose service stands for the operator's own server is not put back while that is
/// connected.
#[tokio::test]
async fn an_install_standing_for_the_operators_own_server_is_not_put_back() {
    let ctx = seeding("seeded-connected");
    let installed = installing(&ctx, &shipped("seeded-connected")).await;
    assert!(installed.is_ok(), "{installed:?}");
    let stamp = journalled(&ctx)
        .into_iter()
        .find(|change| matches!(change.kind, crate::journal::Kind::Secret { .. }))
        .map(|change| change.at);
    crate::test_support::connected_as(&ctx, "komga");

    let undone =
        crate::app::putting_back::undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
            .await;

    assert_eq!(
        undone.err().map(|problem| problem.code),
        Some(crate::error::codes::connect::ALREADY_CONNECTED)
    );
    assert!(minted(&ctx).is_some(), "its key was forgotten");
}

#[tokio::test]
async fn a_rehearsal_states_the_seeded_files_and_mints_nothing() {
    let ctx = rehearsing("seeded-rehearsed");
    let installs = report(installing(&ctx, &shipped("seeded-rehearsed")).await);
    let changes = installs
        .and_then(|installs| installs.install)
        .map(|install| install.changes)
        .unwrap_or_default();
    let stated = |puts: crate::plugin::Puts, ends: &str| {
        changes
            .iter()
            .any(|change| change.puts == puts && change.path.ends_with(ends))
    };
    assert!(stated(
        crate::plugin::Puts::Starting,
        "config/komga/application.yml"
    ));
    assert_eq!(
        changes
            .iter()
            .filter(|change| change.puts == crate::plugin::Puts::Starting)
            .map(|change| change
                .placeholders
                .iter()
                .map(crate::plugin::Placeholding::named)
                .collect::<Vec<_>>())
            .collect::<Vec<_>>(),
        vec![
            vec!["the placeholder for secret upstream-key in the plain form".to_owned()],
            Vec::new(),
        ]
    );
    assert!(stated(
        crate::plugin::Puts::Upstream,
        "config/komga-adapter/upstream.json"
    ));
    assert_eq!(minted(&ctx), None);
    assert!(!stack_of(&ctx).join("config/komga/application.yml").exists());
}

#[tokio::test]
async fn a_starting_file_naming_a_secret_the_plugin_does_not_hold_is_refused_before_anything_is_written(
) {
    let ctx = seeding("seeded-refused");
    let at = shipped("seeded-refused");
    let _ = std::fs::write(
        at.join("config/komga/application.yml"),
        "komga:\n  api-key: {{secret:nobody}}\n",
    );
    let problem = installing(&ctx, &at).await.err();
    let code = problem.as_ref().map(|problem| problem.code.to_string());
    let said = problem
        .and_then(|problem| problem.detail)
        .unwrap_or_default();
    assert_eq!(code, Some(crate::error::codes::plugin::REFUSED.to_string()));
    assert!(
        said.contains("config/komga/application.yml")
            && said.contains(
                "the placeholder for secret nobody in the plain form, whose secret no [[secret]]"
            ),
        "{said}"
    );
    assert_eq!(minted(&ctx), None);
}

#[cfg(unix)]
#[tokio::test]
async fn a_seeded_file_reached_through_a_link_the_service_planted_is_not_written() {
    let ctx = seeding("seeded-linked");
    let at = shipped("seeded-linked");
    let _ = std::fs::create_dir_all(at.join("config/komga/conf"));
    let _ = std::fs::write(
        at.join("config/komga/conf/application.yml"),
        "api-key: {{secret:upstream-key}}\n",
    );
    let elsewhere = lemonfiber_fixtures::scratch::Scratch::new("seeded-linked-elsewhere");
    let config = stack_of(&ctx).join("config/komga");
    let _ = std::fs::create_dir_all(&config);
    let _ = std::os::unix::fs::symlink(elsewhere.path(), config.join("conf"));

    let problem = installing(&ctx, &at).await.err();
    assert!(
        problem
            .as_ref()
            .and_then(|problem| problem.detail.as_deref())
            .is_some_and(|said| said.contains("was not made beneath")),
        "{problem:?}"
    );
    assert!(!elsewhere.path().join("application.yml").exists());
}

/// `at`'s upstream shipping a link among its starting files.
#[cfg(unix)]
fn linked(at: &std::path::Path) {
    let _ = std::os::unix::fs::symlink(at.join("plugin.toml"), at.join("config/komga/linked.yml"));
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_among_the_starting_files_is_refused_before_anything_is_written() {
    let ctx = seeding("seeded-linked-shipped");
    let at = shipped("seeded-linked-shipped");
    linked(&at);
    let problem = installing(&ctx, &at).await.err();
    let code = problem.as_ref().map(|problem| problem.code.to_string());
    let said = problem
        .and_then(|problem| problem.detail)
        .unwrap_or_default();
    assert_eq!(code, Some(crate::error::codes::plugin::REFUSED.to_string()));
    assert!(said.contains("no starting file may be either"), "{said}");
    assert_eq!(minted(&ctx), None);
}

#[cfg(unix)]
#[tokio::test]
async fn starting_files_that_cannot_be_read_again_once_accepted_plan_nothing() {
    let ctx = seeding("seeded-reread");
    let at = shipped("seeded-reread");
    let outcome = installing(&ctx, &at).await;
    assert!(outcome.is_ok(), "{outcome:?}");
    let register = super::super::read(&ctx).unwrap_or_else(|_| crate::plugin::Register::empty());
    let installed = register.installed().first().cloned();
    assert!(installed.is_some(), "the seeded plugin was not registered");
    let Some(installed) = installed else {
        return;
    };
    linked(&at);

    let planned = super::super::planned::writes(
        &ctx,
        &installed,
        &stack_of(&ctx),
        Some(&crate::plugin::root(&at)),
    );
    let problem = planned.err();
    assert_eq!(
        problem.as_ref().map(|problem| problem.code.to_string()),
        Some(crate::error::codes::plugin::UNREADABLE.to_string())
    );
    assert!(problem
        .and_then(|problem| problem.detail)
        .is_some_and(|said| said.contains("no starting file may be either")));
}

#[tokio::test]
async fn an_install_the_machine_supplies_no_random_bytes_for_mints_and_writes_nothing() {
    let mut ctx = seeding("seeded-unminted");
    ctx.seams.random = std::sync::Arc::new(lemonfiber_fixtures::ports::Chance::exactly(None));

    let problem = installing(&ctx, &shipped("seeded-unminted")).await.err();

    assert!(
        problem
            .as_ref()
            .and_then(|problem| problem.detail.as_deref())
            .is_some_and(|said| said.contains(crate::plugin::seeding::UNMINTED)),
        "{problem:?}"
    );
    assert_eq!(minted(&ctx), None);
    assert!(!stack_of(&ctx).join("config/komga/application.yml").exists());
}

/// What carrying out `lands` at `komga`'s `application.yml` says went wrong, where it did.
fn carried(ctx: &Ctx, lands: crate::plugin::Lands) -> Option<String> {
    let planned = [crate::plugin::Write {
        path: stack_of(ctx).join("config/komga/application.yml"),
        lands,
    }];
    super::super::writing::carry_out(
        ctx,
        &crate::test_support::an_installed("komga", Vec::new()),
        Instant::from_seconds(1),
        &planned,
    )
    .err()
    .map(|problem| problem.detail.unwrap_or_default())
}

#[test]
fn a_seeded_write_naming_a_secret_nothing_holds_writes_nothing() {
    let ctx = seeding("seeded-unheld");
    let starting = carried(
        &ctx,
        crate::plugin::Lands::Starting {
            bytes: b"api-key: {{secret:nobody}}\n".to_vec(),
            seeded: true,
        },
    );
    let upstream = carried(
        &ctx,
        crate::plugin::Lands::Upstream {
            fields: [("api_key".to_owned(), "nobody".to_owned())].into(),
            awaited: std::collections::BTreeSet::new(),
        },
    );

    assert!(
        starting.as_deref().is_some_and(
            |said| said.contains("secret nobody in the plain form, whose secret nothing holds")
        ),
        "{starting:?}"
    );
    assert!(
        upstream
            .as_deref()
            .is_some_and(|said| said.contains("names the secret nobody")),
        "{upstream:?}"
    );
    assert!(!stack_of(&ctx).join("config/komga/application.yml").exists());
}

/// The seeded plugin with its adapter's key one only the operator holds, copied from
/// Komga once it runs, rather than one lemonfiber mints.
fn awaiting_the_operator() -> String {
    seeded().replace("minted = true\n", "recorded_with = \"0000\"\n")
}

#[test]
fn an_adapter_waiting_for_a_key_only_the_operator_holds_is_written_an_upstream_without_it() {
    let manifest = lemonfiber_plugin::Manifest::from_toml(&awaiting_the_operator());
    assert!(manifest.is_ok(), "{manifest:?}");
    let Ok(manifest) = manifest else {
        return;
    };
    let ctx = seeding("seeded-awaiting");
    let _ = std::fs::create_dir_all(stack_of(&ctx));
    let installed = crate::plugin::Installed::of(&manifest);
    let at = stack_of(&ctx).join("config/komga-adapter/upstream.json");
    let planned = [crate::plugin::Write {
        path: at.clone(),
        lands: crate::plugin::Lands::Upstream {
            fields: [("api_key".to_owned(), "upstream-key".to_owned())].into(),
            awaited: installed.declared.awaited(),
        },
    }];

    let carried = super::super::writing::carry_out(
        &ctx,
        &crate::test_support::an_installed("komga", Vec::new()),
        Instant::from_seconds(1),
        &planned,
    );

    assert!(carried.is_ok(), "{carried:?}");
    assert_eq!(read(&at), "{}");
}

/// The seeded plugin with a second key its adapter is handed, one only the operator holds
/// and nothing waits for.
fn offering() -> String {
    seeded().replace(
        "{ api_key = { secret = \"upstream-key\" } }",
        "{ api_key = { secret = \"upstream-key\" }, tracker_keys = { secret = \"tracker-keys\" } }",
    ) + "\n[[secret]]\nid  = \"tracker-keys\"\nof  = \"komga-adapter\"\nwhy = \"The keys your trackers \
         gave you\"\n"
}

/// The fields of the adapter's `upstream.json` as it stands.
fn handed_fields(ctx: &Ctx) -> Vec<(String, String)> {
    serde_json::from_str::<std::collections::BTreeMap<String, String>>(&read(
        &stack_of(ctx).join("config/komga-adapter/upstream.json"),
    ))
    .unwrap_or_default()
    .into_iter()
    .collect()
}

/// Installed with a secret only the operator holds not given, the adapter is handed every
/// other field, and the secret too once it is given.
#[tokio::test]
async fn a_plugin_is_installed_without_the_secret_its_operator_may_give_and_handed_it_once_given() {
    let name = "seeded-offering";
    let ctx = seeding(name);
    let source = shipped(name);
    let _ = std::fs::write(source.join(lemonfiber_bundle::MANIFEST), offering());

    let outcome = installing(&ctx, &source).await;
    assert!(
        verdicts(outcome)
            .iter()
            .all(|verdict| came_to(verdict.as_ref()) == "passed"),
        "the offering plugin was not installed"
    );
    let minted_field = ("api_key".to_owned(), minted(&ctx).unwrap_or_default());
    assert!(!minted_field.1.is_empty());
    assert_eq!(handed_fields(&ctx), vec![minted_field.clone()]);

    let entered = crate::app::dispatch(
        crate::app::Command::Settings(crate::app::Settling::Secret {
            secret: "komga:tracker-keys".to_owned(),
            value: crate::app::Entered::new("announce=a-key".to_owned()),
        }),
        &ctx,
    )
    .await;
    assert!(entered.is_ok(), "{entered:?}");
    assert_eq!(
        handed_fields(&ctx),
        vec![
            minted_field,
            ("tracker_keys".to_owned(), "announce=a-key".to_owned())
        ]
    );
}

/// A field naming another service's credential nothing holds stops the write naming it,
/// beside one the operator may give, which is left out.
#[test]
fn another_services_credential_nothing_holds_is_never_left_out_of_an_upstream() {
    let manifest = lemonfiber_plugin::Manifest::from_toml(&offering());
    assert!(manifest.is_ok(), "{manifest:?}");
    let Ok(manifest) = manifest else {
        return;
    };
    let ctx = seeding("seeded-crossing");
    let mut declared = crate::plugin::Installed::of(&manifest).declared;
    for secret in &mut declared.secrets {
        if secret.id == "upstream-key" {
            secret.minted = false;
            secret.serves = Some("library.curate".to_owned());
        }
    }
    let refused = carried(
        &ctx,
        crate::plugin::Lands::Upstream {
            fields: [
                ("api_key".to_owned(), "upstream-key".to_owned()),
                ("tracker_keys".to_owned(), "tracker-keys".to_owned()),
            ]
            .into(),
            awaited: declared.awaited(),
        },
    );
    assert!(
        refused
            .as_deref()
            .is_some_and(|said| said.contains("api_key names the secret upstream-key")),
        "{refused:?}"
    );
}

#[test]
fn nothing_is_minted_where_the_secret_store_cannot_be_written() {
    let manifest = lemonfiber_plugin::Manifest::from_toml(&seeded());
    assert!(manifest.is_ok(), "{manifest:?}");
    let Ok(manifest) = manifest else {
        return;
    };
    let unfiled = seeding("seeded-unfiled");
    let store = crate::settings::secrets_at(&unfiled).unwrap_or_default();
    let _ = std::fs::remove_file(&store);
    let _ = std::fs::create_dir_all(store.join("in-the-way"));
    let mut storeless = seeding("seeded-storeless");
    storeless.settings.env_file = None;

    assert!(super::super::minting::minted(
        &unfiled,
        &crate::plugin::Installed::of(&manifest),
        &manifest,
        Instant::from_seconds(1),
        &[],
    )
    .is_err());
    assert!(super::super::minting::minted(
        &storeless,
        &crate::plugin::Installed::of(&manifest),
        &manifest,
        Instant::from_seconds(1),
        &[],
    )
    .is_err());
}

mod carrying;
mod leaving;
mod proven;
mod rehearsing;
mod replacing;
