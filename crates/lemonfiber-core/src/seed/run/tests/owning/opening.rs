//! A request service the household reaches: closed until lemonfiber holds it, and again only
//! by its own word that nobody owns it.

use super::*;
use crate::model::Ownerless;
use crate::seed::run::owning::{
    came_to, followed, left_to_the_operator, recorded_held, shut, unopened_here, unopened_now,
    unowned_here, unsure, Asking, FIELD,
};
use crate::settings::restarting::Unrestarted;
use lemonfiber_fixtures::support::{refused as engine_refuses, spoke, Recording};

/// The engine's refusal as it is said, the secret it echoed withheld.
const BUSY: &str = ": the engine is busy with <withheld>";

/// The request service.
const ASKER: &str = "asker";

/// Where it says whether anybody owns it.
const OWNED: &str = "/lemonfiber/request.intake/v1/owned";

/// Where it takes lemonfiber's key.
const ANSWERS: &str = "/lemonfiber/request.intake/v1/answers";

/// The plugin whose request service the household reaches at `asks`.
fn asking() -> crate::plugin::Installed {
    let mut installed = contracted("asking", ASKER, "request.intake");
    for placed in &mut installed.services {
        placed.speaks = vec!["request.intake@1.4".to_owned()];
        placed.reached = Some(crate::plugin::Reached::Household {
            port: 5055,
            hostname: "asks".to_owned(),
            group: None,
        });
    }
    installed
}

/// A request service that says of its owner what `owned` does, and of lemonfiber's key what
/// `answers` does.
fn saying(owned: Answer, answers: Answer) -> Arc<Fake> {
    Fake::by_path(vec![(OWNED, owned), (ANSWERS, answers)])
}

/// The key taken.
fn taken() -> Answer {
    Answer::reply(204, "")
}

/// The key refused.
fn refused() -> Answer {
    Answer::reply(401, "")
}

/// A stack in `project` running the request service over `http`, recorded as lemonfiber's
/// where `recorded`.
fn running(project: &std::path::Path, http: Arc<Fake>, recorded: bool) -> Ctx {
    running_from(project, http, (asking(), recorded))
}

/// As [`running`], the part being `installed`'s.
fn running_from(
    project: &std::path::Path,
    http: Arc<Fake>,
    (installed, recorded): (crate::plugin::Installed, bool),
) -> Ctx {
    let ctx = contracted_ctx(project, ASKER, true, http);
    let stack =
        project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref()).unwrap_or_default();
    let key = crate::plugin::key_file(&stack, ASKER);
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&stack));
    let _ = std::fs::write(&key, crate::test_support::CONTRACTED_KEY);
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    let mut register = crate::plugin::Register::empty();
    assert!(register.record(installed).is_ok());
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    if recorded {
        let mut baseline = Baseline::new();
        baseline.record(ASKER, FIELD, "ours", ctx.stamp());
        crate::seed::run::save_baseline(&ctx, &baseline);
    }
    ctx
}

/// `ctx`, the part running where nothing reaches the service speaking for it.
fn unreachable_there(mut ctx: Ctx) -> Ctx {
    ctx.seams.engine = Arc::new(Reporting::holding(
        &[ASKER],
        Lifecycle::Running,
        Health::Healthy,
    ));
    ctx
}

/// `ctx`, the operator keeping the request service unmanaged.
fn left_alone(mut ctx: Ctx) -> Ctx {
    ctx.settings.unmanaged = vec![(ASKER.to_owned(), "mine to run".to_owned())];
    ctx
}

/// Whether the request service is closed to the household now.
fn closed(ctx: &Ctx) -> bool {
    unopened_now(ctx).contains(ASKER)
}

#[tokio::test]
async fn a_request_service_opens_once_it_takes_lemonfibers_key_and_not_before() {
    let yes = || Answer::reply(200, "true");
    for (name, owned, answers, opens) in [
        ("taken", yes(), taken(), true),
        ("nobodys", Answer::reply(200, "false"), taken(), false),
        ("refused", yes(), refused(), false),
        ("silent", yes(), Answer::Silent, false),
        ("erring", yes(), Answer::reply(500, ""), false),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("opening-{name}"));
        let ctx = running(&project, saying(owned, answers), false);
        assert!(closed(&ctx), "{name}: nothing is recorded of it");
        let (_, _, fillers) = crate::seed::run::managed(&ctx).unwrap_or_default();
        let mut baseline = Baseline::new();

        recorded_held(&ctx, &fillers, &mut baseline).await;
        crate::seed::run::save_baseline(&ctx, &baseline);

        assert_eq!(closed(&ctx), !opens, "{name}");
    }
}

