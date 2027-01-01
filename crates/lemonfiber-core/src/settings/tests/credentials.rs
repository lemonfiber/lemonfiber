use std::path::PathBuf;

use crate::app::Ctx;
use crate::config::store;
use crate::instant::Instant;
use crate::journal::{Change, Kind};
use crate::settings::Secrets;
use crate::test_support::{a_context, env_without_password};

const ADMIN: &str = crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;

/// A value, built so no literal password sits in a source file.
fn value(of: &str) -> String {
    format!("{of}-v4lue")
}

/// A machine whose environment file holds `lines`.
fn machine(name: &str, lines: &[(&str, &str)]) -> Ctx {
    let env = env_without_password(&format!("credentials-{name}"));
    for (key, value) in lines {
        assert!(store::set(&env, key, value).is_ok());
    }
    a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.to_path_buf()),
            ..crate::config::Settings::default()
        })
        .holding(env)
        .build()
}

fn env(ctx: &Ctx) -> PathBuf {
    ctx.settings.env_file.clone().unwrap_or_default()
}

fn line(ctx: &Ctx, key: &str) -> Option<String> {
    store::read(&env(ctx))
        .ok()
        .and_then(|file| file.get(key).map(str::to_owned))
}

fn store_of(ctx: &Ctx) -> Secrets {
    crate::settings::secrets_at(ctx)
        .and_then(|at| Secrets::at(&at).ok())
        .unwrap_or_default()
}

fn journal(ctx: &Ctx) -> Vec<Change> {
    crate::app::recover::journal_at(&env(ctx).with_file_name(crate::config::paths::JOURNAL))
        .unwrap_or_default()
        .changes()
        .to_vec()
}

fn raw_journal(ctx: &Ctx) -> String {
    std::fs::read_to_string(env(ctx).with_file_name(crate::config::paths::JOURNAL))
        .unwrap_or_default()
}

/// The journal entry filing `value` from the environment file's `key` makes, `from`
/// where it came, keyed by `store`.
fn filed(store: &Secrets, key: &str, value: &str, from: &str) -> Kind {
    Kind::Secret {
        name: key.to_owned(),
        from: from.to_owned(),
        previous: None,
        current: store.keyed(value),
        filed: Some(key.to_owned()),
    }
}

#[test]
fn every_credential_left_in_the_environment_file_is_filed_and_its_line_taken_away() {
    let (indexer, admin) = (value("indexer"), value("admin"));
    let ctx = machine(
        "filed",
        &[("INDEXER_APIKEY", &indexer), (ADMIN, &admin), ("TZ", "UTC")],
    );

    assert!(super::super::filing::credentials(&ctx).is_ok());

    let store = store_of(&ctx);
    assert_eq!(store.value("INDEXER_APIKEY"), Some(indexer.as_str()));
    assert_eq!(store.value(ADMIN), Some(admin.as_str()));
    assert_eq!(line(&ctx, "INDEXER_APIKEY"), None);
    assert_eq!(line(&ctx, ADMIN), None);
    assert_eq!(line(&ctx, "TZ").as_deref(), Some("UTC"), "a setting stays");
    let kinds: Vec<Kind> = journal(&ctx)
        .into_iter()
        .map(|change| change.kind)
        .collect();
    assert_eq!(kinds.len(), 2, "{kinds:?}");
    assert!(kinds.contains(&filed(&store, ADMIN, &admin, "minted")));
    assert!(kinds.contains(&filed(&store, "INDEXER_APIKEY", &indexer, "operator")));
    assert!(!raw_journal(&ctx).contains(&indexer) && !raw_journal(&ctx).contains(&admin));

    assert!(super::super::filing::credentials(&ctx).is_ok());
    assert_eq!(journal(&ctx).len(), 2, "a second run files nothing");
}

#[test]
fn a_credential_the_store_cannot_take_is_refused_and_its_line_stays() {
    let indexer = value("indexer");
    let ctx = machine("unfiled", &[("INDEXER_APIKEY", &indexer)]);
    assert!(
        std::fs::create_dir_all(env(&ctx).with_file_name(crate::config::paths::SECRETS)).is_ok()
    );

    assert!(super::super::filing::credentials(&ctx).is_err());

    assert_eq!(line(&ctx, "INDEXER_APIKEY"), Some(indexer));
}

