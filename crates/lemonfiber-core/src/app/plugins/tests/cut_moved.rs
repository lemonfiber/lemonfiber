//! A move over a service that ran before, cut off before it was done: the one from before runs on
//! or comes back where the new one never ran, and nothing runs where it did or where nothing tells.

use super::cut_short::{carried, returned, started, stopped, written};
use super::embedding::unmoved;
use super::fetching::{from_git, Serving};
use super::offline::watching;
use super::*;
use crate::app::plugins::cut_off::unfinished;
use crate::app::{Command, Outcome};
use crate::plugin::Installed;
use crate::ports::docker::{Container, Engine as _, Health, Lifecycle};
use crate::settings::before::{Begun, Stood};
use crate::test_support::Reporting;

/// The part moved over the stack's own service of its id.
const PART: &str = "audiobookshelf";

/// The engine's id of the container that ran before the move.
const BEFORE: &str = "before";

/// Each act that brings a stack back.
const WAYS: [&str; 3] = ["up", "seed", "login"];

/// When the move began.
const AT: crate::instant::Instant = crate::instant::Instant::from_seconds(100);

/// What the move records.
fn moved() -> Installed {
    let mut would = carried(PART);
    would.installed_at = Some(AT);
    would
}

/// The container of [`PART`] the engine calls `id`, in `lifecycle`.
async fn container(id: &str, lifecycle: Lifecycle) -> Vec<Container> {
    let engine = Reporting::holding(&[PART], lifecycle, Health::Healthy);
    let mut held = engine.list("lemonfiber").await.unwrap_or_default();
    for one in &mut held {
        one.id = id.to_owned();
    }
    held
}

/// A machine whose engine holds `held`, where a move over [`BEFORE`], which ran, was cut off.
fn cut_off(name: &str, serving: &Arc<Serving>, held: Vec<Container>) -> Ctx {
    let mut ctx = unmoved(name, serving);
    ctx.seams.runner = serving.clone();
    ctx.seams.engine = Arc::new(Reporting::of(held));
    let at = crate::settings::before::record_of(&ctx, PART).unwrap_or_default();
    assert!(std::fs::create_dir_all(at.parent().unwrap_or(&at)).is_ok());
    let begun = Begun {
        installed: moved(),
        stood: Some(vec![Stood {
            id: BEFORE.to_owned(),
            service: PART.to_owned(),
            ran: true,
        }]),
    };
    assert!(std::fs::write(&at, serde_json::to_vec(&begun).unwrap_or_default()).is_ok());
    journal(
        &ctx,
        Change {
            at: AT,
            operation: crate::plugin::owner(PART),
            target: at.display().to_string(),
            kind: crate::journal::Kind::Made {
                path: at.display().to_string(),
            },
        },
    );
    ctx
}

/// Bring the stack at `ctx` back by `way`: what it said of [`PART`], where it says any of it.
async fn brought(ctx: &Ctx, way: &str) -> Option<String> {
    let said = match way {
        "up" => {
            let every = Command::Up {
                forms: Vec::new(),
                offer: None,
            };
            match crate::app::dispatch(every, ctx).await {
                Ok(Outcome::Lifecycle(report)) => report.first.opened,
                _ => Vec::new(),
            }
        }
        "seed" => crate::seed::run::seed(ctx, false)
            .await
            .map(|report| report.wirings)
            .unwrap_or_default(),
        _ => {
            returned(ctx).await;
            return None;
        }
    };
    let ours = said
        .into_iter()
        .filter(|one| one.connection.to_lowercase().starts_with(PART));
    Some(ours.map(|one| format!("{one:?}")).collect())
}

/// Whether the engine was asked on `serving` to do `verb` with the container it calls `id`.
fn asked_of(serving: &Serving, verb: &str, id: &str) -> bool {
    let mut ran = serving.ran().into_iter();
    ran.any(|argv| argv.iter().any(|word| word == verb) && argv.iter().any(|word| word == id))
}

/// Whether a start would hold [`PART`] back at `ctx`, which publishes it on this machine alone.
fn held_back(ctx: &Ctx) -> bool {
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the shipped stack is read");
    };
    let text = crate::app::project::current(ctx, &manifest, &[]).text;
    let (profiles, ports) = written(&text, PART);
    assert!(ports.iter().all(|port| port.starts_with("127.0.0.1:")));
    profiles.first().map(String::as_str) == Some(crate::project::WAITING)
}

