//! A guard an act puts in force is handed what it enforces in that act, and one beside it that
//! still enforces is named.

use super::*;
use crate::app::{Filling, Linking, Outcome};
use crate::model::SubstitutionReport;

/// Another plugin's guard.
const ANOTHER: &str = "another-guard";

/// A household with a media server and two guards installed, the guards answering what they
/// enforce as `held` in turn, with the other one chosen.
fn house(name: &str, held: &[Answer]) -> (Ctx, Arc<Fake>) {
    let http = Fake::by_path_in_turn(vec![
        (
            media::serve("declared"),
            vec![media::answered(
                &lemonfiber_fixtures::declaring::enforceable(),
            )],
        ),
        (
            media::serve("filed_as"),
            vec![media::answered(&Vec::<String>::new())],
        ),
        (guarding(), held.to_vec()),
        (guard(), vec![Answer::reply(204, "")]),
    ]);
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let root = scratch.path().to_path_buf();
    let _ = std::fs::create_dir_all(root.join("config"));
    let _ = std::fs::create_dir_all(root.join("data"));
    let env = root.join("config").join(".env");
    let ctx = crate::test_support::a_context()
        .holding(scratch)
        .engine(Arc::new(
            crate::test_support::contracted_engine(&[GUARD, ANOTHER]).alongside(media::running()),
        ))
        .over(crate::test_support::embedded())
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            stack_dir: Some(root.join("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .build()
        .with_http(http.clone());
    let ctx = crate::test_support::guards::moved(ctx);
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    for (service, key) in [
        (media::ADAPTER, media::KEY),
        (GUARD, crate::test_support::CONTRACTED_KEY),
        (ANOTHER, crate::test_support::CONTRACTED_KEY),
    ] {
        let at = crate::plugin::key_file(&directory, service);
        let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
        assert!(std::fs::write(&at, key).is_ok());
    }
    let mut register = crate::app::plugins::read(&ctx).unwrap_or_default();
    let another = crate::test_support::contracted(
        "another",
        ANOTHER,
        lemonfiber_contract::capabilities::stream::guard::CAPABILITY,
    );
    for one in media::moved()
        .into_iter()
        .chain([crate::test_support::a_stream_guard(1), another])
    {
        assert!(register.record(one).is_ok());
    }
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let chosen = format!("stream.guard={ANOTHER}");
    assert!(crate::config::store::set(&env, crate::wiring::FILLS_KEY, &chosen).is_ok());
    (ctx, http)
}

/// [`GUARD`] chosen, over the offer its reading made.
async fn choosing(ctx: &Ctx) -> SubstitutionReport {
    let mut agreement = None;
    loop {
        let filling = Filling {
            capability: lemonfiber_contract::capabilities::stream::guard::CAPABILITY.to_owned(),
            service: GUARD.to_owned(),
            reason: None,
            agreement: agreement.clone(),
        };
        let read = crate::wiring::run::wiring(ctx, &Linking::Fill(filling)).await;
        let Ok(Outcome::Substitution(report)) = read else {
            unreachable!("the choice is read and made: {read:?}");
        };
        if agreement.is_some() {
            return report;
        }
        agreement = Some(report.agreement);
    }
}

/// The run that chose, undone.
async fn undone(ctx: &Ctx) -> crate::app::putting_back::Reversal {
    let changes = crate::app::targets::layout(ctx)
        .and_then(|paths| crate::app::recover::journal_at(&paths.journal()).ok())
        .map(|journal| journal.changes().to_vec())
        .unwrap_or_default();
    let stamp = changes.last().map(|change| change.at);
    let back = crate::app::putting_back::undo(ctx, stamp).await;
    let Ok(back) = back else {
        unreachable!("the choice is undone: {back:?}");
    };
    back
}

#[tokio::test]
async fn a_guard_chosen_or_brought_back_by_an_undo_is_handed_what_it_enforces() {
    let (ctx, http) = house("in-force-handed", &[Answer::reply(200, "null")]);

    let made = choosing(&ctx).await;
    assert!(made.applied);
    assert!(
        made.unsettled.iter().all(|one| one.step != ENVELOPE),
        "{made:?}"
    );
    assert_eq!(envelopes(&http).len(), 1);

    let back = undone(&ctx).await;
    assert!(
        back.left.iter().all(|one| one.target != ENVELOPE),
        "{back:?}"
    );
    assert_eq!(envelopes(&http).len(), 2);
}

#[tokio::test]
async fn a_guard_put_in_force_that_was_handed_nothing_is_said_with_the_seed_that_hands_it() {
    let (ctx, http) = house("in-force-silent", &[media::unavailable()]);

    let made = choosing(&ctx).await;
    assert!(made.applied);
    assert!(
        made.unsettled
            .iter()
            .any(|one| one.step == ENVELOPE
                && one.remedy.detail.as_deref() == Some("lemonfiber seed")),
        "{made:?}"
    );

    let back = undone(&ctx).await;
    assert!(
        back.left
            .iter()
            .any(|one| one.target == ENVELOPE && one.because.contains("lemonfiber seed")),
        "{back:?}"
    );
    assert!(envelopes(&http).is_empty());
}

/// A guard beside the one in force is named where it still enforces something, and not where
/// it holds nothing.
#[tokio::test]
async fn another_guard_that_still_enforces_is_named_by_a_seed() {
    let held = media::answered(&lemonfiber_fixtures::upstream::stream::guarded());
    for (name, holds) in [("beside-holding", true), ("beside-empty", false)] {
        let answer = if holds {
            held.clone()
        } else {
            Answer::reply(200, "null")
        };
        let (ctx, _) = house(name, &[answer]);
        let fillers = crate::app::targets::fillers_here(
            &ctx,
            &match ctx.stack.checked_manifest(ctx.today()) {
                Ok(manifest) => manifest,
                Err(why) => unreachable!("the stack reads: {why:?}"),
            },
        );

        let wirings = seed_envelope(&ctx, &fillers, None, &std::collections::BTreeSet::new()).await;

        let named: Vec<&Wiring> = wirings
            .iter()
            .filter(|one| one.connection.starts_with(ENVELOPE) && one.connection != ENVELOPE)
            .collect();
        assert_eq!(named.len(), usize::from(holds), "{wirings:?}");
        assert!(
            named
                .iter()
                .all(|one| matches!(&one.state, State::Unmatched { reason }
                if reason.contains("told of no change")
                    && reason.contains(&format!("wiring fill stream.guard {GUARD}")))),
            "{named:?}"
        );
    }
}
