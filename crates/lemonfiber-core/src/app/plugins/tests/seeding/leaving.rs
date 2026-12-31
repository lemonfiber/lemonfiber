//! Undoing an install that both minted a secret and was granted one of another service: neither
//! is left in a file of the plugin's or in a container that runs.

use super::*;
use crate::app::putting_back::{undo, Reversal};

/// The television curator's key, which crosses to the plugin.
const CROSSED: &str = "series-key";

/// What the plugin's secrets file held before the install wrote it.
const LEFT_OVER: &str = "KOMGA_OLD=\"left\"\n";

/// The seeded manifest, its upstream reading the minted key and the curator's from its
/// environment.
fn granted() -> String {
    seeded().replacen(
        "config_path = \"/app/data\"\n",
        "config_path = \"/app/data\"\n\n[service.env]\nKOMGA_KEY = { secret = \"upstream-key\" }\nSONARR_KEY = { secret = \"curator\" }\n",
        1,
    ) + "\n[[secret]]\nid  = \"curator\"\nof  = \"sonarr\"\nfor = \"media.serve\"\nwhy = \"Asks the curator what it holds\"\n"
}

/// Where the upstream's secrets file is written.
fn secrets_file(ctx: &Ctx) -> PathBuf {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    env.with_file_name("env").join("komga.env")
}

/// A context the granted plugin is installed into, its secrets file and its adapter's
/// `upstream.json` there already where `left_over`, its engine answering `runner` from then
/// on; the key it minted and the stamp of the install.
async fn installed(
    name: &str,
    runner: Arc<dyn crate::ports::Runner>,
    left_over: bool,
) -> (Ctx, String, Option<Instant>) {
    let mut ctx = seeding(name);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    crate::test_support::recorded_as(&env, "LIBRARY_CURATE_TV_API_KEY", CROSSED);
    if left_over {
        assert!(crate::config::store::write(&secrets_file(&ctx), LEFT_OVER).is_ok());
        let handed = handed(&ctx);
        let _ = handed.parent().map(std::fs::create_dir_all);
        assert!(std::fs::write(&handed, "{}").is_ok());
    }
    let at = shipped(name);
    let _ = std::fs::write(at.join("plugin.toml"), granted());
    let outcome = installing(&ctx, &at).await;
    assert!(outcome.is_ok(), "{outcome:?}");
    let key = minted(&ctx).unwrap_or_default();
    let held = read(&secrets_file(&ctx));
    assert!(held.contains(&key) && held.contains(CROSSED), "{held}");
    assert!(read(&handed(&ctx)).contains(&key));
    let stamp = journalled(&ctx)
        .into_iter()
        .find(|change| matches!(change.kind, crate::journal::Kind::Granted { .. }))
        .map(|change| change.at);
    assert!(stamp.is_some(), "no grant was journalled");
    ctx.seams.runner = runner;
    (ctx, key, stamp)
}

/// Where the adapter reads its upstream's key.
fn handed(ctx: &Ctx) -> PathBuf {
    stack_of(ctx).join("config/komga-adapter/upstream.json")
}

/// Whether `reversal` says beyond what went back `words` of the plugin.
fn says(reversal: &Reversal, words: &str) -> bool {
    reversal
        .noted
        .iter()
        .any(|one| one.target == "komga" && one.because.why().contains(words))
}

