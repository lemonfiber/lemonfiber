use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{refused, spoke, Keyed, Recording, Reporting};

use super::super::super::super::aside::{Aside, Returning};
use super::{opened, withdrawn, CLOSED};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::plugin::Installed;
use crate::ports::docker::{Health, Lifecycle};
use crate::test_support::{a_context, a_placed, an_installed, env_at, media};

/// What stands between the household and the media server.
const DOOR: &str = "door";

/// A house of Ada and Bea whose media server runs from its plugin and takes an account
/// away where `withdraws`.
fn house(name: &str, withdraws: bool) -> (Ctx, Arc<Fake>) {
    let env_file = env_at(name, "a-password");
    let (ada, bea) = (
        media::member("a7f3", "Ada", true),
        media::member("b8e4", "Bea", true),
    );
    let mut routes = media::household(&[ada, bea.clone()], &bea, &[]);
    if !withdraws {
        routes.insert(0, ("/withdraw", vec![Answer::reply(500, "{}")]));
    }
    let http = Fake::by_path_in_turn(routes);
    let ctx = a_context()
        .engine(Arc::new(media::running()))
        .settings(crate::config::Settings {
            env_file: Some(env_file.to_path_buf()),
            stack_dir: Some(env_file.with_file_name("data").join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(env_file)
        .build()
        .with_http(http.clone())
        .with_patience(std::time::Duration::ZERO);
    media::moved_in(&ctx);
    (ctx, http)
}

/// The media server's plugin, as it is installed there.
fn installed(ctx: &Ctx) -> Option<Installed> {
    crate::app::plugins::read_or_empty(ctx)
        .installed()
        .iter()
        .find(|one| super::holds_accounts(one))
        .cloned()
}

/// `ctx` with the door in front of its media server installed and running.
fn with_a_door(mut ctx: Ctx) -> Ctx {
    let mut register = crate::app::plugins::read_or_empty(&ctx);
    let door = a_placed(DOOR, &["stream.guard"], Some(8096));
    assert!(register.record(an_installed(DOOR, vec![door])).is_ok());
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    ctx.seams.engine = Arc::new(
        Reporting::holding(&[media::ADAPTER, DOOR], Lifecycle::Running, Health::Healthy)
            .forwarding(&[(
                media::ADAPTER,
                "127.0.0.1",
                media::PORT,
                media::MOVED.contract(),
            )]),
    );
    ctx
}

/// Where the first command `runner` was asked that carries every one of `words` stands.
fn asked(runner: &Recording, words: &[&str]) -> Option<usize> {
    runner.seen().iter().position(|argv| {
        words
            .iter()
            .all(|word| argv.iter().any(|said| said.ends_with(word)))
    })
}

/// What removing `gone` again came to where nothing it leaves stopped is asked after.
async fn removing(ctx: &Ctx, gone: &[&str]) -> Option<Result<(), String>> {
    removing_shut(ctx, gone).await.map(|(came, _)| came)
}

/// What removing `gone` again came to, and what it left stopped.
async fn removing_shut(ctx: &Ctx, gone: &[&str]) -> Option<(Result<(), String>, Vec<String>)> {
    let was = installed(ctx)?;
    let aside = Aside {
        stamp: Instant::from_seconds(1),
        to: was.clone(),
        was,
        claimed: Vec::new(),
        credentials: BTreeMap::new(),
        state: BTreeMap::new(),
        withdrawn: gone.iter().map(|id| (*id).to_owned()).collect(),
        shut: Vec::new(),
    };
    let stack = crate::app::project::directory(ctx)?;
    let returning = Returning {
        aside: &aside,
        at: &stack,
    };
    let manifest = ctx.stack.manifest().ok()?;
    let on = (&aside.was, stack.as_path(), &[][..]);
    let mut shut = Vec::new();
    let came = withdrawn(ctx, &returning, on, (&manifest, &aside, &mut shut)).await;
    Some((came, shut))
}

#[tokio::test(start_paused = true)]
async fn somebody_removed_since_is_removed_again_before_the_household_can_sign_in() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (mut ctx, http) = house("closed-removed", true);
    ctx.seams.runner = runner.clone();

    assert_eq!(removing(&ctx, &["b8e4", "gone"]).await, Some(Ok(())));

    let asked: Vec<String> = http
        .requests()
        .into_iter()
        .filter(|request| request.url.contains("/withdraw"))
        .map(|request| request.body.unwrap_or_default())
        .collect();
    assert_eq!(asked.len(), 1);
    assert!(asked.iter().all(|body| body.contains("b8e4")), "{asked:?}");
    assert!(runner
        .seen()
        .iter()
        .any(|argv| argv.iter().any(|word| word.ends_with(CLOSED))));
    let left = crate::app::project::directory(&ctx).map(|stack| stack.join(CLOSED));
    assert_eq!(left.map(|at| at.exists()), Some(false));
}

/// The door stops before the older data comes on and starts once nobody removed is in it.
#[tokio::test(start_paused = true)]
async fn the_door_is_stopped_until_nobody_removed_is_left() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, _) = house("closed-door", true);
    let mut ctx = with_a_door(ctx);
    ctx.seams.runner = runner.clone();

    let came = removing_shut(&ctx, &["b8e4"]).await;

    assert_eq!(came, Some((Ok(()), Vec::new())));
    let stopped = asked(&runner, &["stop", DOOR]);
    let on = asked(&runner, &["up", CLOSED]);
    let started = asked(&runner, &["up", DOOR]);
    assert!(
        stopped.is_some() && stopped < on && on < started,
        "{:?}",
        runner.seen()
    );
}