/// `value` kept in the store of `ctx` under `name`, as the operator entered it.
fn stored(ctx: &Ctx, name: &str, value: &str) {
    let keeping = [crate::settings::Keeping {
        name,
        value,
        from: crate::settings::Source::Operator,
        at: 1,
    }];
    assert!(
        crate::settings::kept(
            &crate::settings::secrets_at(ctx).unwrap_or_default(),
            &keeping,
            &lemonfiber_fixtures::ports::Chance::cycling(),
            &|_| Ok(())
        )
        .is_ok()
    );
}

/// A line that says what the store holds goes; one that says something else stays, and the
/// stored one is in force.
#[test]
fn a_line_that_differs_from_the_stored_credential_stays_and_an_equal_one_goes() {
    let (kept, typed) = (value("kept"), value("typed"));
    let ctx = machine(
        "held",
        &[
            ("USENET_PASS", &typed),
            ("INDEXER_APIKEY", &kept),
            (ADMIN, &typed),
        ],
    );
    stored(&ctx, "USENET_PASS", &kept);
    stored(&ctx, "INDEXER_APIKEY", &kept);

    for _ in 0..2 {
        assert!(super::super::filing::credentials(&ctx).is_ok());

        let store = store_of(&ctx);
        assert_eq!(store.value("USENET_PASS"), Some(kept.as_str()));
        assert_eq!(store.value(ADMIN), Some(typed.as_str()), "none was stored");
        assert_eq!(line(&ctx, "USENET_PASS"), Some(typed.clone()));
        assert_eq!(line(&ctx, "INDEXER_APIKEY"), None);
        assert_eq!(line(&ctx, ADMIN), None);
        assert_eq!(journal(&ctx).len(), 1);
    }
    assert!(store::set(&env(&ctx), ADMIN, &kept).is_ok());
    let read = crate::settings::legacy::overlaid(&ctx, store::read(&env(&ctx)).unwrap_or_default());
    assert_eq!(read.get("USENET_PASS"), Some(kept.as_str()));
    assert_eq!(read.get(ADMIN), None, "a line is not what is held");
}

/// What starting on `ctx` says.
async fn said(ctx: &Ctx) -> Vec<String> {
    let heard = std::sync::Arc::new(lemonfiber_fixtures::heard::Heard::default());
    crate::settings::filing::everything(&ctx.clone().with_narrator(heard.clone())).await;
    heard.said()
}

/// The run that finds such a line says so once, and again only where the line or the stored
/// one has changed since; it never says either value.
#[tokio::test]
async fn a_differing_line_is_told_of_once_for_each_value_and_never_by_its_value() {
    let (kept, typed, again) = (value("kept"), value("typed"), value("again"));
    let ctx = machine("told", &[("USENET_PASS", &typed)]);
    stored(&ctx, "USENET_PASS", &kept);

    assert_eq!(said(&ctx.clone().rehearsing()).await.len(), 1);
    let first = said(&ctx).await;
    assert_eq!(first.len(), 1, "a rehearsal notes nothing");
    let words = first.concat();
    assert!(words.contains("USENET_PASS") && words.contains("the stored one is in force"));
    assert!(words.contains("lemonfiber config set USENET_PASS"));
    assert!(![&kept, &typed].iter().any(|one| words.contains(*one)));
    assert!(said(&ctx).await.is_empty());

    assert!(store::set(&env(&ctx), "USENET_PASS", &again).is_ok());
    assert_eq!(said(&ctx).await.len(), 1, "another value was typed");
    assert!(said(&ctx).await.is_empty());

    stored(&ctx, "USENET_PASS", &value("newer"));
    assert_eq!(said(&ctx).await.len(), 1, "another value was stored");
    assert!(store_of(&ctx).has_told());

    assert!(store::unset(&env(&ctx), "USENET_PASS").is_ok());
    assert!(said(&ctx).await.is_empty());
    assert!(!store_of(&ctx).has_told(), "nothing of a line that is gone");
}