#[tokio::test(start_paused = true)]
async fn an_install_undone_leaves_no_credential_in_its_files_and_no_container_of_it() {
    for (name, left_over) in [("granted-undone", false), ("granted-undone-over", true)] {
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let (ctx, key, stamp) = installed(name, runner.clone(), left_over).await;
        assert!(!runner.ran("rm"), "{name}");

        let undone = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked).await;

        assert!(
            undone.as_ref().is_ok_and(
                |one| says(one, "its containers come off the machine") && one.ended.len() == 1
            ),
            "{name}: {undone:?}"
        );
        assert!(runner.ran("rm"), "{name}: its containers were left running");
        for file in [secrets_file(&ctx), handed(&ctx)] {
            assert_eq!(file.exists(), left_over, "{name}: {}", file.display());
            let held = read(&file);
            assert!(
                !held.contains(&key) && !held.contains(CROSSED),
                "{name}: {held}"
            );
        }
        assert_eq!(minted(&ctx), None, "{name}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_undone_install_whose_containers_stay_says_they_may_still_run() {
    let runner = Keyed::answering(vec![("rm", Ok(engine_refused("busy")))], Ok(spoke("")));
    let (ctx, _, stamp) = installed("granted-undone-stayed", runner, false).await;

    let undone = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(
        undone
            .as_ref()
            .is_ok_and(|one| one.left.iter().any(
                |left| left.target == "komga" && left.because.contains("may still be running")
            )),
        "{undone:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_undo_of_an_install_says_its_containers_come_off_and_takes_none() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (mut ctx, key, stamp) = installed("granted-rehearsed", runner.clone(), false).await;
    ctx.dry_run = true;

    let undone = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(
        undone
            .as_ref()
            .is_ok_and(|one| says(one, "its containers come off the machine")),
        "{undone:?}"
    );
    assert!(!runner.ran("rm"));
    assert_eq!(minted(&ctx), Some(key));
}

#[tokio::test(start_paused = true)]
async fn an_undone_install_names_each_file_it_could_not_clear_and_clears_the_rest() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, key, stamp) = installed("granted-undone-unwritten", runner, true).await;
    let file = secrets_file(&ctx);
    assert!(std::fs::remove_file(&file).is_ok());
    assert!(std::fs::create_dir_all(file.join("kept")).is_ok());

    let undone = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(
        undone.as_ref().is_ok_and(|one| one
            .left
            .iter()
            .any(|left| left.target == file.display().to_string()
                && left.because.contains("may still stand there"))),
        "{undone:?}"
    );
    assert!(!read(&handed(&ctx)).contains(&key));
}

/// The journal goes once the containers are off, so nothing records what went back.
#[tokio::test(start_paused = true)]
async fn an_undo_that_does_not_get_through_still_clears_its_files_and_says_what_came_off() {
    let name = "granted-undone-halfway";
    let quiet = Arc::new(Recording::answering(Ok(spoke(""))));
    let (mut ctx, key, stamp) = installed(name, quiet, true).await;
    let journal = ctx
        .settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(crate::config::paths::JOURNAL))
        .unwrap_or_default();
    ctx.seams.runner = Arc::new(Recording::answering(Ok(spoke(""))).on("rm", move || {
        let _ = std::fs::remove_file(&journal);
        let _ = std::fs::create_dir_all(journal.join("kept"));
    }));

    let refused = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
        .await
        .err();

    assert!(
        refused
            .as_ref()
            .and_then(|problem| problem.detail.as_deref())
            .is_some_and(|said| said.contains("komga: its containers come off the machine")),
        "{refused:?}"
    );
    for file in [secrets_file(&ctx), handed(&ctx)] {
        let held = read(&file);
        assert!(file.exists(), "{}", file.display());
        assert!(!held.contains(CROSSED) && !held.contains(&key), "{held}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_register_that_cannot_be_read_leaves_a_plugins_files_named_uncleared() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, _, _) = installed("granted-uncleared", runner, false).await;
    let going = crate::app::plugins::read(&ctx)
        .ok()
        .and_then(|register| register.holds("komga").cloned());
    assert!(going.is_some());
    assert!(std::fs::write(record_of(&ctx), "{ not a register").is_ok());

    let named: Vec<PathBuf> = going
        .iter()
        .flat_map(|going| crate::settings::files::cleared(&ctx, going, &BTreeSet::new()))
        .map(|(path, _)| path)
        .collect();

    assert_eq!(named, [PathBuf::from("komga")]);
}

#[tokio::test(start_paused = true)]
async fn an_undo_is_refused_before_it_touches_anything_where_the_register_cannot_be_read() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (mut ctx, key, stamp) = installed("granted-undone-unread", runner.clone(), false).await;
    assert!(std::fs::write(record_of(&ctx), "{ not a register").is_ok());
    let before = read(&secrets_file(&ctx));
    let unread = "the record of what is installed could not be read";

    let refused = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
        .await
        .err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| problem.meaning.contains(unread)),
        "{refused:?}"
    );
    assert!(!runner.ran("rm"));
    assert_eq!(minted(&ctx), Some(key));
    assert_eq!(read(&secrets_file(&ctx)), before);

    ctx.dry_run = true;
    let rehearsed = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked).await;
    assert!(
        rehearsed.as_ref().is_ok_and(|one| one
            .noted
            .iter()
            .any(|note| note.because.why().contains(unread))),
        "{rehearsed:?}"
    );
}

