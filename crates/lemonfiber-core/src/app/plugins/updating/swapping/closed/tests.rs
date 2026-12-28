use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{refused, spoke, Keyed, Recording};

use super::super::super::super::aside::{Aside, Returning};
use super::{withdrawn, CLOSED};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::plugin::Installed;
use crate::test_support::{a_context, env_at, media};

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

/// What removing `gone` again came to, and the project its services were started from.
async fn removing(ctx: &Ctx, gone: &[&str]) -> Option<Result<(), String>> {
    let was = installed(ctx)?;
    let aside = Aside {
        stamp: Instant::from_seconds(1),
        to: was.clone(),
        was,
        claimed: Vec::new(),
        credentials: BTreeMap::new(),
        state: Vec::new(),
        withdrawn: gone.iter().map(|id| (*id).to_owned()).collect(),
    };
    let stack = crate::app::project::directory(ctx)?;
    let returning = Returning {
        aside: &aside,
        at: &stack,
    };
    let manifest = ctx.stack.manifest().ok()?;
    let on = (&aside.was, stack.as_path(), &[][..]);
    Some(withdrawn(ctx, &returning, on, &manifest).await)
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

    let (ctx, _) = house("closed-silent", true);
    let ctx = ctx
        .with_http(Fake::always(Answer::reply(500, "{}")))
        .with_patience(std::time::Duration::from_secs(1));
    let said = removing(&ctx, &["b8e4"]).await.and_then(Result::err);
    assert!(said.is_some_and(|why| why.contains("did not answer")));
}
