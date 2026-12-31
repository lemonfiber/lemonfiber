//! The gate's routes handed to it again once what is installed has moved: over the bundle's
//! own gate, request service and media server, as the record of what is installed names them.

use super::*;
use crate::app::targets::project_directory;
use crate::model::Unsettled;
use crate::seed::run::reinstalled;
use crate::test_support::adapted;

/// What the step the gate's routes are held in is called where it did not come through.
const STEP: &str = "The request gate's routes";

/// The parts recorded as installed here.
const RECORDED: [&str; 3] = ["request-gate", "seerr", media::PLUGIN];

/// The media server at the release before a major, and at the one after it.
const BEFORE: &str = "10.11.11";
const AFTER: &str = "12.4";

/// The media server's route as the gate holds it, forwarding to `majors`.
fn media_route(majors: &[u32]) -> Gated {
    let mut route = gated_route("jellyfin", None, "kept");
    route.address = media_server_svc_network_url();
    route.majors = majors.to_vec();
    route
}

/// A machine on which each of [`RECORDED`] is installed, the media server at `tag` and asked
/// as its administrator where `administered`, and `gate` is the request gate, in `lifecycle`.
fn recorded(
    name: &str,
    (tag, administered): (&str, bool),
    gate: Gate,
    lifecycle: crate::ports::docker::Lifecycle,
) -> (Ctx, Arc<Gate>, Arc<Fake>) {
    let http = serving(&["kept"], "fresh", true, true);
    let (mut ctx, _, gate) = gate_ctx_beside(name, administered, &[], gate, http.clone());
    let project = project_directory(&ctx.stack, None).unwrap_or_default();
    let key = crate::plugin::key_file(&project, crate::app::gating::SERVICE);
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&project));
    assert!(std::fs::write(&key, crate::test_support::CONTRACTED_KEY).is_ok());
    let mut register = crate::plugin::Register::empty();
    for mut part in adapted::installed_parts() {
        if !RECORDED.contains(&part.plugin.as_str()) {
            continue;
        }
        for placed in &mut part.services {
            if placed.service == media::PLUGIN {
                tag.clone_into(&mut placed.tag);
            }
        }
        assert!(register.record(part).is_ok());
    }
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let contract = register
        .installed()
        .iter()
        .flat_map(|part| &part.services)
        .find(|placed| placed.service == crate::app::gating::SERVICE)
        .and_then(crate::plugin::Placed::contract_port)
        .unwrap_or_default();
    ctx.seams.engine = Arc::new(
        lemonfiber_fixtures::support::Reporting::holding(
            &[crate::app::gating::SERVICE],
            lifecycle,
            crate::ports::docker::Health::Healthy,
        )
        .publishing(&[(crate::app::gating::SERVICE, "127.0.0.1", contract)])
        .alongside(media::running()),
    );
    (ctx, gate, http)
}

/// What the gate's step left among `left`, by why and by the command that tries it again.
fn of_the_gate(left: &[Unsettled]) -> Vec<(String, Option<&str>)> {
    left.iter()
        .filter(|one| one.step == STEP)
        .map(|one| (one.why.why(), one.remedy.detail.as_deref()))
        .collect()
}

/// **A media server moved across a major is reached through the gate as soon as the move is
/// done**, under the key the gate holds already, and one moved back is as well.
#[tokio::test]
async fn a_media_server_moved_across_a_major_is_forwarded_to_at_once() {
    use crate::ports::docker::Lifecycle::Running;

    for (name, tag, from, to) in [
        ("gate-follows-an-update", AFTER, 10, 12),
        ("gate-follows-an-undo", BEFORE, 12, 10),
    ] {
        let held = Gate::admitting(vec![media_route(&[from])]);
        let (ctx, gate, http) = recorded(name, (tag, true), held, Running);

        let left = reinstalled(&ctx, crate::seed::run::Addresses::Brought)
            .await
            .unsettled;

        assert_eq!(of_the_gate(&left), Vec::new(), "{left:?}");
        assert_eq!(route(&gate, "jellyfin"), Some(media_route(&[to])));
        assert!(!minted_on(&http) && revoked(&http).is_empty());
    }
}

/// A gate that was handed no route yet, before the first seed, is handed none by an install,
/// and one that does not run is asked nothing.
#[tokio::test]
async fn a_gate_with_no_route_yet_or_that_does_not_run_is_left_as_it_is() {
    use crate::ports::docker::Lifecycle::{Exited, Running};

    for (name, routes, lifecycle) in [
        ("gate-unhanded", Vec::new(), Running),
        ("gate-stopped", vec![media_route(&[10])], Exited),
    ] {
        let held = Gate::admitting(routes.clone());
        let (ctx, gate, http) = recorded(name, (AFTER, true), held, lifecycle);

        let left = reinstalled(&ctx, crate::seed::run::Addresses::Brought)
            .await
            .unsettled;

        assert_eq!(of_the_gate(&left), Vec::new(), "{left:?}");
        assert_eq!(gate.routes(), routes);
        assert!(!minted_on(&http));
    }
}

/// **What keeps the gate from following is said**: a media server that cannot be asked as its
/// administrator, and a gate that does not say what it holds or does not take its routes.
#[tokio::test]
async fn routes_that_could_not_follow_are_said_with_what_tries_them_again() {
    use crate::ports::docker::Lifecycle::Running;

    for (name, administered, refused, why) in [
        (
            "gate-unadministered",
            false,
            None,
            "cannot be asked as its administrator",
        ),
        ("gate-silent", true, Some("admitted"), ""),
        (
            "gate-refusing-its-routes",
            true,
            Some("admit"),
            "could not be handed to the request gate",
        ),
    ] {
        let held = Gate::admitting(vec![media_route(&[10])]);
        let held = refused.iter().fold(held, |held, one| held.refusing(&[one]));
        let (ctx, gate, _) = recorded(name, (AFTER, administered), held, Running);

        let left = reinstalled(&ctx, crate::seed::run::Addresses::Brought)
            .await
            .unsettled;

        let said = of_the_gate(&left);
        assert!(
            matches!(said.as_slice(), [(said, Some("lemonfiber seed"))]
                if !said.is_empty() && said.contains(why)),
            "{name}: {left:?}"
        );
        assert_eq!(gate.routes(), vec![media_route(&[10])], "{name}");
    }
}