/// **A request service that is slow to start never shuts the household out.** Only its own
/// word that nobody owns it closes it again.
#[tokio::test]
async fn a_held_request_service_closes_again_only_where_it_says_itself_that_nobody_owns_it() {
    for (name, owned, answers, closes) in [
        ("nobodys", Answer::reply(200, "false"), refused(), true),
        ("silent", Answer::Silent, Answer::Silent, false),
        (
            "starting",
            Answer::reply(503, ""),
            Answer::reply(503, ""),
            false,
        ),
        ("key-changed", Answer::reply(200, "true"), refused(), false),
        ("untold", Answer::reply(500, ""), refused(), false),
        ("held", Answer::reply(200, "true"), taken(), false),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("closing-{name}"));
        let ctx = running(&project, saying(owned, answers), true);
        assert!(!closed(&ctx), "{name}: it is recorded as held");

        let (said, _) = shut(&ctx, &|_| false).await;

        assert_eq!(closed(&ctx), closes, "{name}");
        assert_eq!(
            said.iter()
                .any(|one| one.connection.contains("closed to the household")),
            closes,
            "{name}: {said:?}"
        );
    }
}

#[tokio::test]
async fn a_request_service_that_cannot_be_asked_is_neither_opened_nor_closed() {
    for recorded in [true, false] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("unasked-{recorded}"));
        let http = saying(Answer::reply(200, "false"), taken());
        let ctx = unreachable_there(running(&project, http, recorded));
        let (_, _, fillers) = crate::seed::run::managed(&ctx).unwrap_or_default();
        let (mut baseline, _) = crate::seed::run::load_baseline(&ctx).starting();

        recorded_held(&ctx, &fillers, &mut baseline).await;
        crate::seed::run::save_baseline(&ctx, &baseline);
        let (said, _) = shut(&ctx, &|_| false).await;

        assert_eq!(closed(&ctx), !recorded);
        assert!(said.is_empty(), "{said:?}");
        assert_eq!(
            unowned_here(&ctx, Asking::Every)
                .await
                .first()
                .map(|one| one.standing),
            Some(if recorded {
                Ownerless::Silent
            } else {
                Ownerless::Closed
            })
        );
    }
}

/// **A part turned is created again on the project as it stands now**, and one the engine
/// would not create again is said with the engine's words, no stored secret among them.
#[tokio::test]
async fn a_part_opened_runs_on_the_entry_that_publishes_it() {
    for (name, answered, asked, busy) in [
        (
            "refused",
            engine_refuses("the engine is busy with given"),
            "rm",
            true,
        ),
        ("taken", spoke(""), "up", false),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("reopened-{name}"));
        let http = saying(Answer::reply(200, "true"), taken());
        let mut ctx = running(&project, http, false);
        crate::test_support::given_secret(&ctx, "asking", "password");
        let before = unopened_now(&ctx);
        let (_, _, fillers) = crate::seed::run::managed(&ctx).unwrap_or_default();
        let mut baseline = Baseline::new();
        recorded_held(&ctx, &fillers, &mut baseline).await;
        crate::seed::run::save_baseline(&ctx, &baseline);
        let runner = Arc::new(Recording::answering(Ok(answered)));
        ctx.seams.runner = runner.clone();
        ctx.seams.engine = Arc::new(crate::test_support::contracted_engine(&[ASKER]).labelled(
            ASKER,
            Some("another"),
            &[],
        ));

        let said = followed(&ctx, &before).await;

        assert!(
            runner
                .seen()
                .iter()
                .any(|argv| argv.iter().any(|word| word == asked)
                    && argv.last().is_some_and(|last| last == ASKER)),
            "{name}: {:?}",
            runner.seen()
        );
        assert_eq!(
            said.iter()
                .map(|one| {
                    matches!(&one.state, State::Failed { detail } if detail.ends_with(BUSY))
                })
                .collect::<Vec<_>>(),
            [busy],
            "{name}: {said:?}"
        );
    }
}

