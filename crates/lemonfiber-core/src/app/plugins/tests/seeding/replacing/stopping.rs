//! A replacement stopping the service whose settings hold the key while it writes them, since
//! the service reads them only as it starts and may write them as it stops.

use std::sync::Mutex;

use lemonfiber_ports::process::Failure;

use super::*;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::Runner;
use lemonfiber_fixtures::support::Reporting;

/// What the upstream's settings held as the engine was told each thing.
pub(super) type Told = Arc<Mutex<Vec<(&'static str, String)>>>;

/// A context the seeded plugin is installed into, its upstream as `lifecycle` beside its
/// running adapter, with the key it minted.
pub(super) async fn beside(name: &str, lifecycle: Lifecycle) -> (Ctx, String) {
    let (mut ctx, key) = installed(name).await;
    standing(&mut ctx, lifecycle);
    (ctx, key)
}

/// `ctx`'s upstream as `lifecycle` beside its running adapter.
fn standing(ctx: &mut Ctx, lifecycle: Lifecycle) {
    ctx.seams.engine = Arc::new(
        Reporting::holding(&["komga-adapter"], Lifecycle::Running, Health::Healthy)
            .publishing(&[("komga-adapter", "127.0.0.1", 8080)])
            .alongside(Reporting::holding(&["komga"], lifecycle, Health::Healthy)),
    );
}

/// `ctx`'s engine noting what the upstream's settings hold as it is told to stop and to
/// start, the upstream writing `leaving` into them as it stops where it writes anything.
pub(super) fn noting(ctx: &mut Ctx, leaving: Option<String>) -> Told {
    let told = Told::default();
    let at = starting_of(ctx);
    let (stopping, starting) = (Arc::clone(&told), Arc::clone(&told));
    let (stops, starts) = (at.clone(), at);
    ctx.seams.runner = Arc::new(
        Recording::answering(Ok(spoke("")))
            .on("stop", move || {
                note(&stopping, "stop", &stops);
                if let Some(text) = &leaving {
                    let _ = std::fs::write(&stops, text);
                }
            })
            .on("up", move || note(&starting, "up", &starts)),
    );
    told
}

/// Note in `told` that `what` was told while the file at `at` held what it holds.
fn note(told: &Told, what: &'static str, at: &Path) {
    if let Ok(mut told) = told.lock() {
        told.push((what, read(at)));
    }
}

/// Everything `told` noted, in order.
pub(super) fn noted(told: &Told) -> Vec<(&'static str, String)> {
    told.lock()
        .iter()
        .flat_map(|told| told.iter().cloned())
        .collect()
}

/// Whether `rotation` replaced the key.
fn is_replaced(rotation: Option<&Rotation>) -> bool {
    rotation.is_some_and(|rotation| matches!(rotation.settled, Settled::Unchecked { .. }))
}

#[tokio::test(start_paused = true)]
async fn a_running_service_is_stopped_before_its_settings_are_written_and_started_after() {
    let (mut ctx, before) = beside("seeded-stopped", Lifecycle::Running).await;
    let told = noting(&mut ctx, None);

    let rotated = rotating(&ctx).await;

    assert!(is_replaced(rotated.as_ref()), "{rotated:?}");
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    assert_eq!(
        noted(&told),
        vec![("stop", settled(&before)), ("up", settled(&after))]
    );
}

#[tokio::test(start_paused = true)]
async fn a_running_service_whose_file_holds_nothing_but_the_key_is_given_the_new_one() {
    let name = "seeded-stopped-sole";
    let mut ctx = seeding(name);
    let source = shipped(name);
    let _ = std::fs::write(
        source.join("config/komga/api-key"),
        "{{secret:upstream-key}}",
    );
    let _ = installing(&ctx, &source).await;
    let before = minted(&ctx).unwrap_or_default();
    let at = stack_of(&ctx).join("config/komga/api-key");
    assert_eq!(read(&at), before);
    standing(&mut ctx, Lifecycle::Running);

    let rotated = rotating(&ctx).await;

    assert!(is_replaced(rotated.as_ref()), "{rotated:?}");
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    assert_eq!(read(&at), after);
}

#[tokio::test(start_paused = true)]
async fn what_a_service_writes_into_its_settings_as_it_stops_is_kept_around_the_new_key() {
    let (mut ctx, before) = beside("seeded-stopped-writing", Lifecycle::Running).await;
    let _ = noting(
        &mut ctx,
        Some(format!("{}  theme: dark\n", settled(&before))),
    );

    let rotated = rotating(&ctx).await;

    assert!(is_replaced(rotated.as_ref()), "{rotated:?}");
    let after = minted(&ctx).unwrap_or_default();
    assert_eq!(
        read(&starting_of(&ctx)),
        format!("{}  theme: dark\n", settled(&after))
    );
}

#[tokio::test(start_paused = true)]
async fn a_service_whose_line_goes_as_it_stops_is_started_again_and_the_old_key_kept() {
    let (mut ctx, before) = beside("seeded-stopped-lineless", Lifecycle::Running).await;
    let lineless = "server:\n  port: 25600\n";
    let told = noting(&mut ctx, Some(lineless.to_owned()));

    let rotated = rotating(&ctx).await;

    assert!(
        refusal(rotated.as_ref()).is_some_and(|said| said.contains("application.yml")),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(
        noted(&told),
        vec![("stop", settled(&before)), ("up", lineless.to_owned())]
    );
}

#[tokio::test(start_paused = true)]
async fn a_service_the_engine_will_not_stop_keeps_the_old_key() {
    let absent = || {
        Err(Failure::NotFound {
            program: "docker".to_owned(),
        })
    };
    for (answer, says) in [
        (Ok(engine_refused("busy")), "would not stop them: busy"),
        (absent(), "docker"),
    ] {
        let (mut ctx, before) = beside("seeded-unstopped", Lifecycle::Running).await;
        ctx.seams.runner = Keyed::answering(vec![("stop", answer)], Ok(spoke("")));

        let rotated = rotating(&ctx).await;

        assert!(
            refusal(rotated.as_ref()).is_some_and(|said| said.contains(says)),
            "{says}: {rotated:?}"
        );
        assert_eq!(minted(&ctx), Some(before.clone()));
        assert_eq!(read(&starting_of(&ctx)), settled(&before));
    }
}

#[tokio::test(start_paused = true)]
async fn a_service_that_does_not_start_again_is_named_with_what_starts_it_and_the_new_key_held() {
    let (mut ctx, before) = beside("seeded-unstarted", Lifecycle::Running).await;
    let runner: Arc<dyn Runner> =
        Keyed::answering(vec![("up", Ok(engine_refused("no room")))], Ok(spoke("")));
    ctx.seams.runner = runner;

    let rotated = rotating(&ctx).await;

    assert!(is_replaced(rotated.as_ref()), "{rotated:?}");
    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
    assert!(
        rotated.is_some_and(|rotation| rotation.consumers.iter().any(|one| {
            one.consumer == "komga"
                && matches!(&one.reach, Reach::Failed { detail }
                    if detail.why().contains("no room")
                        && detail.why().contains("lemonfiber up --service komga starts it"))
        })),
        "the service left down was not named"
    );
}

/// An engine that can no longer be run leaves the service down as one that refuses does.
#[tokio::test(start_paused = true)]
async fn a_service_whose_start_finds_no_engine_is_left_named_with_what_starts_it() {
    let (mut ctx, before) = beside("seeded-engineless", Lifecycle::Running).await;
    ctx.seams.runner = Keyed::answering(
        vec![("stop", Ok(spoke("")))],
        Err(Failure::NotFound {
            program: "docker".to_owned(),
        }),
    );

    let rotated = rotating(&ctx).await;

    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    assert_eq!(read(&starting_of(&ctx)), settled(&after));
    assert!(
        rotated
            .as_ref()
            .is_some_and(|rotation| rotation.consumers.iter().any(|one| {
                one.consumer == "komga"
                    && matches!(&one.reach, Reach::Failed { detail }
                        if detail.why().contains("lemonfiber up --service komga starts it"))
            })),
        "{rotated:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_service_that_is_not_running_is_written_the_new_key_and_not_started() {
    let (mut ctx, _) = beside("seeded-already-stopped", Lifecycle::Exited).await;
    let told = noting(&mut ctx, None);

    let rotated = rotating(&ctx).await;

    assert!(is_replaced(rotated.as_ref()), "{rotated:?}");
    assert_eq!(
        read(&starting_of(&ctx)),
        settled(&minted(&ctx).unwrap_or_default())
    );
    assert_eq!(noted(&told), Vec::new());
}

#[tokio::test]
async fn a_rehearsed_replacement_names_the_service_it_would_stop_and_stops_nothing() {
    let (mut ctx, before) = beside("seeded-stop-rehearsed", Lifecycle::Running).await;
    let told = noting(&mut ctx, None);
    ctx.dry_run = true;

    let rotated = rotating(&ctx).await;

    assert!(
        rotated.as_ref().is_some_and(|rotation| matches!(
            &rotation.settled,
            Settled::Rehearsed { detail, .. } if detail.contains("stop komga for the while")
        )),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before));
    assert_eq!(noted(&told), Vec::new());
}

#[tokio::test]
async fn a_key_is_not_replaced_where_what_runs_cannot_be_read() {
    let (mut ctx, before) = beside("seeded-unread", Lifecycle::Running).await;
    ctx.seams.engine = Arc::new(Reporting::absent());
    let told = noting(&mut ctx, None);

    let rotated = rotating(&ctx).await;

    assert!(
        refusal(rotated.as_ref()).is_some_and(|said| said.contains("what runs could not be read")),
        "{rotated:?}"
    );
    assert_eq!(minted(&ctx), Some(before.clone()));
    assert_eq!(read(&starting_of(&ctx)), settled(&before));
    assert_eq!(noted(&told), Vec::new());
}

#[tokio::test]
async fn a_rehearsed_replacement_says_what_runs_could_not_be_read() {
    let (mut ctx, _) = beside("seeded-unread-rehearsed", Lifecycle::Running).await;
    ctx.seams.engine = Arc::new(Reporting::absent());
    ctx.dry_run = true;

    let rotated = rotating(&ctx).await;

    assert!(
        rotated.as_ref().is_some_and(|rotation| matches!(
            &rotation.settled,
            Settled::Rehearsed { detail, .. }
                if detail.contains("would replace nothing, since what runs could not be read")
        )),
        "{rotated:?}"
    );
}

/// A context the plugin whose upstream reads its key from its environment alone is installed
/// into, running, with the key it minted.
pub(super) async fn environment_alone(name: &str) -> (Ctx, String) {
    let mut ctx = seeding(name);
    let at = shipped(name);
    let _ = std::fs::write(at.join("config/komga/application.yml"), "komga: {}\n");
    let _ = std::fs::write(
        at.join("plugin.toml"),
        seeded().replacen(
            "config_path = \"/app/data\"\n",
            "config_path = \"/app/data\"\n\n[service.env]\nKOMGA_KEY = { secret = \"upstream-key\" }\n",
            1,
        ),
    );
    let _ = installing(&ctx, &at).await;
    ctx.seams.engine = Arc::new(Reporting::holding(
        &["komga"],
        Lifecycle::Running,
        Health::Healthy,
    ));
    let before = minted(&ctx).unwrap_or_default();
    (ctx, before)
}

/// Where the upstream's secrets file is written.
fn secrets_file(ctx: &Ctx) -> PathBuf {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    env.with_file_name("env").join("komga.env")
}

/// `ctx`'s engine gone once the upstream's secrets file no longer holds `value`.
pub(super) fn leaving_once_written(ctx: &mut Ctx, value: &str) {
    let (file, value) = (secrets_file(ctx), value.to_owned());
    ctx.seams.engine = Arc::new(lemonfiber_fixtures::support::Switched {
        before: Arc::clone(&ctx.seams.engine),
        after: Arc::new(Reporting::absent()),
        switched: Box::new(move || !read(&file).contains(&value)),
    });
}

#[tokio::test(start_paused = true)]
async fn a_service_not_known_to_run_once_its_file_is_written_is_never_said_to_hold_the_new_key() {
    let (mut ctx, before) = environment_alone("seeded-unseen").await;
    leaving_once_written(&mut ctx, &before);

    let rotated = rotating(&ctx).await;

    let after = minted(&ctx).unwrap_or_default();
    assert_ne!(after, before);
    assert!(read(&secrets_file(&ctx)).contains(&after));
    assert!(
        matches!(
            reach(rotated.as_ref(), "komga"),
            Some(Reach::Failed { detail })
                if detail.why().contains("may still run on the old value")
                    && detail.why().contains("lemonfiber up --service komga starts it")
        ),
        "{rotated:?}"
    );
}