/// A run that cannot move a credential names it, with what stood in the way and that none is
/// in force.
#[tokio::test]
async fn a_credential_that_cannot_be_moved_is_named_by_the_run_that_finds_it() {
    let typed = value("typed");
    let ctx = machine("unmoved", &[("USENET_PASS", &typed)]);
    let blocked =
        crate::test_support::blocking(&env(&ctx).with_file_name(crate::config::paths::JOURNAL));

    let words = said(&ctx).await.concat();

    let _ = std::fs::remove_dir_all(&blocked);
    assert!(words.contains("USENET_PASS (none is in force)"));
    assert!(words.contains(crate::config::paths::JOURNAL));
    assert!(!words.contains(&typed));
    assert_eq!(line(&ctx, "USENET_PASS"), Some(typed));
}

/// Each credential typed into the file is named with how the stored one stands to it, where one
/// of them cannot be moved.
#[tokio::test]
async fn each_credential_a_blocked_move_leaves_is_named_with_what_is_in_force() {
    let (kept, typed) = (value("kept"), value("typed"));
    let ctx = machine("left", &[("TZ", "UTC")]);
    assert!(said(&ctx).await.is_empty());
    stored(&ctx, "USENET_PASS", &kept);
    stored(&ctx, "INDEXER_APIKEY", &kept);
    for (key, value) in [
        ("USENET_PASS", &typed),
        ("INDEXER_APIKEY", &kept),
        (ADMIN, &typed),
    ] {
        assert!(store::set(&env(&ctx), key, value).is_ok());
    }
    let blocked =
        crate::test_support::blocking(&env(&ctx).with_file_name(crate::config::paths::JOURNAL));

    let words = said(&ctx).await.concat();

    let _ = std::fs::remove_dir_all(&blocked);
    for named in [
        "USENET_PASS (the stored one, which differs, is in force)".to_owned(),
        "INDEXER_APIKEY (the stored one, which is the same, is in force)".to_owned(),
        format!("{ADMIN} (none is in force)"),
    ] {
        assert!(words.contains(&named), "{named} is not said");
    }
    assert!(![&kept, &typed].iter().any(|one| words.contains(*one)));
}

/// A line whose credential the store holds no longer is not noted as told of.
#[test]
fn nothing_is_noted_of_a_credential_the_store_does_not_hold() {
    let ctx = machine("unheld", &[]);
    stored(&ctx, "INDEXER_APIKEY", &value("kept"));
    let secrets = crate::settings::secrets_at(&ctx).unwrap_or_default();
    let typed = value("typed");

    let untold = super::super::secrets::told(
        &secrets,
        &[("USENET_PASS", &typed)],
        &lemonfiber_fixtures::ports::Chance::cycling(),
    );

    assert!(untold.is_ok_and(|untold| untold.is_empty()));
    assert!(!store_of(&ctx).has_told());
    assert_eq!(store_of(&ctx).value("USENET_PASS"), None);
}

/// Where a stored one could not be noted as told of, it is told again rather than never; an
/// environment file nobody can read is said to be in the way.
#[tokio::test]
async fn what_cannot_be_noted_or_read_is_still_said() {
    let ctx = machine("unnoted", &[("USENET_PASS", &value("typed"))]);
    stored(&ctx, "USENET_PASS", &value("kept"));
    let secrets = crate::settings::secrets_at(&ctx).unwrap_or_default();
    let blocked = crate::test_support::blocking(&secrets);
    for _ in 0..2 {
        assert_eq!(said(&ctx).await.len(), 1);
    }
    let _ = std::fs::remove_dir_all(&blocked);

    assert!(std::fs::remove_file(env(&ctx)).is_ok());
    assert!(std::fs::create_dir_all(env(&ctx)).is_ok());
    assert!(
        said(&ctx)
            .await
            .iter()
            .any(|line| line.contains("could not be moved to lemonfiber's secret store"))
    );
}

