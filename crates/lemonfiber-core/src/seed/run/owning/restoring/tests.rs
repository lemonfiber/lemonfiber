use super::{resting, unrestoring, Unforgotten};
use crate::app::Ctx;
use crate::baseline::Baseline;
use crate::plugin::Installed;
use crate::seed::run::owning::{FIELD, UNDER, UNKNOWN};
use crate::test_support::{a_placed, an_installed};

/// The part whose state lives in its database.
const PART: &str = "part";

/// The sibling the part keeps its state in.
const DATABASE: &str = "database";

/// The sibling the database runs beside, and so the part through it.
const QUEUE: &str = "queue";

/// A part of another plugin.
const ELSEWHERE: &str = "elsewhere";

/// The plugin whose part joins its database, which runs beside its queue, and another
/// plugin bringing a part of its own.
fn installed() -> Vec<Installed> {
    let mut part = a_placed(PART, &[], Some(9000));
    part.fields.joins = vec![DATABASE.to_owned()];
    let mut database = a_placed(DATABASE, &[], None);
    database.fields.with = Some(QUEUE.to_owned());
    let queue = a_placed(QUEUE, &[], None);
    vec![
        an_installed("plugin", vec![part, database, queue]),
        an_installed("another", vec![a_placed(ELSEWHERE, &[], Some(9001))]),
    ]
}

/// A context whose baseline records each of `held` lemonfiber's under an install.
fn holding(name: &str, held: &[&str]) -> Ctx {
    let ctx = crate::app::fixtures::ctx_at(name);
    let mut baseline = Baseline::new();
    for service in held {
        baseline.record(service, FIELD, "ours", ctx.stamp());
        baseline.record(service, UNDER, "100", ctx.stamp());
    }
    crate::seed::run::save_baseline(&ctx, &baseline);
    ctx
}

/// Forget, at `ctx`, who holds each of `services`, or every service where none, saying why
/// where it could not.
fn unrestored(ctx: &Ctx, services: Option<&[String]>) -> Result<(), String> {
    let said = |why: Unforgotten| match why {
        Unforgotten::Unread => "unread".to_owned(),
        Unforgotten::Unwritten(_) => "unwritten".to_owned(),
    };
    let forgetting = unrestoring(ctx, services.map(<[String]>::to_vec)).map_err(said)?;
    forgetting.map_or(Ok(()), |forgetting| {
        forgetting.done().map(|_| ()).map_err(said)
    })
}

/// Each of `services` the baseline at `ctx` still records anything of who holds it for.
fn recorded<'a>(ctx: &Ctx, services: &[&'a str]) -> Vec<&'a str> {
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    services
        .iter()
        .copied()
        .filter(|one| {
            baseline.expected(one, FIELD).is_some() || baseline.expected(one, UNDER).is_some()
        })
        .collect()
}

#[test]
fn a_restore_of_a_part_or_a_sibling_it_keeps_state_in_forgets_who_holds_that_part_alone() {
    let all = [PART, QUEUE, ELSEWHERE];
    for (restored, left) in [
        (PART, vec![QUEUE, ELSEWHERE]),
        (DATABASE, vec![QUEUE, ELSEWHERE]),
        (QUEUE, vec![ELSEWHERE]),
        (ELSEWHERE, vec![PART, QUEUE]),
    ] {
        let ctx = holding(&format!("unrestored-{restored}"), &all);

        let forgotten = unrestored(&ctx, resting(Some(&installed()), restored).as_deref());

        assert!(forgotten.is_ok(), "{restored}");
        assert_eq!(recorded(&ctx, &all), left, "{restored}");
    }
}

#[test]
fn a_restore_with_what_is_installed_unknown_forgets_every_part_lemonfiber_holds() {
    let all = [PART, QUEUE, ELSEWHERE];
    let ctx = holding("unrestored-unknown", &all);

    let forgotten = unrestored(&ctx, resting(None, DATABASE).as_deref());

    assert!(forgotten.is_ok());
    assert_eq!(recorded(&ctx, &all), Vec::<&str>::new());
}

#[test]
fn a_restore_of_a_service_no_plugin_brings_forgets_its_own_record() {
    let ctx = holding("unrestored-unbrought", &["gone", PART]);

    let forgotten = unrestored(&ctx, resting(Some(&installed()), "gone").as_deref());

    assert!(forgotten.is_ok());
    assert_eq!(recorded(&ctx, &["gone", PART]), [PART]);
}

#[test]
fn a_rehearsed_restore_forgets_nothing() {
    let rehearsed = holding("unrestored-rehearsed", &[PART]);

    let at_rehearsal = unrestored(
        &rehearsed.clone().rehearsing(),
        resting(Some(&installed()), PART).as_deref(),
    );

    assert_eq!(at_rehearsal, Ok(()));
    assert_eq!(recorded(&rehearsed, &[PART]), [PART]);
}

