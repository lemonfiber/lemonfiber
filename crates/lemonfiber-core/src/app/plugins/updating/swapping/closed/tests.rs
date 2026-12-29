use std::collections::BTreeMap;
use std::sync::Arc;

use lemonfiber_contract::adapter::UPSTREAM_FILE;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::support::{refused, spoke, Keyed, Recording, Reporting};

use super::super::super::super::aside::{Aside, Returning};
use super::{files, opened, staying, withdrawn, KeptOut, CLOSED};
use crate::app::plugins::updating::restored;
use crate::app::staying::Staying;
use crate::app::targets::{handed_again, record_secret};
use crate::app::Ctx;
use crate::instant::Instant;
use crate::plugin::Installed;
use crate::ports::docker::{Health, Lifecycle};
use crate::ports::process::Failure;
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
        .find(|one| crate::app::staying::holds_accounts(one))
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

/// The version kept of the media server's plugin, `gone` noted with it as removed since.
fn kept(ctx: &Ctx, gone: &[&str]) -> Option<Aside> {
    let was = installed(ctx)?;
    Some(Aside {
        stamp: Instant::from_seconds(1),
        to: was.clone(),
        was,
        claimed: Vec::new(),
        credentials: BTreeMap::new(),
        state: BTreeMap::new(),
        weighs: BTreeMap::new(),
        started: BTreeMap::new(),
        withdrawn: gone.iter().map(|id| (*id).to_owned()).collect(),
        shut: Vec::new(),
    })
}

/// What removing `gone` again came to, and what it left stopped.
async fn removing_shut(ctx: &Ctx, gone: &[&str]) -> Option<(Result<(), String>, Vec<String>)> {
    let staying = Staying {
        now: None,
        removed: gone.iter().map(|id| (*id).to_owned()).collect(),
    };
    keeping_out(ctx, &staying)
        .await
        .map(|(came, out)| (came, out.shut))
}

/// What keeping out everybody but `staying` came to, and what it left stopped and said.
async fn keeping_out(ctx: &Ctx, staying: &Staying) -> Option<(Result<(), String>, KeptOut)> {
    keeping_out_noted(ctx, (staying, true)).await
}

