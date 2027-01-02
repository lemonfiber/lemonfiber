//! The images a new version starts on are fetched while what it stands in place of still runs.

use std::sync::Arc;

use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::{Keyed, Recording, refused as engine_refused, spoke};

use super::super::{
    PROVING, answering, installing, journalled, on, project_of, proving, reading, refused, source,
    stack_of, updating,
};
use super::keeping::{EARLIER, held, kept, machine, updated};
use super::{PINNED, REPINNED, next};
use crate::app::Ctx;

/// What a registry says that is asked too often.
const LIMITED: &str = "error from registry: retry-after: 29.087µs, allowed: 44000/minute";

/// The image the plugin runs, by `digest`.
fn image(ctx: &Ctx, digest: &str) -> String {
    let held = crate::app::plugins::read_or_empty(ctx);
    let placed = held
        .installed()
        .first()
        .and_then(|one| one.services.first());
    placed.map_or_else(String::new, |one| format!("{}@{digest}", one.image))
}

/// Every command `ran` asked that carries one of `words`.
fn asking<'a>(ran: &'a [Vec<String>], words: &[&str]) -> Vec<&'a Vec<String>> {
    ran.iter()
        .filter(|argv| argv.iter().any(|word| words.contains(&word.as_str())))
        .collect()
}

/// A registry that keeps the new version's image back for its rate limit is waited out as a
/// start waits, and the installed version runs all the while and after: no container of it is
/// stopped or taken away, and nothing is written that has to be undone.
#[tokio::test(start_paused = true)]
async fn an_update_whose_image_a_registry_keeps_back_stops_nothing() {
    let ctx = machine("fetch-limited").await;
    let here = image(&ctx, PINNED);
    let mut ctx = ctx.with_images(Pulled::identifying(&[(here.as_str(), "id")]));
    let runner = Keyed::answering(vec![("pull", Ok(engine_refused(LIMITED)))], Ok(spoke("")));
    ctx.seams.runner = runner.clone();
    let project = std::fs::read_to_string(project_of(&ctx)).ok();
    let changes = journalled(&ctx).len();

    let outcome = updating(&ctx, &source("fetch-limited-next", &next())).await;

    let (code, said) = refused(outcome);
    assert_eq!(code, crate::error::codes::life::PULL_THROTTLED.to_string());
    assert!(
        said.contains("Nothing was stopped: kiosk still runs 1.2.0"),
        "{said}"
    );
    let ran = runner.seen();
    assert_eq!(asking(&ran, &["pull"]).len(), 4, "{ran:?}");
    let touching = asking(&ran, &["stop", "rm", "down", "up", "restart"]);
    assert!(touching.is_empty(), "{touching:?}");
    assert_eq!(on(&ctx).await.as_deref(), Some("1.2.0"));
    assert_eq!(held(&ctx).as_deref(), Some(EARLIER));
    assert_eq!(kept(&ctx), Vec::<String>::new());
    assert_eq!(std::fs::read_to_string(project_of(&ctx)).ok(), project);
    assert_eq!(journalled(&ctx).len(), changes);
}

/// A registry whose server keeps failing a layer of the new version's image is asked again as a
/// start asks it, and the refusal says so while the installed version runs on.
#[tokio::test(start_paused = true)]
async fn an_update_whose_layer_a_registry_keeps_failing_is_tried_again_and_stops_nothing() {
    let failing = "unknown: failed to copy: httpReadSeeker: failed open: unexpected status from GET request to https://registry-1.docker.io/v2/valkey/valkey/blobs/sha256:cd29c206750d: 502 Bad Gateway";
    let ctx = machine("fetch-failing").await;
    let here = image(&ctx, PINNED);
    let mut ctx = ctx.with_images(Pulled::identifying(&[(here.as_str(), "id")]));
    let runner = Keyed::answering(vec![("pull", Ok(engine_refused(failing)))], Ok(spoke("")));
    ctx.seams.runner = runner.clone();
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    ctx.narrator = heard.clone();

    let outcome = updating(&ctx, &source("fetch-failing-next", &next())).await;

    let problem = outcome.err();
    assert_eq!(
        problem.as_ref().map(|one| one.code),
        Some(crate::error::codes::stack::CONTAINER_NOT_RENEWED)
    );
    assert!(problem.and_then(|one| one.detail).is_some_and(|said| {
        said.contains("502 Bad Gateway") && said.contains("lemonfiber tried 4 times")
    }));
    let ran = runner.seen();
    assert_eq!(asking(&ran, &["pull"]).len(), 4, "{ran:?}");
    let waits = heard.said();
    let waits = waits.iter().filter(|said| said.contains("tries again"));
    assert_eq!(waits.count(), 3);
    let touching = asking(&ran, &["stop", "rm", "down", "up", "restart"]);
    assert!(touching.is_empty(), "{touching:?}");
}

