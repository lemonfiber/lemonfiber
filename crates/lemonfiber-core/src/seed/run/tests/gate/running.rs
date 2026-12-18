//! Whether the stack runs the request gate it declares: a gate nothing installed brought,
//! guarding nothing installed, is passed over, and every other is asked.

use super::*;

/// The fillers of `stack(true)` with `installed` and each of its curators moved, the gate
/// installed by nothing.
fn ungated(
    installed: impl IntoIterator<Item = crate::plugin::Installed>,
    at: &std::path::Path,
) -> crate::wiring::Fillers {
    let installed: Vec<_> = installed
        .into_iter()
        .chain(curators_moved(&stack(true)))
        .collect();
    fillers_trusting(
        stack(true),
        &installed,
        at,
        crate::plugin::first_party::EMBEDDED,
    )
}

/// A gate the stack declares where no plugin installed brought it nor the request service it
/// guards is one it does not run: it is asked nothing and handed no route, beside a media
/// server or with none, and every key filed under its name is revoked, since nothing holds
/// it.
#[tokio::test]
async fn a_gate_nothing_installed_is_asked_nothing_and_holds_no_key() {
    let http = serving(&["stale"], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx("gate-uninstalled", true, CURATORS, None, http.clone());
    let fillers = ungated(media::moved(), &at);
    let server = crate::app::targets::MediaServer::of(&fillers);

    let beside =
        super::super::super::gate::seed_gate_routes(&ctx, &stack(true), &fillers, server.as_ref())
            .await;
    let alone =
        super::super::super::gate::seed_gate_routes(&ctx, &stack(true), &fillers, None).await;

    assert_eq!(
        beside.into_iter().map(|one| one.state).collect::<Vec<_>>(),
        vec![State::Wired]
    );
    assert_eq!(revoked(&http), vec!["stale".to_owned()]);
    assert!(alone.is_empty(), "{alone:?}");
    assert!(gate.routes().is_empty());
}

/// A gate an installed request service stands behind, or one recorded as installed that
/// does not answer, beside a request service installed or still the stack's own, is still
/// the stack's: the routes it was not handed are said as not settled, never passed over.
#[tokio::test]
async fn a_gate_installed_or_guarding_an_installed_request_service_is_never_passed_over() {
    let http = serving(&[], "fresh", true, true);
    let (ctx, at, gate) = gate_ctx("gate-required", true, CURATORS, None, http.clone());
    let guarding = ungated(moved_parts(), &at);
    let installed = routed_at(stack(true), &at);
    let unmoved: Vec<_> = media::moved()
        .into_iter()
        .chain(curators_moved(&stack(true)))
        .collect();
    let installed_alone = guarded_beside(stack(true), &unmoved, &at);
    let unanswered = ctx.clone().with_http(serving(&[], "fresh", true, true));

    for (fillers, ctx) in [
        (&guarding, &ctx),
        (&installed, &unanswered),
        (&installed_alone, &unanswered),
    ] {
        let wirings =
            super::super::super::gate::seed_gate_routes(ctx, &stack(true), fillers, None).await;
        assert!(
            !wirings.is_empty() && wirings.iter().all(|one| !one.state.is_settled()),
            "{wirings:?}"
        );
    }
    assert!(gate.routes().is_empty());
}
