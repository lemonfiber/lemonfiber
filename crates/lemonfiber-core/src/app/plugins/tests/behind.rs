//! A plugin installed at another copy than the one this build ships: named, trusted as the
//! release that shipped it left it, and brought along by an update of the stack.

use super::embedding::unmoved;
use super::fetching::{Serving, from_git};
use super::*;
use crate::plugin::Installed;
use crate::plugin::first_party::{EMBEDDED, FirstParty, TRUSTED, behind, holds};
use crate::test_support::aged;
use crate::update::run::moving::{reading, taken_alone};

/// The plugin installed.
const PART: &str = "jellyfin";

/// The approval its install asks for.
const RENDER: &str = "render@jellyfin";

/// A machine with [`PART`] installed from this build and then recorded as `change` makes it
/// at the newest copy an earlier release shipped.
async fn machine(name: &str, change: impl Fn(&mut Installed)) -> Ctx {
    let serving = Arc::new(Serving::listing("", MANIFEST));
    let ctx = unmoved(name, &serving);
    let installed = report(from_git(&ctx, PART).await).and_then(|one| one.install);
    assert_eq!(installed.map(|one| one.recorded), Some(true));
    aged(&ctx, PART, change);
    ctx
}

/// The plugin as `ctx` records it.
fn recorded(ctx: &Ctx) -> Option<Installed> {
    crate::app::plugins::read_or_empty(ctx)
        .installed()
        .iter()
        .find(|one| one.plugin == PART)
        .cloned()
}

/// What an update of the stack `ctx` runs has on offer of [`PART`].
async fn offered(ctx: &Ctx) -> Vec<crate::app::plugins::MoveOffered> {
    let manifest = ctx
        .stack
        .checked_manifest(ctx.today())
        .unwrap_or_else(|_| unreachable!("the carried stack reads"));
    crate::app::plugins::moving_in::on_offer(ctx, &manifest)
        .await
        .into_iter()
        .filter(|one| one.plugin == PART)
        .collect()
}

/// It is first-party still, on offer at the version and release it came from, and an update
/// brings it to this build's copy as one operation, asking again for nothing approved.
#[tokio::test]
async fn a_plugin_from_an_earlier_release_is_trusted_and_an_update_brings_it_along() {
    let ctx = machine("behind-updated", |_| ()).await;
    let was = recorded(&ctx);
    assert!(
        was.as_ref()
            .is_some_and(|one| holds(TRUSTED, one) && !holds(EMBEDDED, one))
    );
    let release = was
        .as_ref()
        .and_then(behind)
        .and_then(|behind| behind.release);
    let on_offer = offered(&ctx).await;
    assert_eq!(
        on_offer
            .iter()
            .map(|one| (one.from.clone(), one.shipped_in.as_deref()))
            .collect::<Vec<_>>(),
        vec![(was.map(|one| one.version), release)]
    );
    assert!(release.is_some());

    let read = reading(&ctx, on_offer).await;
    assert!(
        read.iter()
            .all(|one| one.approvals.is_empty() && one.taking.is_empty()),
        "{read:?}"
    );
    assert!(
        read.iter()
            .all(|one| one.standing == vec![RENDER.to_owned()])
    );
    let moved = taken_alone(&ctx, &read, &[]).await;

    assert!(
        matches!(moved.as_slice(), [one] if one.taken && one.from.is_some()),
        "{moved:?}"
    );
    assert!(recorded(&ctx).is_some_and(|one| holds(EMBEDDED, &one)));
    assert!(offered(&ctx).await.is_empty());
}

/// Where the installed copy carries the number this build's does, the update is offered and
/// reported from the release it runs.
#[tokio::test]
async fn a_copy_of_the_same_number_is_updated_from_the_release_it_runs() {
    let ctx = machine("behind-one-number", |_| ()).await;
    let number = lemonfiber_bundled::PINNED
        .iter()
        .find(|one| one.first_party.plugin == PART)
        .and_then(|one| lemonfiber_plugin::Manifest::from_toml(one.copy).ok())
        .map(|one| one.plugin.version)
        .unwrap_or_default();
    aged(&ctx, PART, |one| {
        number.clone_into(&mut one.version);
        for placed in one.services.iter_mut().filter(|one| one.fronts.is_none()) {
            "10.0.0".clone_into(&mut placed.tag);
        }
    });
    let from = Some(format!("{number} (Jellyfin 10.0.0)"));

    let on_offer = offered(&ctx).await;
    let read = reading(&ctx, on_offer.clone()).await;
    let stated = crate::update::run::moving::stated(on_offer, &read);
    let moved = taken_alone(&ctx, &read, &[]).await;

    assert!(
        matches!(stated.as_slice(), [one] if one.from == from),
        "{stated:?}"
    );
    assert!(
        matches!(moved.as_slice(), [one] if one.taken && one.from == from),
        "{moved:?}"
    );
}

