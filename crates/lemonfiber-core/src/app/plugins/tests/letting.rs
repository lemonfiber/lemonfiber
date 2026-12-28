//! A plugin whose service tells the core what happened from behind its fence, installed only
//! where the act approves it.

use super::speaking::{adapting, speaking};
use super::*;
use crate::error::codes::plugin::CORE_UNAPPROVED;
use crate::journal::Kind;
use crate::plugin::{Grant, Source};

/// What approves it.
const APPROVAL: &str = "core@komga";

/// Where the engine publishes the adapter, held by its fence.
const PUBLISHED: [(&str, &str, u16); 2] = [
    ("komga-adapter", "127.0.0.1", 8080),
    ("komga-adapter-fence", "127.0.0.1", 8080),
];

/// The speaking manifest, its adapter held inside the stack.
fn behind_a_fence() -> String {
    speaking().replacen(
        "fronts      = \"komga\"\n",
        "fronts      = \"komga\"\nnetwork     = { internal = true }\n",
        1,
    )
}

fn machine(name: &str) -> Ctx {
    adapting(name, &PUBLISHED, r#"["media.serve@1"]"#)
}

/// Every grant the journal of `ctx` holds.
fn journalled(ctx: &Ctx) -> Vec<(Grant, bool)> {
    crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| {
            journal
                .changes()
                .iter()
                .filter_map(|change| match &change.kind {
                    Kind::Granted { grant, given, .. } => Some((grant.clone(), *given)),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test]
async fn the_reading_names_what_has_to_be_let_through_and_what_approves_it() {
    let name = "letting-read";
    let ctx = machine(name);
    let at = source(name, &behind_a_fence());

    let read = plugins(
        &ctx,
        &install(
            Source::Path(at.to_path_buf()),
            super::super::Consent::default(),
        ),
    )
    .await;

    let install = read.ok().and_then(|read| read.install);
    assert!(
        install.as_ref().is_some_and(|install| {
            !install.recorded
                && install.would.asks_for_the_core().as_deref() == Some(APPROVAL)
                && install.granting.is_empty()
                && install.reaching
                    == [crate::plugin::Reaching {
                        plugin: "komga".to_owned(),
                        approval: APPROVAL.to_owned(),
                        services: vec![crate::plugin::ReachingService {
                            service: "komga-adapter".to_owned(),
                            needs: "media.serve".to_owned(),
                        }],
                    }]
        }),
        "{install:?}"
    );
}

/// **Refused before anything is installed or written**: no file, no record, no journal, and
/// nothing started.
#[tokio::test]
async fn an_install_answering_its_offer_without_the_approval_leaves_nothing() {
    let name = "letting-unapproved";
    let ctx = machine(name);
    let at = source(name, &behind_a_fence());
    let asked = |agreement| {
        install(
            Source::Path(at.to_path_buf()),
            super::super::Consent {
                agreement,
                ..super::super::Consent::default()
            },
        )
    };
    let read = plugins(&ctx, &asked(None)).await;
    let offer = read.ok().and_then(|read| read.agreement);
    assert!(offer.is_some());

    let refused = plugins(&ctx, &asked(offer)).await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(CORE_UNAPPROVED)
    );
    assert!(!record_of(&ctx).exists());
    assert!(!stack_of(&ctx).join("config/komga").exists());
    assert!(journalled(&ctx).is_empty());
}

#[tokio::test]
async fn an_install_approving_it_records_and_journals_what_it_was_given_for() {
    let name = "letting-approved";
    let ctx = machine(name);

    let outcome = installing(&ctx, &source(name, &behind_a_fence())).await;

    let install = outcome.ok().and_then(|outcome| outcome.install);
    assert!(
        install.as_ref().is_some_and(|install| install.recorded),
        "{install:?}"
    );
    let held = crate::app::plugins::read(&ctx)
        .ok()
        .and_then(|register| register.holds("komga").map(|one| one.granted.clone()))
        .unwrap_or_default();
    let wanted = Grant::of_the_core("komga-adapter", "media.serve");
    assert!(
        matches!(held.as_slice(), [one] if one.alike(&wanted) && one.at.is_some()),
        "{held:?}"
    );
    assert_eq!(
        journalled(&ctx),
        held.into_iter().map(|one| (one, true)).collect::<Vec<_>>()
    );
    assert!(install.is_some_and(|install| !install.awaits.is_empty() && install.core.is_none()));
}

#[tokio::test]
async fn an_adapter_behind_no_fence_asks_for_nothing() {
    let name = "letting-unfenced";
    let ctx = machine(name);
    let at = source(name, &speaking());

    let read = plugins(
        &ctx,
        &install(
            Source::Path(at.to_path_buf()),
            super::super::Consent::default(),
        ),
    )
    .await;

    assert!(read
        .ok()
        .and_then(|read| read.install)
        .is_some_and(|install| install.would.granted.is_empty()));
}
