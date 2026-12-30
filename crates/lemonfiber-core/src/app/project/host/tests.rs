use std::sync::Arc;

use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::pulled::Pulled;
use lemonfiber_fixtures::support::Reporting;

use super::{guards_asked, guards_unasked};
use crate::app::Ctx;
use crate::project::Guarded;
use crate::test_support::egress::{guard, sheltering, GUARD as GUARDING};

/// A guard's image nothing was asked about.
const GUARD: &str =
    "docker.io/guard/guard@sha256:aa1d000000000000000000000000000000000000000000000000000000000000";

/// A machine with a client inside its guard's network and an engine that answers what one
/// needs, and the runs that engine was asked for.
fn machine(name: &str) -> (Ctx, Arc<Proving>) {
    let program = Proving::fencing();
    let ctx = sheltering(name, Reporting::absent())
        .with_images(Pulled::holding(Vec::new()))
        .with_program(Arc::clone(&program) as Arc<dyn crate::ports::program::Program>);
    (ctx, program)
}

/// What the project of `ctx`'s stack holds inside another's network.
fn guarded(ctx: &Ctx) -> Guarded {
    let Ok(manifest) = ctx.stack.manifest() else {
        unreachable!("the embedded stack reads");
    };
    let register = crate::app::plugins::read_or_empty(ctx);
    super::super::guarded(ctx, &manifest, register.installed())
}

#[tokio::test]
async fn what_a_service_inside_a_guard_needs_is_asked_until_it_is_kept_and_then_no_more() {
    let (ctx, program) = machine("guards-asked");
    let inside = guarded(&ctx).inside;
    assert!(!inside.is_empty());

    assert_eq!(guards_unasked(&ctx).await, None);

    let starts = super::super::starts_answered(&ctx);
    assert!(inside.keys().all(|image| starts.contains_key(image)));
    let asked = program.asked().len();
    assert!(asked > 0);
    assert_eq!(guards_asked(&ctx, &guarded(&ctx)).await, None);
    assert_eq!(program.asked().len(), asked);
}

#[tokio::test]
async fn a_path_or_a_guard_not_asked_about_is_asked() {
    let (ctx, _) = machine("guards-asked-further");
    assert_eq!(guards_unasked(&ctx).await, None);

    let mut further = guarded(&ctx);
    for paths in further.inside.values_mut() {
        paths.insert("/further".to_owned());
    }
    assert_eq!(guards_asked(&ctx, &further).await, Some(Ok(())));
    assert_eq!(guards_asked(&ctx, &further).await, None);

    further.lasting.push(GUARD.to_owned());
    assert_eq!(guards_asked(&ctx, &further).await, Some(Ok(())));
    assert_eq!(guards_asked(&ctx, &further).await, None);
}

/// What a restart of the client is refused with on `ctx`'s machine.
async fn restarting(ctx: &Ctx) -> String {
    crate::settings::restarting::restarted(ctx, &["client".to_owned()])
        .await
        .unwrap_or_default()
}

#[tokio::test]
async fn a_restart_says_why_a_service_inside_a_guard_could_not_be_held_back() {
    let (ctx, _) = machine("guards-unasked");
    let ctx = ctx.with_images(Pulled::unreachable("the engine is away"));
    let why = guards_unasked(&ctx).await.unwrap_or_default();
    assert!(why.contains("the engine is away"), "{why}");

    let waiting = restarting(&ctx).await;
    assert!(
        waiting.contains("until the operator gives what it needs") && !waiting.contains(&why),
        "{waiting}"
    );

    let mut register = crate::app::plugins::read_or_empty(&ctx);
    assert!(register.record(guard()).is_ok());
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let chosen = format!(
        "{}={GUARDING}",
        lemonfiber_contract::capabilities::network::egress::CAPABILITY
    );
    assert!(crate::config::store::set(&env, crate::wiring::FILLS_KEY, &chosen).is_ok());

    let unasked = restarting(&ctx).await;
    assert!(
        unasked.contains("client runs only in a closed network") && unasked.contains(&why),
        "{unasked}"
    );
}
