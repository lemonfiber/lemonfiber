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

/// A context the granted plugin is installed into, its engine answering `runner`, its secrets
/// file and its adapter's `upstream.json` there already where `left_over`; the key it minted
/// and the stamp of the install.
async fn installed(
    name: &str,
    runner: Arc<dyn crate::ports::Runner>,
    left_over: bool,
) -> (Ctx, String, Option<Instant>) {
    let mut ctx = seeding(name);
    ctx.seams.runner = runner;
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
        .any(|one| one.target == "komga" && one.because.contains(words))
}

#[tokio::test(start_paused = true)]
async fn an_install_undone_leaves_no_credential_in_its_files_and_no_container_of_it() {
    for (name, left_over) in [("granted-undone", false), ("granted-undone-over", true)] {
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let (ctx, key, stamp) = installed(name, runner.clone(), left_over).await;
        assert!(!runner.ran("rm"), "{name}");

        let undone = undo(&ctx, stamp).await;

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

    let undone = undo(&ctx, stamp).await;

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

    let undone = undo(&ctx, stamp).await;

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
async fn an_undone_install_whose_secrets_file_cannot_be_written_is_refused_naming_it() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, _, stamp) = installed("granted-undone-unwritten", runner, true).await;
    let file = secrets_file(&ctx);
    assert!(std::fs::remove_file(&file).is_ok());
    assert!(std::fs::create_dir_all(file.join("kept")).is_ok());

    let refused = undo(&ctx, stamp).await.err();

    assert!(
        refused
            .as_ref()
            .is_some_and(|problem| format!("{problem:?}").contains("komga.env")),
        "{refused:?}"
    );
}
