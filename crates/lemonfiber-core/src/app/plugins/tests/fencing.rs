//! A plugin whose service is fenced or held inside the stack, installed where the engine
//! has not yet been asked whether its containers hold a fence's rules, what its host's
//! addresses are, or the subnet of any network the plugin brings.

use lemonfiber_fixtures::proving::Proving;

use super::*;
use crate::ports::program::Program;

/// What the engine says of a registry's rate limit.
const LIMITED: &str = "error from registry: retry-after: 871.419µs, allowed: 44000/minute";

/// The proving manifest, its service fenced.
fn fenced() -> String {
    PROVING.replacen(
        "config_path = \"/app/data\"\n",
        "config_path = \"/app/data\"\nnetwork     = { fenced = true }\n",
        1,
    )
}

/// The proving manifest, its service held inside the stack.
fn held_inside() -> String {
    PROVING.replacen(
        "config_path = \"/app/data\"\n",
        "config_path = \"/app/data\"\nnetwork     = { internal = true }\n",
        1,
    )
}

/// A machine the fenced plugin installs into, its engine running the fence as `program`
/// answers.
fn machine(name: &str, program: &Arc<Proving>) -> Ctx {
    proving(
        name,
        Arc::new(Recording::answering(Ok(spoke("")))),
        answering(200),
    )
    .with_program(Arc::clone(program) as Arc<dyn Program>)
}

#[tokio::test]
async fn an_install_asks_the_engines_host_its_addresses_and_writes_the_fence_beside_it() {
    let name = "fenced-installed";
    let program = crate::test_support::fencing::alone();
    let ctx = machine(name, &program);

    let outcome = installing(&ctx, &source(name, &fenced())).await;

    assert_eq!(counted(outcome), Some(1));
    let asked: Vec<Vec<String>> = program.asked().iter().map(|run| run.args.clone()).collect();
    assert!(
        asked.starts_with(&[
            vec![crate::app::project::FENCE_PROBED.to_owned()],
            vec![crate::app::project::FENCE_ASKED.to_owned()],
        ]),
        "{asked:?}"
    );
    let written = std::fs::read_to_string(stack_of(&ctx).join(crate::project::FILE));
    assert!(
        written
            .as_deref()
            .is_ok_and(|text| text.contains("komga-fence")
                && text.contains("network_mode: service:komga-fence")),
        "{written:?}"
    );
}

#[tokio::test]
async fn an_install_holding_its_service_inside_the_stack_hands_the_fence_the_networks_it_brings() {
    let name = "held-inside-installed";
    let program = crate::test_support::fencing::alone();
    let ctx = machine(name, &program);
    let held = stack_of(&ctx).join(crate::fence::NETWORKS_HELD);
    assert!(!held.exists());

    let outcome = installing(&ctx, &source(name, &held_inside())).await;

    assert_eq!(counted(outcome), Some(1));
    let networks = std::fs::read_to_string(&held).unwrap_or_default();
    let own = crate::fence::answered(&networks)
        .into_iter()
        .find(|(declared, _)| declared.contains("komga-fence"))
        .map(|(_, answered)| crate::fence::networks([&answered]));
    let written = std::fs::read_to_string(stack_of(&ctx).join(crate::project::FILE));
    assert!(
        own.as_deref()
            .is_some_and(|own| written.as_deref().is_ok_and(|text| {
                text.contains("network_mode: service:komga-fence")
                    && text.contains(crate::fence::NETWORKS)
                    && text.contains(own)
            })),
        "{own:?} {networks} {written:?}"
    );
}

#[tokio::test]
async fn an_install_whose_fenced_service_cannot_be_fenced_is_refused_before_it_starts() {
    let name = "fenced-unaddressed";
    let ctx = machine(name, &Proving::unreachable());

    let outcome = installing(&ctx, &source(name, &fenced())).await;

    let detail = outcome
        .as_ref()
        .err()
        .and_then(|problem| problem.detail.clone())
        .unwrap_or_default();
    assert_eq!(
        refusal(outcome),
        crate::error::codes::stack::SERVICE_UNFENCED.to_string()
    );
    assert!(
        detail.contains("containers were not shown to hold") && detail.contains("was not asked"),
        "{detail}"
    );
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

#[tokio::test]
async fn an_install_whose_image_covers_the_waiting_program_is_refused_and_records_nothing() {
    let name = "fenced-covered";
    let program = crate::test_support::fencing::alone();
    let images = lemonfiber_fixtures::pulled::Pulled::leading(&[("/app/data", "/lemonfiber")]);
    let ctx = machine(name, &program).with_images(images);

    let refused = installing(&ctx, &source(name, &fenced())).await.err();

    let refused = refused.as_ref();
    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::stack::SERVICE_UNFENCED)
    );
    assert!(
        refused.is_some_and(|problem| problem.summary.contains("leads /app/data")
            && problem
                .remedies
                .iter()
                .all(|remedy| remedy.action.contains("an image without that link"))),
        "{refused:?}"
    );
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