/// [`keeping_out`], where every removal since could be `noted` or not.
async fn keeping_out_noted(
    ctx: &Ctx,
    (staying, noted): (&Staying, bool),
) -> Option<(Result<(), String>, KeptOut)> {
    let aside = kept(ctx, &[])?;
    let stack = crate::app::project::directory(ctx)?;
    let manifest = ctx.stack.manifest().ok()?;
    let on = (&aside.was, stack.as_path(), &[][..]);
    let mut out = KeptOut::default();
    let came = withdrawn(ctx, (staying, noted), on, (&manifest, &aside, &mut out)).await;
    Some((came, out))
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

/// Where nobody was removed and the media server did not say who is in it, an account the
/// older data holds without a password is switched off, and nobody else is.
#[tokio::test(start_paused = true)]
async fn an_account_that_came_back_without_a_password_is_switched_off_and_said() {
    let (ctx, _) = house("closed-open", true);
    let ada = media::member("a7f3", "Ada", true);
    let bea = media::member("b8e4", "Bea", false);
    let http = Fake::by_path_in_turn(media::household(&[ada, bea.clone()], &bea, &[]));
    let ctx = ctx.with_http(http.clone());

    let came = keeping_out(&ctx, &Staying::default()).await;

    assert!(
        came.as_ref().is_some_and(|(came, out)| came.is_ok()
            && out
                .said
                .iter()
                .any(|one| one.target == "Bea"
                    && one.because.contains("came back without a password"))),
        "{came:?}"
    );
    assert_eq!(media::asked_about(&http.requests(), "suspend"), ["b8e4"]);
    assert!(media::asked_about(&http.requests(), "withdraw").is_empty());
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

/// Whoever was not in the household any more is switched off and said, whoever was switched
/// off is again, and whoever was in it stays.
#[tokio::test(start_paused = true)]
async fn whoever_left_without_lemonfiber_is_switched_off_and_said() {
    let (ctx, http) = house("closed-left", true);
    let bea = media::member("b8e4", "Bea", true);
    let mut off = media::member("a7f3", "Ada", true);
    off.access.disabled = true;

    for (now, suspended, said) in [
        (vec![bea.clone(), off], vec!["a7f3"], Vec::new()),
        (vec![bea], vec!["a7f3", "a7f3"], vec!["Ada"]),
    ] {
        let staying = Staying {
            now: Some(now),
            removed: Vec::new(),
        };
        let (came, out) = keeping_out(&ctx, &staying).await.unwrap_or_else(|| {
            unreachable!("the media server is installed");
        });
        assert_eq!(came, Ok(()));
        let targets: Vec<&str> = out.said.iter().map(|one| one.target.as_str()).collect();
        assert_eq!(targets, said);
        assert!(out
            .said
            .iter()
            .all(|one| one.because.contains("lemonfiber reissue Ada")));
        assert_eq!(media::asked_about(&http.requests(), "suspend"), suspended);
        assert!(media::asked_about(&http.requests(), "withdraw").is_empty());
    }
}

/// Somebody who may be in the household now and whom the older data holds switched off is
/// kept off and named.
#[tokio::test(start_paused = true)]
async fn whoever_the_older_data_holds_switched_off_is_kept_off_and_said() {
    let (ctx, _) = house("closed-shut", true);
    let ada = media::member("a7f3", "Ada", true);
    let bea = media::member("b8e4", "Bea", true);
    let mut off = ada.clone();
    off.access.disabled = true;
    let http = Fake::by_path_in_turn(media::household(&[off, bea.clone()], &bea, &[]));
    let ctx = ctx.with_http(http.clone());
    let staying = Staying {
        now: Some(vec![ada, bea]),
        removed: Vec::new(),
    };

    let came = keeping_out(&ctx, &staying).await;

    let named: Vec<&str> = came
        .iter()
        .flat_map(|(_, out)| &out.said)
        .map(|one| one.target.as_str())
        .collect();
    assert_eq!(named, ["Ada"], "{came:?}");
    assert_eq!(media::asked_about(&http.requests(), "suspend"), ["a7f3"]);
}

/// Where what leads the household there cannot be stopped, the undo ends in the engine's
/// words, and nothing is started from the older data.
#[tokio::test(start_paused = true)]
async fn a_door_that_cannot_be_stopped_ends_the_undo() {
    let gone = Failure::NotFound {
        program: "docker".to_owned(),
    };
    for (name, answer, words) in [
        (
            "closed-stuck",
            Ok(refused("the engine is busy")),
            "door: the engine is busy",
        ),
        ("closed-gone", Err(gone), "docker was not found"),
    ] {
        let mut ctx = with_a_door(house(name, true).0);
        let runner = Keyed::answering(vec![("stop", answer)], Ok(spoke("")));
        ctx.seams.runner = runner.clone();

        let came = removing(&ctx, &["b8e4"]).await.and_then(Result::err);

        assert!(
            came.as_ref().is_some_and(|why| why.contains(words)),
            "{came:?}"
        );
        assert!(!runner.ran("up"));
    }
}

/// A password taken off somebody since opens nothing, and the one who administers the media
/// server without a password, as before, is named.
#[tokio::test(start_paused = true)]
async fn a_password_taken_off_since_opens_nothing_and_an_administrator_without_one_is_named() {
    let (ctx, _) = house("closed-reset", true);
    let mut carl = media::member("c1a2", "Carl", false);
    carl.access.administrator = true;
    let bea = media::member("b8e4", "Bea", true);
    let older = [carl.clone(), bea.clone()];
    let http = Fake::by_path_in_turn(media::household(&older, &bea, &[]));
    let ctx = ctx.with_http(http.clone());
    let staying = Staying {
        now: Some(vec![carl, media::member("b8e4", "Bea", false)]),
        removed: Vec::new(),
    };

    let came = keeping_out(&ctx, &staying).await;

    let said = |name: &str, what: &str| {
        came.as_ref().is_some_and(|(came, out)| {
            came.is_ok()
                && out
                    .said
                    .iter()
                    .any(|one| one.target == name && one.because.contains(what))
        })
    };
    assert!(said("Carl", "has no password, as before"), "{came:?}");
    assert!(said("Bea", "that password opens nothing"), "{came:?}");
    assert_eq!(media::asked_about(&http.requests(), "suspend"), ["b8e4"]);
}

/// Where the account lemonfiber signs in with came back without a password it is given the one
/// lemonfiber holds for it, once, and the rest goes on.
#[tokio::test(start_paused = true)]
async fn lemonfibers_own_account_is_given_the_password_held_for_it() {
    for (name, held) in [("closed-own", Some("held-now")), ("closed-own-none", None)] {
        let (ctx, _) = house(name, true);
        let manifest = ctx.stack.manifest();
        let server = manifest
            .ok()
            .and_then(|manifest| crate::app::targets::hosted(&ctx, &manifest));
        let recorded = held
            .map(|held| server.is_some_and(|server| server.record_password(&ctx, held).is_ok()));
        assert_ne!(recorded, Some(false));
        let mut own = media::member("own", "admin", true);
        own.access.administrator = true;
        let refusing = Answer::reply(401, "");
        let mut routes = vec![
            (
                media::identity("household"),
                vec![refusing.clone(), refusing, media::answered(&[&own])],
            ),
            (media::identity("claim"), vec![media::answered(&true)]),
        ];
        routes.extend(media::household(&[], &own, &[]));
        let http = Fake::by_path_in_turn(routes);
        let ctx = ctx
            .with_http(http.clone())
            .with_patience(std::time::Duration::from_secs(5));
        let staying = Staying {
            now: Some(vec![own]),
            removed: Vec::new(),
        };

        let came = keeping_out(&ctx, &staying).await;

        assert!(
            came.as_ref().is_some_and(|(came, _)| came.is_ok()),
            "{came:?}"
        );
        let given: Vec<String> = media::asked(&http.requests(), "claim")
            .iter()
            .filter_map(|asked| asked.get("password")?.as_str().map(str::to_owned))
            .collect();
        assert_eq!(
            given,
            held.map(str::to_owned).into_iter().collect::<Vec<_>>()
        );
    }
}

/// A media server set up anew since tells nobody apart: nobody is switched off, whoever is
/// noted is removed, and where a removal could not be noted the undo goes no further.
#[tokio::test(start_paused = true)]
async fn a_media_server_set_up_anew_switches_nobody_off() {
    let (ctx, http) = house("closed-anew", true);
    let staying = Staying {
        now: Some(vec![media::member("new", "Ada", true)]),
        removed: vec!["b8e4".to_owned()],
    };

    let refused = keeping_out_noted(&ctx, (&staying, false)).await;
    let why = refused.and_then(|(came, _)| came.err()).unwrap_or_default();
    assert!(why.contains("a removal could not be noted"), "{why}");
    assert!(media::asked_about(&http.requests(), "withdraw").is_empty());

    let came = keeping_out(&ctx, &staying).await;

    assert!(came.is_some_and(|(came, out)| came.is_ok()
        && out.said.len() == 1
        && out
            .said
            .iter()
            .all(|one| one.because.contains("set up anew"))));
    assert!(media::asked_about(&http.requests(), "suspend").is_empty());
    assert_eq!(media::asked_about(&http.requests(), "withdraw"), ["b8e4"]);
}

/// The last account that administers the media server is left on, and said with why.
#[tokio::test(start_paused = true)]
async fn the_last_who_administers_the_media_server_is_left_on_and_said() {
    let (ctx, _) = house("closed-last", true);
    let bea = media::member("b8e4", "Bea", true);
    let mut ada = media::member("a7f3", "Ada", true);
    ada.access.administrator = true;
    let http = Fake::by_path_in_turn(media::household(&[ada, bea.clone()], &bea, &[]));
    let ctx = ctx.with_http(http.clone());
    let staying = Staying {
        now: Some(vec![bea]),
        removed: Vec::new(),
    };

    let came = keeping_out(&ctx, &staying).await;

    assert!(
        came.as_ref().is_some_and(|(came, out)| came.is_ok()
            && out.said.iter().any(|one| one.target == "Ada"
                && one
                    .because
                    .contains("it is the last that administers jellyfin"))),
        "{came:?}"
    );
    assert!(media::asked_about(&http.requests(), "suspend").is_empty());
}

/// An overlay publishing the media server or putting it on the host's network is read with
/// neither, after the closed project, and what is written for it is gone once it ran.
#[tokio::test(start_paused = true)]
async fn an_overlay_opens_nothing_while_somebody_removed_is_in() {
    for opening in [
        "ports: ['8096:8096']",
        "ports: [{ target: 8096, published: 8096 }]",
        "network_mode: host",
    ] {
        let runner = Arc::new(Recording::answering(Ok(spoke(""))));
        let (mut ctx, _) = house("closed-overlaid", true);
        let overlay = overlaid(
            &mut ctx,
            &format!("services:\n  jellyfin:\n    {opening}\n"),
        );
        ctx.seams.runner = runner.clone();
        let written = installed(&ctx).map(|would| files(&ctx, &would));
        let last = written.and_then(Result::ok).and_then(|mut all| all.pop());
        assert_eq!(last.as_deref(), Some("services:\n  jellyfin: {}\n"));

        assert_eq!(removing(&ctx, &["b8e4"]).await, Some(Ok(())));

        let seen = runner.seen();
        let start = asked(&runner, &["up", CLOSED]).and_then(|at| seen.get(at));
        let read: Vec<&str> = start
            .into_iter()
            .flatten()
            .filter(|word| {
                std::path::Path::new(word)
                    .extension()
                    .is_some_and(|end| end == "yml")
            })
            .filter_map(|word| word.rsplit('/').next())
            .collect();
        assert_eq!(read, [CLOSED, "1.lemonfiber-closed.yml"], "{seen:?}");
        let stack = crate::app::project::directory(&ctx).unwrap_or_default();
        assert!(!stack.join(CLOSED).exists() && !stack.join("1.lemonfiber-closed.yml").exists());
        assert!(overlay.exists());
    }
}

/// `text` written as the operator's overlay of `ctx`.
fn overlaid(ctx: &mut Ctx, text: &str) -> std::path::PathBuf {
    let at = ctx
        .settings
        .env_file
        .as_ref()
        .map(|env| env.with_file_name("overlay.yml"))
        .unwrap_or_default();
    assert!(std::fs::write(&at, text).is_ok());
    ctx.settings.overlays = vec![at.clone()];
    at
}

/// Where whoever was removed since cannot be told, or the media server not be closed, an undo
/// is refused with why before anything stops.
#[tokio::test(start_paused = true)]
async fn an_undo_that_could_let_somebody_removed_in_is_refused() {
    let (mut ctx, http) = house("closed-judged", true);
    let runner = Arc::new(Recording::answering(Ok(spoke(""))));
    ctx.seams.runner = runner.clone();
    let at = crate::app::project::directory(&ctx).unwrap_or_default();
    let judged = |ctx: &Ctx, gone: &[&str]| {
        let mut aside = kept(ctx, gone);
        if let Some(aside) = &mut aside {
            aside.state = BTreeMap::from([("jellyfin".to_owned(), Vec::new())]);
        }
        let (ctx, at) = (ctx.clone(), at.clone());
        async move {
            let aside = aside?;
            let manifest = ctx.stack.manifest().ok()?;
            let returning = Returning {
                aside: &aside,
                at: &at,
            };
            Some(staying(&ctx, &returning, &manifest).await)
        }
    };
    let why = |came: Option<Result<Option<Staying>, Box<crate::error::Problem>>>| {
        came.and_then(Result::err)
            .map(|refused| refused.meaning)
            .unwrap_or_default()
    };

    let said = why(judged(&ctx, &[]).await);
    assert!(said.contains("a removal could not be noted"), "{said}");

    assert!(std::fs::create_dir_all(&at).is_ok());
    assert!(std::fs::write(at.join("noted"), "").is_ok());
    let nobody = judged(&ctx, &[]).await.and_then(Result::ok).flatten();
    assert_eq!(nobody, Some(Staying::default()));

    overlaid(&mut ctx, "include: [other.yml]\n");
    for gone in [&[][..], &["b8e4"]] {
        let said = why(judged(&ctx, gone).await);
        assert!(
            said.contains("overlay.yml: it includes another file"),
            "{said}"
        );
    }

    ctx.settings.overlays = vec![at.join("gone.yml")];
    let said = why(judged(&ctx, &["b8e4"]).await);
    assert!(said.contains("gone.yml: it cannot be read"), "{said}");

    ctx.settings.overlays = Vec::new();
    let gone = judged(&ctx, &["b8e4"]).await.and_then(Result::ok).flatten();
    assert_eq!(gone.map(|one| one.removed), Some(vec!["b8e4".to_owned()]));
    assert!(!runner.ran("up") && !runner.ran("stop"));
    assert!(media::asked_about(&http.requests(), "withdraw").is_empty());
}

/// Remove Bea as an operator does, answering the offer a reading of it makes: what the report
/// says beside it, or nothing where she was not removed.
async fn bea_removed(ctx: &Ctx) -> Option<Vec<String>> {
    let read = crate::app::remove::remove(ctx, "Bea".to_owned(), None).await;
    let offer = read.ok()?.offer;
    let done = crate::app::remove::remove(ctx, "Bea".to_owned(), Some(&offer)).await;
    done.ok()
        .filter(|one| one.confirmed)
        .map(|one| one.findings)
}

/// Where the version kept of the media server's plugin is, laid there with nobody noted.
fn laid(ctx: &Ctx) -> std::path::PathBuf {
    let at = crate::app::targets::layout(ctx)
        .map(|paths| paths.earlier().join(media::PLUGIN))
        .unwrap_or_default();
    assert!(crate::config::store::write(&at.join("noted"), "").is_ok());
    let about = at.join("about.json");
    assert!(crate::app::record::keep(Some(&about), &kept(ctx, &[])).is_ok());
    at
}

/// Everybody noted as removed with the version kept at `at`.
fn noted(at: &std::path::Path) -> Option<Vec<String>> {
    crate::app::record::kept::<Option<Aside>>(Some(&at.join("about.json"))).map(|one| one.withdrawn)
}

/// A removal is noted with the version kept, holding the stack while it goes, and not where
/// the media server kept the account.
#[tokio::test(start_paused = true)]
async fn a_removal_is_noted_with_the_version_kept() {
    let (ctx, _) = house("closed-noted", true);
    let at = laid(&ctx);
    let findings = bea_removed(&ctx).await.unwrap_or_default();
    assert!(
        findings.iter().all(|one| !one.contains("noted")),
        "{findings:?}"
    );
    assert_eq!(noted(&at), Some(vec!["b8e4".to_owned()]));
    assert!(at.join("noted").exists());

    let (ctx, _) = house("closed-unremoved", false);
    let at = laid(&ctx);
    assert_eq!(bea_removed(&ctx).await, None);
    assert_eq!(noted(&at), Some(Vec::new()));
}

/// Where a removal cannot be noted with a version kept the report says so, and that version
/// no longer says everybody removed is.
#[tokio::test(start_paused = true)]
async fn a_removal_that_cannot_be_noted_says_so() {
    let (ctx, _) = house("closed-unnoted", true);
    let at = laid(&ctx);
    assert!(std::fs::write(at.join("about.json"), "{").is_ok());

    let findings = bea_removed(&ctx).await.unwrap_or_default();

    assert!(
        findings
            .iter()
            .any(|one| one.contains("they could not be noted as removed")
                && one.contains("only while jellyfin says who is in the household")),
        "{findings:?}"
    );
    assert!(!at.join("noted").exists());
}

/// Where not even that can be written down, the report says what to take away.
#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_removal_that_leaves_no_mark_names_the_directory_to_take_away() {
    use std::os::unix::fs::PermissionsExt as _;

    let (ctx, _) = house("closed-unmarked", true);
    let at = laid(&ctx);
    let mode = |mode| std::fs::set_permissions(&at, std::fs::Permissions::from_mode(mode));
    assert!(mode(0o500).is_ok());

    let findings = bea_removed(&ctx).await.unwrap_or_default();

    assert!(mode(0o700).is_ok());
    assert!(
        findings
            .iter()
            .any(|one| one.contains("would let them in again")
                && one.contains(&at.display().to_string())),
        "{findings:?}"
    );
}

/// The last who administers the media server, back without the password they have, turns the
/// undo back, and why is said in words of its own.
#[tokio::test(start_paused = true)]
async fn the_last_administrator_back_without_a_password_lets_nobody_in() {
    let (ctx, _) = house("closed-unlocked", true);
    let mut ada = media::member("a7f3", "Ada", true);
    ada.access.administrator = true;
    let now = ada.clone();
    ada.claimed = false;
    let http = Fake::by_path_in_turn(media::household(&[ada.clone()], &ada, &[]));
    let ctx = ctx.with_http(http.clone());
    let staying = Staying {
        now: Some(vec![now]),
        removed: Vec::new(),
    };

    let came = keeping_out(&ctx, &staying).await;

    let why = came.and_then(|(came, _)| came.err()).unwrap_or_default();
    assert!(
        why.starts_with("Ada administers") && why.contains("came back without a password"),
        "{why}"
    );
    assert!(media::asked_about(&http.requests(), "suspend").is_empty());
}

/// The adapter of the media server is given the administrator's credential again wherever a
/// version is put on or back on, since no copy of its directory holds one: the one held now,
/// where it was replaced since. Where the store, the stack or the file is in the way, that is
/// said.
#[tokio::test(start_paused = true)]
async fn a_version_put_on_is_given_the_administrators_credential_again() {
    let (mut ctx, _) = house("closed-handed", true);
    ctx.settings.data_root = Some("/srv/media".into());
    let stack = crate::app::project::directory(&ctx).unwrap_or_default();
    let at = crate::plugin::configuration(&stack, media::ADAPTER).join(UPSTREAM_FILE);
    let was = installed(&ctx).unwrap_or_else(|| unreachable!("the media server is installed"));
    let manifest = ctx.stack.manifest();
    let manifest = manifest.unwrap_or_else(|why| unreachable!("{why}"));
    let handed = || std::fs::read_to_string(&at).is_ok_and(|text| text.contains("a-password"));
    assert!(!handed());

    assert_eq!(handed_again(&ctx, &manifest, &was), Ok(()));
    assert!(handed());

    let key = crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY;
    assert!(record_secret(&ctx, key, "another-one", "a test").is_ok());
    let stamp = Instant::from_seconds(1);
    let _ = restored(&ctx, (&was, &[]), &stack, stamp).await;
    assert!(std::fs::read_to_string(&at).is_ok_and(|text| text.contains("another-one")));
    assert!(!handed());

    let mut unread = ctx.clone();
    unread.stack = crate::test_support::nowhere();
    assert!(!restored(&unread, (&was, &[]), &stack, stamp).await.placed);

    assert!(std::fs::remove_file(&at).is_ok());
    assert!(std::fs::create_dir_all(at.join("in-the-way")).is_ok());
    assert!(handed_again(&ctx, &manifest, &was).is_err());
    assert!(std::fs::remove_dir_all(&at).is_ok());

    let secrets = crate::settings::secrets_at(&ctx).unwrap_or_default();
    assert!(std::fs::remove_file(&secrets).is_ok());
    assert!(std::fs::create_dir(&secrets).is_ok());
    assert!(handed_again(&ctx, &manifest, &was).is_err());
    assert!(!restored(&ctx, (&was, &[]), &stack, stamp).await.placed);
    assert!(!at.exists());
}