#[test]
fn a_rehearsal_or_a_machine_with_no_file_files_nothing() {
    let indexer = value("indexer");
    let ctx = machine("rehearsed", &[("INDEXER_APIKEY", &indexer)]);
    assert!(super::super::filing::credentials(&ctx.clone().rehearsing()).is_ok());
    assert_eq!(line(&ctx, "INDEXER_APIKEY"), Some(indexer));

    let nowhere = a_context().build();
    assert!(super::super::filing::credentials(&nowhere).is_ok());
}

/// A credential lemonfiber records is held in the secret store, read back from there,
/// journalled by its keyed fingerprints, and forgotten the same way.
#[test]
fn a_recorded_credential_is_held_in_the_store_and_journalled_keyed() {
    let (first, second) = (value("first"), value("second"));
    let ctx = machine("recorded", &[(ADMIN, &second)]);
    let record = |value: &str| {
        crate::app::targets::record_secret(&ctx, ADMIN, value, crate::seed::OPERATION)
    };

    assert!(record(&first).is_ok() && record(&second).is_ok());

    assert_eq!(
        crate::app::targets::recorded_secret(&ctx, ADMIN),
        Some(second.clone())
    );
    assert_eq!(line(&ctx, ADMIN), None, "never the environment file");
    let store = store_of(&ctx);
    let last = journal(&ctx).pop().map(|change| change.kind);
    assert_eq!(
        last,
        Some(Kind::Secret {
            name: ADMIN.to_owned(),
            from: "minted".to_owned(),
            previous: store.keyed(&first),
            current: store.keyed(&second),
            filed: None,
        })
    );
    assert!(!raw_journal(&ctx).contains(&first) && !raw_journal(&ctx).contains(&second));

    let pending = format!("{ADMIN}{}", crate::config::PENDING_SUFFIX);
    assert!(crate::app::targets::forget_secret(&ctx, &pending, "x").is_ok());
    assert_eq!(
        journal(&ctx).len(),
        2,
        "forgetting nothing journals nothing"
    );
    assert!(crate::app::targets::forget_secret(&ctx, ADMIN, crate::seed::OPERATION).is_ok());
    assert_eq!(crate::app::targets::recorded_secret(&ctx, ADMIN), None);
    let forgot = journal(&ctx).pop().map(|change| change.kind);
    assert!(matches!(
        forgot,
        Some(Kind::Secret {
            current: None,
            previous: Some(_),
            ..
        })
    ));
}

/// A name that is no credential is neither recorded in the secret store nor forgotten from
/// it, since nothing reading that name would look there.
#[test]
fn a_name_that_is_no_credential_is_not_recorded_as_a_secret() {
    let ctx = machine("uncredentialed", &[("TZ", "UTC")]);

    let recorded = crate::app::targets::record_secret(&ctx, "TZ", "UTC", crate::seed::OPERATION);
    let forgotten = crate::app::targets::forget_secret(&ctx, "TZ", crate::seed::OPERATION);

    for refused in [recorded, forgotten] {
        assert!(matches!(
            refused,
            Err(store::Failure::NotWritten { reason, .. }) if reason.contains("TZ")
        ));
    }
    assert_eq!(store_of(&ctx).value("TZ"), None);
    assert_eq!(
        line(&ctx, "TZ").as_deref(),
        Some("UTC"),
        "the setting stays"
    );
}