/// **The service that ran before a move that was cut off runs on**, the act saying so and how the
/// move is made; and one the cut stopped is started again as it was.
#[tokio::test(start_paused = true)]
async fn the_service_from_before_a_move_that_was_cut_off_runs_on() {
    for way in WAYS {
        for lifecycle in [Lifecycle::Running, Lifecycle::Exited] {
            let serving = watching();
            let held = container(BEFORE, lifecycle).await;
            let ctx = cut_off(&format!("moved-on-{way}-{lifecycle:?}"), &serving, held);

            let said = brought(&ctx, way).await;

            let ran = serving.ran();
            assert!(!asked_of(&serving, "stop", BEFORE), "{way}: {ran:?}");
            assert!(!asked_of(&serving, "rm", BEFORE), "{way}: {ran:?}");
            let again = lifecycle == Lifecycle::Exited;
            assert_eq!(asked_of(&serving, "start", BEFORE), again, "{way}: {ran:?}");
            assert!(unfinished(&ctx).is_empty(), "{way}");
            assert!(!held_back(&ctx), "{way}");
            assert!(
                said.as_deref().is_none_or(|said| said.contains("cut off")
                    && said.contains("lemonfiber plugin install audiobookshelf")),
                "{way}: {said:?}"
            );
        }
    }
}

/// **A new one that took the place of the one before and never ran is taken off**, and the move put
/// back whole, so the next start runs the one from before.
#[tokio::test(start_paused = true)]
async fn a_move_cut_off_before_the_new_one_ran_is_put_back() {
    for way in WAYS {
        let serving = watching();
        let held = container("new", Lifecycle::Created).await;
        let ctx = cut_off(&format!("moved-back-{way}"), &serving, held);

        let said = brought(&ctx, way).await;

        let ran = serving.ran();
        let removed = ran.iter().any(|argv| argv.iter().any(|word| word == "rm"));
        assert!(removed, "{way}: {ran:?}");
        assert!(unfinished(&ctx).is_empty(), "{way}");
        assert!(!held_back(&ctx), "{way}");
        assert!(
            said.as_deref().is_none_or(|said| said.contains("cut off")),
            "{way}: {said:?}"
        );
    }
}

/// **A new one that ran is stopped and nothing starts in its place**, and so is whatever stands
/// where nothing tells which it is, both ways on said.
#[tokio::test(start_paused = true)]
async fn a_move_cut_off_once_the_new_one_ran_is_stopped() {
    for way in WAYS {
        for both in [false, true] {
            let serving = watching();
            let mut held = container("id-audiobookshelf", Lifecycle::Running).await;
            if both {
                held.extend(container(BEFORE, Lifecycle::Running).await);
            }
            let ctx = cut_off(&format!("moved-over-{way}-{both}"), &serving, held);

            let said = brought(&ctx, way).await;

            let ran = serving.ran();
            assert!(stopped(&serving, PART), "{way}: {ran:?}");
            assert_eq!(asked_of(&serving, "stop", BEFORE), both, "{way}: {ran:?}");
            assert!(!started(&serving, PART), "{way}: {ran:?}");
            assert!(unfinished(&ctx).contains(PART), "{way}");
            assert!(held_back(&ctx), "{way}");
            assert!(
                said.as_deref()
                    .is_none_or(|said| said.contains("lemonfiber undo")
                        && said.contains("lemonfiber plugin install audiobookshelf")),
                "{way}: {said:?}"
            );
        }
    }
}

/// **An install made again after a move that was cut off once the new one ran, and refused,
/// starts nothing in its place**: the one before the move ran, and what lies there may be what
/// the new one made of it.
#[tokio::test(start_paused = true)]
async fn an_install_refused_after_a_move_that_was_cut_off_leaves_the_one_before_it_stopped() {
    let serving = watching();
    let mut held = container("new", Lifecycle::Running).await;
    let beside = Reporting::holding(&["sonarr"], Lifecycle::Running, Health::Healthy);
    held.extend(beside.list("lemonfiber").await.unwrap_or_default());
    let ctx = cut_off("moved-again-refused", &serving, held);

    let install = report(from_git(&ctx, PART).await).and_then(|one| one.install);

    assert_eq!(install.map(|one| one.recorded), Some(false));
    let ran = serving.ran();
    let holds = |argv: &[String], verb: &str| argv.iter().any(|word| word == verb);
    let taken_off = ran.iter().rposition(|argv| holds(argv, "rm"));
    let started_again = ran
        .iter()
        .rposition(|argv| holds(argv, "up") && argv.last().map(String::as_str) == Some(PART));
    assert!(taken_off.is_some(), "{ran:?}");
    assert!(started_again < taken_off, "{ran:?}");
    assert!(unfinished(&ctx).contains(PART));
    assert!(held_back(&ctx));
}