/// What a secrets file already there holds: a line the install writes too, one it does not,
/// and one that sets nothing.
const THEIRS: &str = "# kept by hand\nKOMGA_KEY=\"earlier\"\nTZ=UTC\n";

/// A context the granted plugin's install fails in, its engine refusing to start it and
/// running `at_removal` as its containers come off after that, beside a secrets file holding
/// [`THEIRS`]; and what the install came to.
async fn failed(
    name: &str,
    at_removal: impl Fn(&Ctx) -> Box<dyn Fn() + Send + Sync>,
) -> (Ctx, Result<Installs, Box<crate::error::Problem>>) {
    let mut ctx = seeding(name);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    crate::test_support::recorded_as(&env, "LIBRARY_CURATE_TV_API_KEY", CROSSED);
    assert!(crate::config::store::write(&secrets_file(&ctx), THEIRS).is_ok());
    let (removing, file) = (at_removal(&ctx), secrets_file(&ctx));
    let started = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let asked = Arc::clone(&started);
    ctx.seams.runner = Arc::new(
        Recording::answering(Ok(spoke("")))
            .but("up", engine_refused("no room"))
            .on("up", move || {
                assert!(read(&file).contains(CROSSED), "it was not handed over");
                asked.store(true, std::sync::atomic::Ordering::SeqCst);
            })
            .on("rm", move || {
                if started.load(std::sync::atomic::Ordering::SeqCst) {
                    removing();
                }
            }),
    );
    let at = shipped(name);
    let _ = std::fs::write(at.join("plugin.toml"), granted());
    let outcome = installing(&ctx, &at).await;
    (ctx, outcome)
}

/// Everything beside the secrets files that an install kept.
fn kept(ctx: &Ctx) -> Vec<String> {
    std::fs::read_dir(secrets_file(ctx).parent().unwrap_or(Path::new("")))
        .into_iter()
        .flatten()
        .flatten()
        .map(|one| one.file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".before") || name.ends_with(".installing"))
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_failed_install_returns_the_secrets_file_that_was_there_and_keeps_no_copy() {
    let (ctx, outcome) = failed("granted-failed", |_| Box::new(|| {})).await;

    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(read(&secrets_file(&ctx)), THEIRS);
    assert_eq!(kept(&ctx), Vec::<String>::new());
    assert_eq!(minted(&ctx), None);
}

#[tokio::test(start_paused = true)]
async fn a_failed_install_whose_file_cannot_be_returned_says_so_and_keeps_the_copy() {
    let (ctx, outcome) = failed("granted-failed-unreturned", |ctx| {
        let file = secrets_file(ctx);
        Box::new(move || {
            let _ = std::fs::remove_file(&file);
            let _ = std::fs::create_dir_all(file.join("kept"));
        })
    })
    .await;

    let said = outcome.err().map(|problem| format!("{problem:?}"));
    assert!(
        said.as_deref()
            .is_some_and(|said| said.contains("may still stand there")),
        "{said:?}"
    );
    assert_eq!(kept(&ctx), ["komga.env.before"]);
}

#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_failed_install_whose_file_became_a_link_leaves_what_it_leads_to_alone() {
    let elsewhere = lemonfiber_fixtures::scratch::Scratch::new("granted-failed-elsewhere");
    let target = elsewhere.path().join("theirs");
    assert!(std::fs::write(&target, THEIRS).is_ok());
    let (ctx, outcome) = failed("granted-failed-linked", |ctx| {
        let (file, target) = (secrets_file(ctx), target.clone());
        Box::new(move || {
            let _ = std::fs::remove_file(&file);
            let _ = std::os::unix::fs::symlink(&target, &file);
        })
    })
    .await;

    let said = outcome.err().map(|problem| format!("{problem:?}"));
    assert!(
        said.as_deref()
            .is_some_and(|said| said.contains("may still stand there")),
        "{said:?}"
    );
    assert_eq!(read(&target), THEIRS);
    assert_eq!(kept(&ctx), ["komga.env.before"]);
}