#[test]
fn only_a_credential_is_held_as_a_secret() {
    use crate::settings::legacy::held_as;
    assert_eq!(held_as("INDEXER_APIKEY").as_deref(), Some("INDEXER_APIKEY"));
    assert_eq!(held_as("USENET_PASS").as_deref(), Some("USENET_PASS"));
    assert_eq!(
        held_as(crate::credential::VPN_PRIVATE_KEY).as_deref(),
        Some("gluetun:wireguard-key")
    );
    assert_eq!(held_as(ADMIN).as_deref(), Some(ADMIN));
    let pending = format!("LIBRARY_CURATE_TV_API_KEY{}", crate::config::PENDING_SUFFIX);
    assert_eq!(held_as(&pending), Some(pending.clone()));
    let pending = format!("USENET_PASS{}", crate::config::PENDING_SUFFIX);
    assert_eq!(held_as(&pending), Some(pending.clone()));
    assert_eq!(
        held_as("KOMGA_TOKEN_SECRET").as_deref(),
        Some("KOMGA_TOKEN_SECRET"),
        "a value a plugin's recipe captured, where an earlier release kept it"
    );
    assert_eq!(
        crate::settings::legacy::source_of("KOMGA_TOKEN_SECRET"),
        crate::settings::Source::Recipe
    );
    for setting in [
        "USENET_USER",
        "MEMBER_KEYS",
        "TZ",
        "VPN_COUNTRIES",
        "PENDING",
    ] {
        assert_eq!(held_as(setting), None, "{setting}");
    }
}

/// The secret store alone answers for a credential: a copy an earlier release left in the
/// environment file is never read, filed or not, except by a rehearsal, which reads what
/// filing would keep.
#[test]
fn the_store_alone_answers_for_a_credential_and_a_line_is_read_only_as_filing_would_keep_it() {
    let (held, stale) = (value("held"), value("stale"));
    let ctx = machine("answered", &[("INDEXER_APIKEY", &stale), (ADMIN, &stale)]);
    crate::test_support::held_secret(&env(&ctx), "INDEXER_APIKEY", &held);

    assert_eq!(
        crate::app::targets::recorded_secret(&ctx, "INDEXER_APIKEY"),
        Some(held.clone())
    );
    assert_eq!(
        crate::app::targets::recorded_secret(&ctx, ADMIN),
        None,
        "one no run has filed yet is not read where it is"
    );
    assert_eq!(
        crate::app::targets::recorded_secret(&ctx.clone().rehearsing(), ADMIN),
        Some(stale.clone()),
        "a rehearsal reads it as filing would keep it"
    );
    assert_eq!(
        crate::app::targets::recorded_secret(&ctx.clone().rehearsing(), "INDEXER_APIKEY"),
        Some(held.clone()),
        "and filing keeps nothing over what the store holds"
    );
    let file = store::read(&env(&ctx)).unwrap_or_default();
    assert_eq!(
        crate::settings::legacy::answered(&crate::settings::Stores::beside(&env(&ctx)), file)
            .get("INDEXER_APIKEY"),
        Some(held.as_str()),
        "what every reader of the name is handed"
    );
}

/// Entering a credential at `lemonfiber config` holds it in the secret store, journalled
/// keyed, and takes the copy an earlier release left in the environment file away.
#[test]
fn a_credential_entered_is_held_in_the_store_and_its_old_line_goes() {
    let ctx = machine("entered", &[("USENET_PASS", "stale")]);
    let entered = value("entered");
    let entering = crate::settings::legacy::Entering {
        operation: crate::settings::OPERATION,
        stamp: Instant::from_seconds(1),
        at: 1,
        random: &lemonfiber_fixtures::ports::Chance::cycling(),
    };
    let told = std::cell::RefCell::new(Vec::new());

    let kept = crate::settings::legacy::entered(
        &env(&ctx),
        ("USENET_PASS", &entered),
        &entering,
        &|changes| {
            told.borrow_mut().extend(changes.iter().cloned());
            Ok(())
        },
    );

    assert!(kept.is_some_and(|kept| kept.is_ok()));
    let store = store_of(&ctx);
    assert_eq!(store.value("USENET_PASS"), Some(entered.as_str()));
    assert_eq!(line(&ctx, "USENET_PASS"), None);
    let kinds: Vec<Kind> = told
        .into_inner()
        .into_iter()
        .map(|change| change.kind)
        .collect();
    assert_eq!(
        kinds,
        [Kind::Secret {
            name: "USENET_PASS".to_owned(),
            from: "operator".to_owned(),
            previous: None,
            current: store.keyed(&entered),
            filed: None,
        }]
    );
    assert!(
        crate::settings::legacy::entered(&env(&ctx), ("TZ", "UTC"), &entering, &|_| Ok(()))
            .is_none()
    );
}
