//! A rehearsal of install's claim and of putting an install back, which records and
//! forgets nothing of who holds a part.

use super::{Fake, Typing, FIRST, SERVICE, TYPED};

#[tokio::test]
async fn a_rehearsal_neither_records_nor_forgets_who_holds_a_part() {
    use crate::ports::service::Owner;
    let project = lemonfiber_fixtures::scratch::Scratch::new("owning-coded-rehearsed");
    let ctx = super::coded_ctx(&project, Fake::silent(), FIRST, Typing::answering(TYPED));
    let field = super::super::super::super::owning::FIELD;
    let mut baseline = crate::baseline::Baseline::new();
    baseline.record(SERVICE, field, "ours", ctx.stamp());
    crate::seed::run::save_baseline(&ctx, &baseline);
    let recorded = || {
        let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
        baseline.expected(SERVICE, field).map(str::to_owned)
    };
    let rehearsing = ctx.clone().rehearsing();
    let installed = super::coded();

    let claimed = super::as_installed(
        &rehearsing,
        &installed,
        &super::part(Owner::Theirs, Owner::Ours),
    )
    .await;
    assert!(crate::seed::run::owning::forgotten(&rehearsing, &installed).is_ok());
    crate::seed::run::owning::carried_back(
        &rehearsing,
        (&installed, &installed),
        &crate::seed::run::owning::Under::default(),
    );
    assert!(crate::seed::run::owning::unvouched(&rehearsing, &installed).is_ok());
    let mut would = installed.clone();
    would.installed_at = Some(crate::instant::Instant::from_seconds(200));
    crate::seed::run::owning::carried(&rehearsing, (&installed, &would), &[]);

    assert!(matches!(claimed, Ok(Ok(Owner::Theirs))), "{claimed:?}");
    assert_eq!(recorded().as_deref(), Some("ours"));
    let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
    assert_eq!(
        baseline.expected(SERVICE, crate::seed::run::owning::UNDER),
        None
    );
    assert!(crate::seed::run::owning::forgotten(&ctx, &installed).is_ok());
    assert_eq!(recorded(), None, "the part is one of the plugin's services");
}
