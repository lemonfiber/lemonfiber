//! A plan drawn where the data location is nearly full, and the operator told once that it is
//! ready; nothing applied.

use futures_util::future::OptionFuture;

use crate::alert::{Alert, Moment, Notification};
use crate::app::Ctx;
use crate::bytes::humanize;
use crate::error::{Remedy, Severity};
use crate::model::CleanupPlan;
use crate::PRODUCT;

/// The check a plan ready under pressure is raised under.
const CHECK: &str = "cleanup.ready";

/// The kind of event a plan ready under pressure is.
const ALERT_KIND: &str = "cleanup";

/// Where the data location is full or projected to fill imminently, draw a plan and tell
/// the operator once that it is ready; never apply it.
pub(crate) async fn pressed(ctx: &Ctx) {
    let pressing = !ctx.dry_run && crate::space::run::critical(ctx).await;
    OptionFuture::from(pressing.then(|| ready(ctx))).await;
}

/// Draw a plan and keep it, raising that it is ready where it is one the operator has not
/// been told of; nothing where cleanup is held, the stack does not run it, or nothing
/// matches.
pub(super) async fn ready(ctx: &Ctx) -> Option<Alert> {
    if crate::settings::cleanup_held(ctx) {
        return None;
    }
    let fillers = crate::seed::run::settled_fillers(ctx).filter(super::runs)?;
    let plan = super::planned(ctx, &fillers).await.ok().flatten()?;
    if !super::store::first_told(ctx, &plan.id) {
        return None;
    }
    let alert = alert(&plan);
    crate::app::outbox::raised(ctx, alert.clone()).await;
    Some(alert)
}

/// That `plan` is ready.
fn alert(plan: &CleanupPlan) -> Alert {
    let files: usize = plan.titles.iter().map(|title| title.candidates.len()).sum();
    Alert {
        id: Some(Alert::named(CHECK, &plan.id)),
        check: CHECK.to_owned(),
        kind: ALERT_KIND.to_owned(),
        notification: Notification::Problem,
        moment: Moment::Onset,
        severity: Severity::Warning,
        summary: format!(
            "The data location is nearly full, and a cleanup plan is ready: {files} files the \
             household has finished with, {} to reclaim",
            humanize(plan.reclaims)
        ),
        meaning: "Nothing is removed until you review the plan and apply it.".to_owned(),
        remedies: vec![Remedy::new(format!(
            "Review it with {PRODUCT} cleanup show, then apply it"
        ))
        .with_detail(format!(
            "{PRODUCT} cleanup apply {}",
            crate::shell::word(&plan.id)
        ))],
        affected: vec![CHECK.to_owned()],
        exit: None,
    }
}