/// What the new copy asks for that was not approved for the old one is asked apart from the
/// update's yes, and the plugin stays at its copy without it.
#[tokio::test]
async fn an_approval_the_installed_copy_was_never_given_is_asked_for() {
    let ctx = machine("behind-asking", |one| {
        for placed in &mut one.services {
            placed.shape = None;
        }
    })
    .await;
    let read = reading(&ctx, offered(&ctx).await).await;
    assert!(
        read.iter()
            .all(|one| one.approvals == vec![RENDER.to_owned()] && one.standing.is_empty()),
        "{read:?}"
    );

    let refused = taken_alone(&ctx, &read, &[]).await;
    let stayed = recorded(&ctx);
    let given = taken_alone(&ctx, &read, &[RENDER.to_owned()]).await;

    assert!(
        matches!(refused.as_slice(), [one] if one
        .why
        .as_ref()
        .is_some_and(|why| {
            let why = why.why();
            why.starts_with("its update asks for") && why.contains(RENDER)
        })),
        "{refused:?}"
    );
    assert!(stayed.is_some_and(|one| !holds(EMBEDDED, &one)));
    assert!(matches!(given.as_slice(), [one] if one.taken), "{given:?}");
}

/// A new copy whose proofs do not hold is put back: the plugin stays at the copy it was at,
/// and why is said.
#[tokio::test]
async fn an_update_that_does_not_hold_leaves_the_plugin_at_its_copy() {
    let ctx = machine("behind-unheld", |_| ())
        .await
        .with_http(Fake::silent());
    let was = recorded(&ctx);

    let read = reading(&ctx, offered(&ctx).await).await;
    let moved = taken_alone(&ctx, &read, &[]).await;

    assert!(
        matches!(moved.as_slice(), [one] if !one.taken && one
            .why
            .as_ref()
            .is_some_and(|why| why.why().starts_with("its update was put back"))),
        "{moved:?}"
    );
    assert_eq!(recorded(&ctx), was);
}

/// Each service whose upstream moves with the plugin is said beside its update, and is no
/// step of the stack's own.
#[tokio::test]
async fn a_version_a_service_moves_to_is_said_of_its_plugin_and_not_of_the_stack() {
    let ctx = machine("behind-stepping", |one| {
        for placed in one.services.iter_mut().filter(|one| one.fronts.is_none()) {
            "10.0.0".clone_into(&mut placed.tag);
        }
    })
    .await;

    let read = reading(&ctx, offered(&ctx).await).await;
    let walked_back = |read: &[crate::update::run::moving::Read]| -> Vec<bool> {
        let steps = read.iter().flat_map(|one| &one.changes);
        steps.map(|step| !step.irreversible).collect()
    };
    assert_eq!(walked_back(&read), vec![true]);
    crate::test_support::settings_recorded(&ctx, &[("LEMONFIBER_PLUGIN_UNDO_DAYS", "0")]);
    let unkept = reading(&ctx, offered(&ctx).await).await;
    assert_eq!(walked_back(&unkept), vec![false]);
    let steps: Vec<(String, String)> = read
        .iter()
        .flat_map(|one| &one.changes)
        .map(|step| (step.service.clone(), step.current.clone()))
        .collect();
    let stack = [PART, "sonarr"]
        .into_iter()
        .filter_map(|service| crate::update::change(service, "1.0.0", "2.0.0"))
        .collect();
    let apart = crate::update::run::moving::apart(&ctx, stack);

    assert_eq!(steps, vec![(PART.to_owned(), "10.0.0".to_owned())]);
    assert_eq!(
        apart.into_iter().map(|one| one.service).collect::<Vec<_>>(),
        vec!["sonarr".to_owned()]
    );
}

/// A copy an earlier release shipped is trusted where it is installed and installs nothing:
/// a tree of a pinned id that is not this build's copy is refused.
#[test]
fn an_earlier_copy_is_never_one_to_install() {
    let earlier: Option<FirstParty> = TRUSTED
        .iter()
        .copied()
        .find(|one| one.plugin == PART && !EMBEDDED.contains(one));
    let mut would = crate::test_support::an_installed(PART, Vec::new());
    let named = earlier.map(|one| {
        one.manifest.clone_into(&mut would.manifest);
        one.tree.clone_into(&mut would.tree);
    });

    assert!(named.is_some());
    assert!(holds(TRUSTED, &would));
    let refused = crate::app::plugins::pinning::as_trusted(&would, EMBEDDED);
    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(crate::error::codes::plugin::ANOTHER_SOURCE)
    );
}