/// Where somebody could not be removed again the door stays stopped, and starts once the
/// version before is on, and no sooner.
#[tokio::test(start_paused = true)]
async fn the_door_stays_stopped_where_somebody_could_not_be_removed_again() {
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    let (ctx, _) = house("closed-door-held", false);
    let mut ctx = with_a_door(ctx);
    ctx.seams.runner = runner.clone();

    let (came, shut) = removing_shut(&ctx, &["b8e4"])
        .await
        .unwrap_or((Ok(()), Vec::new()));

    assert!(came.is_err());
    assert_eq!(shut, vec![DOOR.to_owned()]);
    assert_eq!(asked(&runner, &["up", DOOR]), None);

    assert_eq!(opened(&ctx, &shut).await, None);
    assert!(asked(&runner, &["up", DOOR]).is_some());

    ctx.seams.runner = Keyed::answering(vec![("up", Ok(refused("no")))], Ok(spoke("")));
    let unrisen = opened(&ctx, &shut).await.unwrap_or_default();
    assert!(
        unrisen.contains("door: it did not come up again"),
        "{unrisen}"
    );
    assert_eq!(opened(&ctx, &[]).await, None);
}

/// Every service of a plugin that leads the household on, and the stack's own that does.
#[test]
fn what_leads_the_household_on_is_every_service_of_the_plugin_that_does() {
    let ctx = a_context().build();
    let mut manifest = ctx.stack.manifest().unwrap_or_else(|why| {
        unreachable!("the carried stack reads: {why:?}");
    });
    manifest.services.truncate(1);
    let own: Vec<String> = manifest
        .services
        .iter_mut()
        .map(|service| {
            service.provides = vec!["stream.guard".to_owned()];
            service.id.clone()
        })
        .collect();
    let proxy = an_installed(
        "caddy",
        vec![
            a_placed("caddy", &[], Some(80)),
            a_placed("caddy-adapter", &["proxy.front"], None),
        ],
    );
    let other = an_installed("komga", vec![a_placed("komga", &["media.serve"], None)]);

    let found = super::leading(&manifest, &[proxy, other]);

    let brought = ["caddy", "caddy-adapter"].map(str::to_owned);
    let mut expected: Vec<String> = own.into_iter().chain(brought).collect();
    expected.sort();
    expected.dedup();
    assert_eq!(found, expected);
}

#[tokio::test(start_paused = true)]
async fn nobody_removed_since_asks_nothing() {
    let (ctx, http) = house("closed-nobody", true);

    assert_eq!(removing(&ctx, &[]).await, Some(Ok(())));
    assert!(http.requests().is_empty());
}

#[tokio::test(start_paused = true)]
async fn somebody_who_cannot_be_removed_again_is_said_with_why() {
    let (ctx, _) = house("closed-refused", false);
    let said = removing(&ctx, &["b8e4"]).await.and_then(Result::err);
    assert!(said.is_some_and(|why| why.contains("Bea")));

    let (mut ctx, _) = house("closed-unstarted", true);
    ctx.seams.runner = Keyed::answering(vec![("up", Ok(refused("no")))], Ok(spoke("")));
    let said = removing(&ctx, &["b8e4"]).await.and_then(Result::err);
    assert!(said.is_some_and(|why| why.contains("refused to start")));

    let (ctx, _) = house("closed-unwritten", true);
    let at = crate::app::project::directory(&ctx)
        .unwrap_or_default()
        .join(CLOSED);
    assert!(std::fs::create_dir_all(at.join("in-the-way")).is_ok());
    let said = removing(&ctx, &["b8e4"]).await.and_then(Result::err);
    assert!(said.is_some_and(|why| why.contains("could not be written")));

    let (ctx, _) = house("closed-silent", true);
    let ctx = ctx
        .with_http(Fake::always(Answer::reply(500, "{}")))
        .with_patience(std::time::Duration::from_secs(1));
    let said = removing(&ctx, &["b8e4"]).await.and_then(Result::err);
    assert!(said.is_some_and(|why| why.contains("did not answer")));
}