/// The first step that did not come through is what the turn came to; a dashboard that keeps
/// its own list is no failure of it.
#[test]
fn a_turn_comes_to_the_first_step_that_did_not_come_through() {
    let failed = |why: &str| State::Failed {
        detail: why.to_owned(),
    };
    let skipped = || State::Skipped {
        reason: "it did not answer".to_owned(),
    };
    for (brought, routed, shown, came) in [
        (
            Err(Unrestarted::Refused("busy".to_owned())),
            Some(failed("its table")),
            None,
            failed("busy"),
        ),
        (
            Ok(()),
            Some(failed("its table")),
            Some(failed("its list")),
            failed("its table"),
        ),
        (Ok(()), Some(skipped()), None, skipped()),
        (
            Ok(()),
            Some(State::Wired),
            Some(failed("its list")),
            failed("its list"),
        ),
        (Ok(()), None, Some(skipped()), State::Wired),
    ] {
        assert_eq!(came_to(brought, routed, shown), came);
    }
}

/// **No path of a failed restart says a stored secret**: not the last words of a service that did
/// not come up, and not the engine's of a part it would not start or stop.
#[tokio::test(start_paused = true)]
async fn what_did_not_come_up_is_said_without_a_stored_secret() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("unrisen-withheld");
    let mut ctx = running(&project, saying(Answer::reply(200, "true"), taken()), true);
    crate::test_support::given_secret(&ctx, "asking", "password");
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[ASKER], Lifecycle::Running, Health::Unhealthy)
            .saying(ASKER, "no database at given"),
    );

    let unrisen = crate::settings::restarting::brought_up(&ctx, &[], &[ASKER.to_owned()]).await;

    let said = unrisen.err().map(|one| one.said()).unwrap_or_default();
    assert!(said.contains("no database at <withheld>"), "{said}");

    ctx.seams.runner = Arc::new(Recording::answering(Ok(engine_refuses(
        "the engine is busy with given",
    ))));
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let refused = crate::app::engine::ran(&ctx, &stack, ASKER, false).await;

    let said = refused.err().unwrap_or_default();
    assert!(said.ends_with(BUSY), "{said}");
}

#[tokio::test]
async fn a_rehearsal_closes_nothing_and_asks_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("closing-rehearsed");
    let http = saying(Answer::reply(200, "false"), refused());
    let ctx = running(&project, http.clone(), true).rehearsing();

    assert!(shut(&ctx, &|_| false).await.0.is_empty());

    assert!(!closed(&ctx));
    assert!(http.requests().is_empty());
}

#[tokio::test]
async fn a_request_service_the_operator_runs_is_never_closed() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("opening-unmanaged");
    let ctx = left_alone(running(
        &project,
        saying(Answer::reply(200, "false"), refused()),
        false,
    ));
    let manifest = ctx.stack.checked_manifest(ctx.today()).ok();
    let closed = manifest.map(|manifest| {
        let fillers = crate::app::targets::fillers_here(&ctx, &manifest);
        unopened_here(&ctx, &fillers, (&manifest, &[asking()]))
    });

    assert!(
        closed
            .as_ref()
            .is_some_and(|closed| !closed.contains(ASKER)),
        "{closed:?}"
    );
}

#[tokio::test]
async fn how_a_request_service_stands_is_read_from_the_record_and_its_own_word() {
    let yes = || Answer::reply(200, "true");
    let no = || Answer::reply(200, "false");
    for (name, (recorded, unmanaged), (owned, answers), standing) in [
        (
            "new",
            (false, false),
            (no(), refused()),
            Some(Ownerless::Closed),
        ),
        ("ours", (true, false), (yes(), taken()), None),
        (
            "lost",
            (true, false),
            (no(), refused()),
            Some(Ownerless::Lost),
        ),
        (
            "taken-over",
            (true, false),
            (yes(), refused()),
            Some(Ownerless::Refused),
        ),
        (
            "silent",
            (true, false),
            (Answer::Silent, Answer::Silent),
            Some(Ownerless::Silent),
        ),
        (
            "theirs-unowned",
            (false, true),
            (no(), refused()),
            Some(Ownerless::Nobodys),
        ),
        ("theirs-owned", (false, true), (yes(), refused()), None),
        (
            "theirs-untold",
            (false, true),
            (Answer::reply(500, ""), refused()),
            Some(Ownerless::Unguarded),
        ),
        (
            "theirs-held-before",
            (true, true),
            (Answer::Silent, Answer::Silent),
            None,
        ),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("standing-{name}"));
        let mut ctx = running(&project, saying(owned, answers), recorded);
        if unmanaged {
            ctx = left_alone(ctx);
        }

        let said = unowned_here(&ctx, Asking::Every).await;

        assert_eq!(
            said.iter()
                .find(|one| one.service == ASKER)
                .map(|one| one.standing),
            standing,
            "{name}: {said:?}"
        );
    }
}