#[tokio::test(start_paused = true)]
async fn a_failed_install_whose_register_went_unreadable_says_so() {
    let (_, outcome) = failed("granted-failed-unread", |ctx| {
        let record = record_of(ctx);
        Box::new(move || {
            let _ = std::fs::write(&record, "{ not a register");
        })
    })
    .await;

    let said = outcome.err().map(|problem| format!("{problem:?}"));
    assert!(
        said.as_deref()
            .is_some_and(|said| said.contains("the record of what is installed could not be read")),
        "{said:?}"
    );
}

/// An install stopped before it was recorded and never put back, left as a run that ended
/// there leaves it: the register without it, and what it kept still beside the secrets files.
async fn interrupted(name: &str, runner: Arc<dyn crate::ports::Runner>) -> (Ctx, Option<Instant>) {
    let (ctx, _, stamp) = installed(name, runner, false).await;
    let register = crate::app::plugins::read(&ctx).unwrap_or_default();
    let record = register
        .holds("komga")
        .and_then(|one| serde_json::to_vec(one).ok())
        .unwrap_or_default();
    let at = crate::settings::before::record_of(&ctx, "komga").unwrap_or_default();
    assert!(std::fs::write(&at, record).is_ok());
    let file = secrets_file(&ctx);
    let copy = crate::settings::before::copy_of(&file);
    let held = r#"{"wrote":["KOMGA_KEY","SONARR_KEY"],"held":"TZ=UTC\n"}"#;
    assert!(std::fs::write(&copy, held).is_ok());
    journal(
        &ctx,
        Change {
            at: stamp.unwrap_or_default(),
            operation: crate::plugin::owner("komga"),
            target: copy.display().to_string(),
            kind: crate::journal::Kind::Made {
                path: copy.display().to_string(),
            },
        },
    );
    let _ = std::fs::remove_file(record_of(&ctx));
    (ctx, stamp)
}

#[tokio::test(start_paused = true)]
async fn an_interrupted_install_undone_takes_its_containers_off_from_the_record_it_kept() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, stamp) = interrupted("granted-interrupted", runner.clone()).await;

    let undone = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked).await;

    assert!(undone.is_ok(), "{undone:?}");
    assert!(runner.ran("rm"), "its containers were left running");
    assert!(!read(&secrets_file(&ctx)).contains(CROSSED));
    assert_eq!(kept(&ctx), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn an_interrupted_install_whose_kept_record_cannot_be_read_is_not_undone() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, stamp) = interrupted("granted-interrupted-unread", runner.clone()).await;
    let at = crate::settings::before::record_of(&ctx, "komga").unwrap_or_default();
    assert!(std::fs::write(&at, "{").is_ok());

    let refused = undo(&ctx, stamp, &crate::app::putting_back::Agreed::Unasked)
        .await
        .err();

    assert!(
        refused.as_ref().is_some_and(|problem| problem
            .meaning
            .contains("komga.installing could not be read")),
        "{refused:?}"
    );
    assert!(!runner.ran("rm"));
}

#[tokio::test(start_paused = true)]
async fn an_install_after_an_interrupted_one_returns_what_the_first_found_when_it_fails() {
    let name = "granted-interrupted-again";
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (mut ctx, _) = interrupted(name, runner).await;
    ctx.seams.clock = lemonfiber_fixtures::ports::Stopped::into_today(60);
    ctx.seams.runner = Keyed::answering(vec![("up", Ok(engine_refused("no room")))], Ok(spoke("")));
    let at = shipped(name);
    let _ = std::fs::write(at.join("plugin.toml"), granted());

    let outcome = installing(&ctx, &at).await;

    assert!(outcome.is_err(), "{outcome:?}");
    assert_eq!(read(&secrets_file(&ctx)), "TZ=UTC\n");
    assert_eq!(kept(&ctx), Vec::<String>::new());
}

