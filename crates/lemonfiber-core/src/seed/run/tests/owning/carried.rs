//! What an update that holds carries of who holds each service of the version it replaced
//! and of the new one.

use super::*;
use crate::seed::run::owning::{carried, open, ours, FIELD, OPEN, UNDER};

/// When the version replaced was installed.
const WAS: Option<Instant> = Some(Instant::from_seconds(100));

/// When the new version was.
const WOULD: Option<Instant> = Some(Instant::from_seconds(200));

/// A service the new version brings that the version replaced did not.
const NEWCOMER: &str = "newcomer";

/// The claimer installed at `at`.
fn claimer_installed(at: Option<Instant>) -> crate::plugin::Installed {
    let mut installed = claimer();
    installed.installed_at = at;
    installed
}

/// A context whose baseline records each of `legacy` lemonfiber's under no install, and
/// each of `stamped` under the version replaced.
fn recorded(
    name: &str,
    legacy: &[&str],
    stamped: &[&str],
) -> (lemonfiber_fixtures::scratch::Scratch, Ctx) {
    let project = lemonfiber_fixtures::scratch::Scratch::new(name);
    let ctx = contracted_ctx(&project, SERVICE, false, Fake::silent());
    let mut baseline = Baseline::new();
    for id in legacy {
        baseline.record(id, FIELD, "ours", ctx.stamp());
    }
    for id in stamped {
        baseline.record(id, FIELD, "ours", ctx.stamp());
        let under = WAS.map(|at| at.seconds().to_string()).unwrap_or_default();
        baseline.record(id, UNDER, &under, ctx.stamp());
    }
    crate::seed::run::save_baseline(&ctx, &baseline);
    (project, ctx)
}

/// What the baseline at `ctx` records of `id`: whether lemonfiber holds it, and under
/// which install.
fn held(ctx: &Ctx, id: &str) -> (Option<String>, Option<String>) {
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    (
        baseline.expected(id, FIELD).map(str::to_owned),
        baseline.expected(id, UNDER).map(str::to_owned),
    )
}

#[test]
fn a_service_new_to_an_update_does_not_inherit_a_record_naming_no_install() {
    let (_project, ctx) = recorded("carried-newcomer", &[NEWCOMER], &[]);
    let was = claimer_installed(WAS);
    let mut would = claimer_installed(WOULD);
    let Some(mut newcomer) = would.services.first().cloned() else {
        unreachable!("the claimer brings a service")
    };
    newcomer.service = NEWCOMER.to_owned();
    newcomer.speaks = Vec::new();
    would.services.push(newcomer);

    carried(&ctx, (&was, &would), &[]);

    assert_eq!(held(&ctx, NEWCOMER), (None, None));
}

#[test]
fn a_part_its_update_read_open_is_not_carried_whatever_its_record_says() {
    let was = claimer_installed(WAS);
    let would = claimer_installed(WOULD);
    let opened = [SERVICE.to_owned()];
    let (_legacy, unstamped) = recorded("carried-open-legacy", &[SERVICE], &[]);
    let (_stamped, under_was) = recorded("carried-open-stamped", &[], &[SERVICE]);

    carried(&unstamped, (&was, &would), &opened);
    carried(&under_was, (&was, &would), &opened);

    assert_eq!(held(&unstamped, SERVICE), (None, None));
    let (baseline, _) = crate::seed::run::load_baseline(&under_was).starting();
    assert!(!ours(&baseline, SERVICE, WOULD));
    assert!(ours(&baseline, SERVICE, WAS));
}

#[test]
fn a_part_kept_unchanged_is_carried_from_a_record_naming_no_install_or_the_old_one() {
    let was = claimer_installed(WAS);
    let would = claimer_installed(WOULD);
    let (_legacy, unstamped) = recorded("carried-kept-legacy", &[SERVICE], &[]);
    let (_stamped, under_was) = recorded("carried-kept-stamped", &[], &[SERVICE]);

    carried(&unstamped, (&was, &would), &[]);
    carried(&under_was, (&was, &would), &[]);

    let now = Some("200".to_owned());
    assert_eq!(
        held(&unstamped, SERVICE),
        (Some("ours".to_owned()), now.clone())
    );
    assert_eq!(held(&under_was, SERVICE), (Some("ours".to_owned()), now));
}

/// A part left open to the household when somebody else came to hold it stays so over an update.
#[test]
fn a_part_left_open_is_carried_as_open() {
    let (was, would) = (claimer_installed(WAS), claimer_installed(WOULD));
    let (_project, ctx) = recorded("carried-left-open", &[], &[SERVICE]);
    let (mut baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
    baseline.record(SERVICE, FIELD, "not-ours", ctx.stamp());
    baseline.record(SERVICE, OPEN, "to-the-household", ctx.stamp());
    crate::seed::run::save_baseline(&ctx, &baseline);

    carried(&ctx, (&was, &would), &[]);

    let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
    assert!(open(&baseline, SERVICE, WOULD));
    assert!(!ours(&baseline, SERVICE, WOULD));
}