/// With every image here no registry is asked, and one that is not is fetched by its digest
/// before the installed version's container goes.
#[tokio::test]
async fn an_update_fetches_only_an_image_that_is_not_here_and_before_it_stops_anything() {
    for (name, digests) in [
        ("fetch-here", &[PINNED, REPINNED][..]),
        ("fetch-missing", &[PINNED][..]),
    ] {
        let ctx = machine(name).await;
        let here: Vec<String> = digests.iter().map(|one| image(&ctx, one)).collect();
        let here: Vec<(&str, &str)> = here
            .iter()
            .map(|one| (one.as_str(), "image-kiosk"))
            .collect();
        let mut ctx = ctx.with_images(Pulled::identifying(&here));
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        ctx.seams.runner = runner.clone();
        let fetching = format!("pull {}", image(&ctx, REPINNED));

        let done = updated(&ctx, name).await;

        assert_eq!(done.map(|one| one.install.recorded), Some(true));
        let ran: Vec<String> = runner.seen().iter().map(|argv| argv.join(" ")).collect();
        let at = |word: &str| ran.iter().position(|one| one.contains(word));
        if digests.contains(&REPINNED) {
            assert_eq!(at("pull "), None, "{ran:?}");
        } else {
            assert!(
                at(&fetching).is_some() && at(&fetching) < at(" rm "),
                "{ran:?}"
            );
        }
    }
}

/// An install whose image cannot be fetched writes nothing and takes no container away, so
/// what it was to stand in place of runs on.
#[tokio::test]
async fn an_install_whose_image_cannot_be_fetched_writes_and_stops_nothing() {
    let runner = Keyed::answering(
        vec![("pull", Ok(engine_refused("manifest unknown")))],
        Ok(spoke("")),
    );
    let ctx = proving("fetch-install", runner.clone(), answering(200))
        .with_images(Pulled::holding(Vec::new()));

    let outcome = installing(&ctx, &source("fetch-install", PROVING)).await;

    let (code, said) = refused(outcome);
    assert_eq!(
        code,
        crate::error::codes::stack::CONTAINER_NOT_RENEWED.to_string()
    );
    assert!(
        said.contains("Nothing was installed, and nothing was stopped."),
        "{said}"
    );
    let ran = runner.seen();
    let touching = asking(&ran, &["stop", "rm", "down", "up", "restart"]);
    assert!(touching.is_empty(), "{touching:?}");
    assert!(journalled(&ctx).is_empty());
    assert!(!crate::plugin::configuration(&stack_of(&ctx), "kiosk").exists());
    assert_eq!(super::super::counted(reading(&ctx).await), Some(0));
}

/// A plugin installed under the very id of the stack's own service it stands in place of
/// takes nothing of that service away where its image cannot be fetched.
#[tokio::test]
async fn a_move_in_place_whose_image_cannot_be_fetched_leaves_the_service_of_its_id_running() {
    let name = "fetch-in-place";
    let serving = Arc::new(super::super::fetching::Serving::listing("", PROVING));
    let mut ctx = super::super::embedding::unmoved(name, &serving);
    let runner = Keyed::answering(
        vec![("pull", Ok(engine_refused("manifest unknown")))],
        Ok(spoke("")),
    );
    ctx.seams.runner = runner.clone();

    let outcome = super::super::fetching::from_git(&ctx, "jellyfin").await;

    let (code, said) = refused(outcome);
    assert_eq!(
        code,
        crate::error::codes::stack::CONTAINER_NOT_RENEWED.to_string()
    );
    assert!(said.contains("nothing was stopped"), "{said}");
    let ran = runner.seen();
    assert_eq!(asking(&ran, &["pull"]).len(), 1, "{ran:?}");
    let touching = asking(&ran, &["stop", "rm", "down", "up", "restart"]);
    assert!(touching.is_empty(), "{touching:?}");
    assert!(journalled(&ctx).is_empty());
    assert!(
        crate::app::plugins::read_or_empty(&ctx)
            .installed()
            .is_empty()
    );
}