#[tokio::test(start_paused = true)]
async fn an_install_over_a_secrets_file_it_cannot_read_is_refused_and_leaves_it() {
    let name = "granted-unreadable";
    let ctx = seeding(name);
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    crate::test_support::recorded_as(&env, "LIBRARY_CURATE_TV_API_KEY", CROSSED);
    let file = secrets_file(&ctx);
    assert!(crate::config::store::write_bytes(&file, &[0xff, 0xfe]).is_ok());
    let at = shipped(name);
    let _ = std::fs::write(at.join("plugin.toml"), granted());

    let refused = installing(&ctx, &at).await.err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| format!("{problem:?}").contains("komga.env")),
        "{refused:?}"
    );
    assert_eq!(std::fs::read(&file).ok(), Some(vec![0xff, 0xfe]));
}

#[tokio::test(start_paused = true)]
async fn a_start_takes_away_what_an_install_no_longer_on_the_record_kept() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, _) = interrupted("granted-swept", runner).await;
    let stray = secrets_file(&ctx).with_file_name("gone.env.before");
    assert!(std::fs::write(&stray, "{}").is_ok());

    crate::settings::before::swept(&ctx);

    assert!(!stray.exists());
    assert_eq!(kept(&ctx).len(), 2, "what a run on the record kept stays");
}

/// What an adapter is handed that cannot be written over is named with why.
#[tokio::test(start_paused = true)]
async fn an_adapters_file_that_cannot_be_cleared_is_named_with_why() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, _, _) = installed("granted-unwritable", runner, false).await;
    let going = crate::app::plugins::read(&ctx)
        .ok()
        .and_then(|register| register.holds("komga").cloned());
    let at = handed(&ctx);
    assert!(std::fs::remove_file(&at).is_ok());
    assert!(std::fs::create_dir_all(at.join("kept")).is_ok());

    let named: Vec<bool> = going
        .iter()
        .flat_map(|going| crate::settings::files::cleared(&ctx, going, &BTreeSet::new()))
        .map(|(path, why)| path == at && !why.is_empty())
        .collect();

    assert_eq!(named, [true]);
}

/// A removal that ended once the key and every file lemonfiber wrote were gone leaves the
/// plugin recorded and what its service keeps of its own: the next one takes it to its end,
/// says that directory stays, and the plugin installs again with a key of its own.
#[tokio::test]
async fn a_plugin_left_recorded_without_its_key_and_its_files_is_removed_and_installed_again() {
    let name = "seeded-half-removed";
    let ctx = seeding(name);
    let installed = installing(&ctx, &shipped(name)).await;
    assert!(installed.is_ok(), "{installed:?}");
    let secrets = crate::settings::secrets_at(&ctx).unwrap_or_default();
    assert!(crate::settings::dropped(&secrets, &["komga:upstream-key".to_owned()]).is_ok());
    let config = stack_of(&ctx).join("config");
    assert!(std::fs::remove_dir_all(&config).is_ok());
    assert!(std::fs::create_dir_all(config.join("komga")).is_ok());
    let own = config.join("komga/database.sqlite");
    assert!(std::fs::write(&own, "accounts").is_ok());
    assert!(minted(&ctx).is_none());

    let removed = removing(&ctx, "komga").await;

    assert!(removed.is_ok(), "{removed:?}");
    let removal = removal(removed);
    assert_eq!(removal.as_ref().map(|one| one.removed), Some(true));
    let stays = config.join("komga").display().to_string();
    let is_said = removal.is_some_and(|one| {
        one.went_back.left.is_empty() && one.went_back.noted.iter().any(|one| one.target == stays)
    });
    assert!(is_said, "the directory that stays is named");
    assert_eq!(read(&own), "accounts");
    assert_eq!(counted(reading(&ctx).await), Some(0));
    let again = installing(&ctx, &shipped("seeded-half-removed-again")).await;
    assert!(again.is_ok(), "{again:?}");
    assert!(minted(&ctx).is_some(), "it has a key again");
}