/// A part claimed over `owner.claim` stands as its adapter says; a start asks it only while it
/// is closed.
#[tokio::test]
async fn how_a_claimed_part_stands_is_read_from_its_adapters_word() {
    let reached = || {
        let mut installed = contracted("asking", ASKER, "owner.claim");
        for placed in &mut installed.services {
            placed.reached = asking()
                .services
                .first()
                .and_then(|one| one.reached.clone());
        }
        installed
    };
    for (owner, standing) in [
        ("ours", None),
        ("theirs", Some(Ownerless::SignedOut)),
        ("open", Some(Ownerless::Lost)),
        ("settling", Some(Ownerless::Silent)),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("claimed-{owner}"));
        let http = Fake::by_path(vec![(OWNER, holding(owner))]);
        let ctx = running_from(&project, http, (reached(), true));

        let said = unowned_here(&ctx, Asking::Every).await;

        assert_eq!(said.first().map(|one| one.standing), standing, "{owner}");
        assert!(unowned_here(&ctx, Asking::BesideTheClaimed)
            .await
            .is_empty());
    }
    let project = lemonfiber_fixtures::scratch::Scratch::new("claimed-unasked");
    let ctx = running_from(&project, Fake::silent(), (reached(), true));

    let said = unowned_here(&unreachable_there(ctx), Asking::Every).await;

    assert_eq!(
        said.first().map(|one| one.standing),
        Some(Ownerless::Silent)
    );
}

#[tokio::test]
async fn nothing_is_named_of_a_stack_that_cannot_be_read() {
    let nowhere = Source::External(std::path::Path::new("/lemonfiber/no/such/stack"));
    let ctx = a_context().over(nowhere).build();

    assert!(unowned_here(&ctx, Asking::Every).await.is_empty());
    assert!(left_to_the_operator(&ctx, Vec::new()).await.is_empty());
    assert!(unopened_now(&ctx).is_empty());
}

#[tokio::test]
async fn leaving_a_service_nobody_owns_to_the_operator_is_named_before_it_is_done() {
    let declared = || vec![(ASKER.to_owned(), "mine to run".to_owned())];
    for (name, owned, standing) in [
        (
            "nobodys",
            Answer::reply(200, "false"),
            Some(Ownerless::Nobodys),
        ),
        ("owned", Answer::reply(200, "true"), None),
        ("silent", Answer::Silent, Some(Ownerless::Unguarded)),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("leaving-{name}"));
        let ctx = running(&project, saying(owned, refused()), false);

        let said = left_to_the_operator(&ctx, declared()).await;
        let again = left_to_the_operator(&left_alone(ctx), declared()).await;

        assert_eq!(said.first().map(|one| one.standing), standing, "{name}");
        assert!(again.is_empty(), "{name}: it is theirs already");
    }
}

#[tokio::test]
async fn a_seed_says_which_way_a_request_service_is_not_held_and_nothing_of_one_that_is() {
    let yes = || Answer::reply(200, "true");
    for (name, recorded, (owned, answers), refused_it) in [
        ("held", true, (yes(), taken()), None),
        ("changed", true, (yes(), refused()), Some(true)),
        (
            "silent",
            true,
            (Answer::Silent, Answer::Silent),
            Some(false),
        ),
        ("closed", false, (yes(), refused()), Some(false)),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("unsure-{name}"));
        let ctx = running(&project, saying(owned, answers), recorded);

        let said = unsure(&ctx).await;

        assert_eq!(
            said.iter()
                .find(|one| one.connection.contains(ASKER))
                .map(|one| matches!(one.state, crate::seed::State::Refused { .. })),
            refused_it,
            "{name}: {said:?}"
        );
        assert!(unsure(&ctx.rehearsing()).await.is_empty(), "{name}");
    }
    let project = lemonfiber_fixtures::scratch::Scratch::new("unsure-theirs");
    let http = saying(Answer::reply(200, "false"), refused());
    let theirs = left_alone(running(&project, http, false));
    assert!(unsure(&theirs).await.is_empty());
}