#[tokio::test]
async fn an_install_on_an_engine_mapping_its_containers_users_is_refused_naming_that_and_the_cure()
{
    let name = "fenced-mapped";
    let program = Proving::commanded(
        vec![(
            crate::app::project::FENCE_PROBED,
            Proving::exited(0, crate::fence::HOLDS),
        )],
        Err(crate::ports::program::Unran::Refused {
            reason: "cannot share the host's network namespace when user namespaces are enabled"
                .to_owned(),
        }),
    );
    let ctx = machine(name, &program);

    let refused = installing(&ctx, &source(name, &fenced())).await.err();

    let refused = refused.as_ref();
    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::stack::SERVICE_UNFENCED)
    );
    assert!(
        refused
            .and_then(|problem| problem.detail.as_deref())
            .is_some_and(|said| said.contains("(userns-remap)")),
        "{refused:?}"
    );
    let remedies = refused.map(|problem| {
        problem
            .remedies
            .iter()
            .map(|remedy| remedy.action.as_str())
            .collect::<Vec<_>>()
    });
    assert_eq!(remedies, Some(vec![crate::fence::asking::UNMAPPED]));
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

#[tokio::test]
async fn an_install_on_an_engine_whose_containers_cannot_hold_the_rules_is_refused_naming_why() {
    let name = "fenced-unheld";
    let program = Proving::exiting(
        1,
        "nft refused the ruleset: Error: Operation not permitted\n",
    );
    let ctx = machine(name, &program);

    let outcome = installing(&ctx, &source(name, &fenced())).await;

    let refused = outcome.as_ref().err();
    let detail = refused
        .and_then(|problem| problem.detail.clone())
        .unwrap_or_default();
    assert_eq!(
        refusal(outcome),
        crate::error::codes::stack::SERVICE_UNFENCED.to_string()
    );
    assert!(
        detail.contains("komga is fenced")
            && detail.contains("cannot hold the nftables rules a fence installs")
            && detail.contains("Operation not permitted"),
        "{detail}"
    );
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// An install whose fence no try fetches for the registry's rate limit is refused with that
/// beneath it, having waited for the image once.
#[tokio::test(start_paused = true)]
async fn an_install_whose_fence_a_registry_keeps_refusing_says_the_rate_limit_beneath() {
    let name = "fenced-limited";
    let program = Proving::answering(Err(crate::ports::program::Unran::Unfetched {
        reason: LIMITED.to_owned(),
    }));
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let mut ctx = machine(name, &program);
    ctx.narrator = heard.clone();

    let outcome = installing(&ctx, &source(name, &fenced())).await;

    assert_eq!(
        super::proving::beneath(outcome),
        (
            crate::error::codes::stack::SERVICE_UNFENCED.to_string(),
            crate::error::codes::life::PULL_THROTTLED.to_string()
        )
    );
    let waits = heard.said();
    let again = waits.iter().filter(|said| said.contains("tries again"));
    assert_eq!(again.count(), 3, "{waits:?}");
    assert_eq!(counted(reading(&ctx).await), Some(0));
}

/// An install one of whose fences cannot be written for its id being taken is refused for that
/// alone, though a registry's rate limit kept the fence of another of its services back.
#[tokio::test(start_paused = true)]
async fn an_install_whose_fences_name_is_taken_says_no_rate_limit_beneath() {
    let name = "fenced-taken";
    let program = Proving::answering(Err(crate::ports::program::Unran::Unfetched {
        reason: LIMITED.to_owned(),
    }));
    let ctx = machine(name, &program);
    let manifest = fenced().replace(
        "\n[[proof]]",
        r#"
[[service]]
id          = "komga-fence"
name        = "Komga fence"
image       = "example.invalid/komga-fence"
digest      = "sha256:6f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "enhancing"

[[service]]
id          = "komga-reader"
name        = "Komga reader"
image       = "example.invalid/komga-reader"
digest      = "sha256:7f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "enhancing"
network     = { fenced = true }

[[proof]]
service = "komga""#,
    );

    let outcome = installing(&ctx, &source(name, &manifest)).await;

    let detail = outcome
        .as_ref()
        .err()
        .and_then(|problem| problem.detail.clone())
        .unwrap_or_default();
    assert_eq!(
        super::proving::beneath(outcome),
        (
            crate::error::codes::stack::SERVICE_UNFENCED.to_string(),
            String::new()
        )
    );
    assert!(detail.contains("named komga-fence"), "{detail}");
    assert!(program.asked().len() >= 4, "{:?}", program.asked());
}