#[test]
fn a_restore_over_a_baseline_that_cannot_be_read_is_refused_and_writes_nothing() {
    let unread = crate::app::fixtures::ctx_at("unrestored-unread");
    let Some(path) = crate::app::targets::beside_env(&unread, crate::config::paths::BASELINE)
    else {
        unreachable!("the context keeps its environment file somewhere")
    };
    assert!(std::fs::create_dir_all(path.parent().unwrap_or(&path)).is_ok());
    assert!(std::fs::write(&path, "not a baseline").is_ok());

    let over_unread = unrestored(&unread, resting(Some(&installed()), PART).as_deref());

    assert_eq!(over_unread, Err("unread".to_owned()));
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some("not a baseline")
    );
}

#[test]
fn a_forgetting_over_a_record_that_became_unreadable_once_staged_is_refused() {
    let ctx = holding("unrestored-became-unread", &[PART]);
    let Ok(Some(forgetting)) = unrestoring(&ctx, None) else {
        unreachable!("a run keeping a readable baseline forgets in it")
    };
    let Some(path) = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE) else {
        unreachable!("the context keeps its environment file somewhere")
    };
    assert!(std::fs::write(&path, "not a baseline").is_ok());

    let forgotten = forgetting.done();

    assert!(matches!(forgotten, Err(Unforgotten::Unread)));
    let left = std::fs::read_to_string(&path);
    assert_eq!(left.ok().as_deref(), Some("not a baseline"));
}

#[test]
fn a_restore_forgets_a_part_bound_to_a_sibling_its_plugin_does_not_bring() {
    let mut astray = a_placed(PART, &[], Some(9000));
    astray.fields.joins = vec!["missing".to_owned()];
    let installed = vec![
        an_installed("plugin", vec![astray]),
        an_installed("another", vec![a_placed(ELSEWHERE, &[], Some(9001))]),
    ];
    let ctx = holding("unrestored-astray", &[PART, ELSEWHERE]);

    let forgotten = unrestored(&ctx, resting(Some(&installed), ELSEWHERE).as_deref());

    assert_eq!(forgotten, Ok(()));
    assert_eq!(recorded(&ctx, &[PART, ELSEWHERE]), Vec::<&str>::new());
}

#[test]
fn a_restore_that_finds_nothing_to_forget_writes_nothing() {
    let ctx = crate::app::fixtures::ctx_at("unrestored-nothing");

    let forgotten = unrestored(&ctx, resting(Some(&installed()), PART).as_deref());

    assert!(forgotten.is_ok());
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE);
    assert!(kept.is_some_and(|path| !path.exists()));
}

#[test]
fn a_restore_whose_parts_have_no_record_leaves_the_record_as_it_was() {
    let ctx = holding("unrestored-unheld", &[ELSEWHERE]);
    let kept = || {
        crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE)
            .and_then(|path| std::fs::read(path).ok())
    };
    let before = kept();
    let Ok(Some(forgetting)) = unrestoring(&ctx, resting(Some(&installed()), PART)) else {
        unreachable!("a run keeping a baseline it can read forgets through it")
    };

    let forgotten = forgetting.done();

    assert!(matches!(forgotten, Ok(None)));
    assert!(before.is_some());
    assert_eq!(kept(), before);
}

#[cfg(unix)]
mod unwritable {
    use super::{holding, installed, resting, unrestored, PART};
    use crate::test_support::Unwritable;

    #[test]
    fn a_restore_whose_record_cannot_be_written_says_so() {
        let ctx = holding("unrestored-unwritable", &[PART]);
        let unwritable = Unwritable::beside(&ctx);

        let forgotten = unrestored(&ctx, resting(Some(&installed()), PART).as_deref());

        drop(unwritable);
        assert_eq!(forgotten, Err("unwritten".to_owned()));
    }
}

/// **A part that was held is asked again after its state was put back**, rather than taken for one
/// that never was; one nothing was recorded of is left so.
#[test]
fn a_restore_leaves_each_part_that_was_held_to_be_asked_again() {
    let ctx = holding("unrestored-to-ask", &[PART]);

    let forgotten = unrestored(&ctx, resting(None, PART).as_deref());

    assert!(forgotten.is_ok());
    let (baseline, _) = crate::seed::run::load_baseline(&ctx).starting();
    let to_ask = |id| baseline.expected(id, UNKNOWN).is_some();
    assert!(to_ask(PART));
    assert!(!to_ask(QUEUE));
    let held = crate::seed::run::owning::may_be_held(&ctx);
    assert!(held(PART));
    assert!(!held(QUEUE));
}
