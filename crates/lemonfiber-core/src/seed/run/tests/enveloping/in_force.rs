//! A guard an act puts in force is handed what it enforces in that act, and one beside it that
//! still enforces is named.

use super::*;
use crate::app::{Filling, Linking, Outcome};
use crate::model::SubstitutionReport;

/// Another plugin's guard.
const ANOTHER: &str = "another-guard";

/// The key [`ANOTHER`] is asked with, which tells it from [`GUARD`].
const KEY_OF_ANOTHER: &str = "another-key";

/// A household with a media server and two guards installed, the guards answering what they
/// enforce as `held` in turn, with the other one chosen.
fn house(name: &str, held: &[Answer]) -> (Ctx, Arc<Fake>) {
    house_over(name, held, crate::test_support::embedded())
}

/// [`house`], standing on `stack`.
fn house_over(name: &str, held: &[Answer], stack: crate::stack::Source) -> (Ctx, Arc<Fake>) {
    let http = Fake::by_path_in_turn(vec![
        (
            media::serve("declared"),
            vec![media::answered(
                &lemonfiber_fixtures::declaring::enforceable(),
            )],
        ),
        (media::serve("filed_as"), vec![media::answered(&["one"])]),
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
        .over(stack)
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
        (ANOTHER, KEY_OF_ANOTHER),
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

/// Whom each envelope was handed to, as the key it was handed with, and the keys it names.
fn handed(http: &Fake) -> Vec<(&'static str, Vec<String>)> {
    http.requests()
        .iter()
        .filter(|request| request.url.ends_with(guard()))
        .zip(envelopes(http))
        .map(|(request, sent)| {
            let with = |key: &str| request.headers.iter().any(|(_, value)| value.contains(key));
            let whom = if with(KEY_OF_ANOTHER) {
                ANOTHER
            } else if with(crate::test_support::CONTRACTED_KEY) {
                GUARD
            } else {
                "nobody"
            };
            let sent = serde_json::from_value::<crate::ports::service::Guarded>(sent);
            (whom, sent.map(|sent| sent.kept_out).unwrap_or_default())
        })
        .collect()
}

/// The one key the media server of [`house`] lists, as an envelope names it.
fn listed() -> Vec<String> {
    vec![crate::ports::digest::sha256("one")]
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
    let enforcing = crate::ports::service::Guarded {
        kept_out: listed(),
        ..lemonfiber_fixtures::upstream::stream::guarded()
    };
    let (ctx, http) = house("in-force-handed", &[media::answered(&enforcing)]);

    let made = choosing(&ctx).await;
    assert!(made.applied);
    assert!(
        made.unsettled.iter().all(|one| one.step != ENVELOPE),
        "{made:?}"
    );
    assert_eq!(handed(&http), vec![(GUARD, listed())]);

    let back = undone(&ctx).await;
    assert!(
        back.left.iter().all(|one| one.target != ENVELOPE),
        "{back:?}"
    );
    let minor_0 = (ANOTHER, Vec::new());
    assert_eq!(handed(&http), vec![(GUARD, listed()), minor_0]);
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

/// Neither guard chosen any more.
fn unchosen(ctx: &Ctx) {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    assert!(crate::config::store::set(&env, crate::wiring::FILLS_KEY, "").is_ok());
}

/// Removing one of two guards with none chosen puts the other in force, which is handed what
/// it enforces by the removal.
#[tokio::test]
async fn a_guard_a_removal_puts_in_force_is_handed_what_it_enforces() {
    let enforcing = crate::ports::service::Guarded {
        kept_out: listed(),
        ..lemonfiber_fixtures::upstream::stream::guarded()
    };
    let (ctx, http) = house_over(
        "in-force-removed",
        &[media::answered(&enforcing)],
        crate::test_support::doorless(),
    );
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let served = format!("media.serve={}", media::ADAPTER);
    assert!(crate::config::store::set(&env, crate::wiring::FILLS_KEY, &served).is_ok());
    assert_eq!(crate::seed::run::guard_in_force(&ctx), None);

    let mut consent = crate::app::plugins::Consent::default();
    let mut removed = None;
    for _ in 0..2 {
        let asked = crate::app::plugins::Asked::Remove {
            plugin: "another".to_owned(),
            consent: consent.clone(),
        };
        let came = crate::app::plugins::plugins(&ctx, &asked).await;
        let Ok(came) = came else {
            unreachable!("the removal is read and made: {came:?}");
        };
        consent.agreement.clone_from(&came.agreement);
        removed = Some(came);
    }

    assert!(
        removed
            .as_ref()
            .is_some_and(|came| came.removal.as_ref().is_some_and(|one| one.removed)
                && came.unsettled.iter().all(|one| one.step != ENVELOPE)),
        "{removed:?}"
    );
    assert_eq!(handed(&http), vec![(GUARD, listed())]);
}

/// What a guard enforces changes with the media server watched from or signed in through, so
/// that choice is refused while two guard and none is chosen, naming both and how to choose.
#[tokio::test]
async fn a_media_server_is_not_chosen_while_no_guard_is() {
    let (ctx, http) = house("in-force-undecided", &[Answer::reply(200, "null")]);
    unchosen(&ctx);
    let mut register = crate::app::plugins::read(&ctx).unwrap_or_default();
    assert!(register
        .record(crate::test_support::a_media_server_of(&["movies", "tv"]))
        .is_ok());
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());

    for capability in ["media.serve", "identity.source"] {
        let filling = Filling {
            capability: capability.to_owned(),
            service: crate::test_support::MEDIA_ADAPTER.to_owned(),
            reason: None,
            agreement: None,
        };
        let read = crate::wiring::run::wiring(&ctx, &Linking::Fill(filling)).await;
        let refused = read.err().map(|why| (why.code, format!("{why:?}")));
        assert!(
            refused.as_ref().is_some_and(|(code, said)| *code
                == crate::error::codes::wire::UNGUARDED
                && said.contains(GUARD)
                && said.contains(ANOTHER)
                && said.contains("lemonfiber wiring fill stream.guard ")),
            "{capability}: {refused:?}"
        );
    }
    assert!(envelopes(&http).is_empty());
}

/// Take in that a restore put something back in the configuration of `ctx`.
fn restored(ctx: &Ctx) {
    let env = ctx.settings.env_file.clone().unwrap_or_default();
    let config = env.parent().map(std::path::Path::to_path_buf);
    let before = crate::app::keeping_out::made::Record::default();
    assert!(crate::app::keeping_out::made::after_a_restore(
        &config.unwrap_or_default(),
        before,
        true
    )
    .is_ok());
}

/// The first start after a restore hands the guard what it enforces, the old keys among it,
/// and none after that does.
#[tokio::test]
async fn the_first_start_after_a_restore_hands_the_guard_every_key_remembered() {
    let mut both = [listed(), vec![crate::ports::digest::sha256("revoked")]].concat();
    both.sort_unstable();
    let enforcing = crate::ports::service::Guarded {
        kept_out: both.clone(),
        ..lemonfiber_fixtures::upstream::stream::guarded()
    };
    let answers = [
        Answer::reply(200, "null"),
        media::answered(&enforcing),
        media::answered(&enforcing),
    ];
    let (ctx, http) = house("in-force-restored", &answers);
    assert!(crate::config::store::set(
        &ctx.settings.env_file.clone().unwrap_or_default(),
        crate::wiring::FILLS_KEY,
        &format!("stream.guard={GUARD}")
    )
    .is_ok());
    assert_eq!(crate::seed::run::guarded_after_a_restore(&ctx).await, None);
    assert!(envelopes(&http).is_empty(), "no restore, nothing owed");
    let revoked = crate::ports::digest::sha256("revoked");
    assert!(crate::app::keeping_out::made::changed(&ctx, |record| record
        .kept_already(std::slice::from_ref(&revoked)))
    .is_ok());
    restored(&ctx);

    for _ in 0..2 {
        let manifest = ctx.stack.checked_manifest(ctx.today());
        let Ok(manifest) = manifest else {
            unreachable!("the stack reads: {manifest:?}");
        };
        let report = crate::app::engine::lifecycle(
            &ctx.clone().rehearsing(),
            &[],
            &crate::stack::compose::Action::Up,
        )
        .await;
        let Ok(mut report) = report else {
            unreachable!("a start is rehearsed: {report:?}");
        };
        let before = crate::app::engine::Containers::default();
        let action = crate::stack::compose::Action::Up;
        let settled =
            crate::app::engine::settled_into(&ctx, &manifest, &mut report, (&action, &[], &before))
                .await;
        assert!(settled.is_ok(), "{settled:?}");
        assert!(
            report.unsettled.iter().all(|one| one.step != ENVELOPE),
            "{report:?}"
        );
    }

    assert_eq!(handed(&http), vec![(GUARD, both)]);
}

/// A media server still coming up with the guard is asked for its keys again, and only one that
/// does not list them for as long as a start waits is said.
#[tokio::test(start_paused = true)]
async fn a_media_server_coming_up_after_a_restore_is_given_time_to_list_its_keys() {
    let enforcing = crate::ports::service::Guarded {
        kept_out: listed(),
        ..lemonfiber_fixtures::upstream::stream::guarded()
    };
    for (name, filed, said) in [
        (
            "in-force-listing",
            vec![media::unavailable(), media::answered(&["one"])],
            false,
        ),
        ("in-force-unlisted", vec![media::unavailable()], true),
    ] {
        let (mut ctx, _) = house(name, &[Answer::reply(200, "null")]);
        let http = Fake::by_path_in_turn(vec![
            (
                media::serve("declared"),
                vec![media::answered(
                    &lemonfiber_fixtures::declaring::enforceable(),
                )],
            ),
            (media::serve("filed_as"), filed),
            (guarding(), vec![media::answered(&enforcing)]),
            (guard(), vec![Answer::reply(204, "")]),
        ]);
        ctx = ctx.with_http(http);
        ctx.seams.clock = lemonfiber_fixtures::ports::Following::started();
        ctx.patience = std::time::Duration::from_secs(5);
        let manifest = ctx.stack.checked_manifest(ctx.today());
        let server = manifest.ok().and_then(|manifest| {
            let fillers = crate::app::targets::fillers_here(&ctx, &manifest);
            crate::app::targets::MediaServer::of(&fillers)
        });
        let env = ctx.settings.env_file.clone().unwrap_or_default();
        let Some(server) = server else {
            unreachable!("the household signs in somewhere");
        };
        crate::test_support::recorded_as(&env, &server.setting, "held");
        let guarding = format!("stream.guard={GUARD}");
        assert!(crate::config::store::set(&env, crate::wiring::FILLS_KEY, &guarding).is_ok());
        restored(&ctx);

        let left = crate::seed::run::guarded_after_a_restore(&ctx).await;

        assert_eq!(left.is_some(), said, "{name}: {left:?}");
        assert_eq!(
            crate::app::keeping_out::made::kept(&ctx).owed,
            said,
            "{name}"
        );
    }
}

/// A guard that does not answer after a restore is said, and is owed it still at the start
/// after that; one that does not run lets nobody in and is left for the start that starts it.
#[tokio::test]
async fn a_guard_not_answering_after_a_restore_is_said_and_owed_still() {
    let (mut ctx, http) = house("in-force-restored-silent", &[media::unavailable()]);
    restored(&ctx);

    let left = crate::seed::run::guarded_after_a_restore(&ctx).await;
    assert!(
        left.as_ref()
            .is_some_and(|one| one.step == ENVELOPE
                && one.remedy.detail.as_deref() == Some("lemonfiber seed")),
        "{left:?}"
    );
    assert!(crate::app::keeping_out::made::kept(&ctx).owed);

    ctx.seams.engine = Arc::new(crate::test_support::contracted_engine(&[]));
    let asked = http.requests().len();
    assert_eq!(crate::seed::run::guarded_after_a_restore(&ctx).await, None);
    assert_eq!(http.requests().len(), asked);
    assert!(crate::app::keeping_out::made::kept(&ctx).owed);
}

/// With no guard in force there is none to hand anything, and nothing stays owed.
#[tokio::test]
async fn a_restore_without_a_guard_leaves_nothing_owed() {
    let (ctx, _) = house("in-force-restored-none", &[Answer::reply(200, "null")]);
    unchosen(&ctx);
    restored(&ctx);
    assert_eq!(crate::seed::run::guarded_after_a_restore(&ctx).await, None);
    assert!(!crate::app::keeping_out::made::kept(&ctx).owed);
}

/// A guard an install starts that was not handed what it enforces is said by the install.
#[tokio::test]
async fn a_guard_an_install_leaves_without_what_it_enforces_is_said() {
    for (name, answer, said) in [
        ("in-force-installed", Answer::reply(200, "null"), false),
        ("in-force-installed-silent", media::unavailable(), true),
    ] {
        let (ctx, _) = house(name, &[answer]);
        let guard = crate::test_support::contracted(
            "guarding",
            GUARD,
            lemonfiber_contract::capabilities::stream::guard::CAPABILITY,
        );
        let until = ctx.seams.clock.now();
        let unguarded = crate::seed::run::unguarded(&ctx, &guard, until).await;
        assert_eq!(
            unguarded.is_some_and(|one| one.step == ENVELOPE),
            said,
            "{name}"
        );
    }
}

/// `status` says what a restore left the guard without and what ends it until the guard is
/// handed that, and asks the guard nothing where nothing was restored.
#[tokio::test]
async fn the_status_says_a_restored_guard_is_owed_until_it_is_handed_what_it_enforces() {
    let holding = media::answered(&lemonfiber_fixtures::upstream::stream::guarded());
    let (ctx, http) = house("in-force-closed", &[Answer::reply(200, "null"), holding]);
    let closed = || async {
        let report = crate::app::engine::status(&ctx, &[]).await;
        let Ok(report) = report else {
            unreachable!("the status is read: {report:?}");
        };
        report.closed
    };
    assert_eq!(closed().await, None);
    assert!(!http.asked_for(guarding()));

    restored(&ctx);
    let said = closed().await.unwrap_or_default();
    assert!(
        said.contains("lets nobody in") && said.contains("lemonfiber seed"),
        "{said}"
    );
    let said = closed().await.unwrap_or_default();
    assert!(
        said.contains("older list") && said.contains("lemonfiber seed"),
        "{said}"
    );
    crate::app::keeping_out::made::handed(&ctx);
    assert_eq!(closed().await, None, "it was handed what it enforces");
}

/// A guard owed what it enforces that cannot be asked is said too.
#[tokio::test]
async fn the_status_says_a_restored_guard_is_owed_where_it_cannot_be_asked() {
    let (ctx, _) = house("in-force-closed-unasked", &[Answer::reply(200, "null")]);
    restored(&ctx);
    let directory = crate::app::project::directory(&ctx).unwrap_or_default();
    assert!(std::fs::remove_file(crate::plugin::key_file(&directory, ANOTHER)).is_ok());
    let report = crate::app::engine::status(&ctx, &[]).await;
    assert!(
        report.as_ref().is_ok_and(|report| report
            .closed
            .as_ref()
            .is_some_and(|said| said.contains("lemonfiber seed"))),
        "{report:?}"
    );
}
