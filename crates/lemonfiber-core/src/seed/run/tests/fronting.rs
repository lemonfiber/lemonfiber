//! The household's proxy, applied a route for every household service of every plugin.

use super::super::following::{reinstalled, rerouted, unasked};
use super::super::fronting::{refront, republished, seed_routes, served};
use super::*;
use crate::instant::Instant;
use crate::ports::service::{Route, Routing, Tls};

/// Where a proxy is asked what it serves.
const ROUTING: &str = "/lemonfiber/proxy.front/v1/routing";

/// Where a proxy is handed a routing table.
const APPLY: &str = "/lemonfiber/proxy.front/v1/apply";

/// A plugin `routed` whose service `proxy`, which the household reaches, speaks
/// `proxy.front` where `speaking`: the proxy, which is given no route to itself.
fn the_proxy(speaking: bool) -> crate::plugin::Installed {
    let mut installed = crate::test_support::contracted("routed", "proxy", "proxy.front");
    for placed in &mut installed.services {
        placed.reached = Some(crate::plugin::Reached::Household {
            port: 80,
            hostname: "front".to_owned(),
            group: None,
        });
        if !speaking {
            placed.speaks.clear();
        }
    }
    installed
}

/// A plugin whose one service the household reaches at `comics`.
fn the_comics() -> crate::plugin::Installed {
    let mut placed = crate::test_support::a_placed("komga", &[], Some(25600));
    placed.reached = Some(crate::plugin::Reached::Household {
        port: 25600,
        hostname: "comics".to_owned(),
        group: None,
    });
    crate::test_support::an_installed("comics", vec![placed])
}

/// The route the comics are served at, with no domain recorded.
fn comics_route() -> Route {
    Route {
        name: "comics.home.local".to_owned(),
        host: "komga".to_owned(),
        port: 25600,
        lan: None,
    }
}

/// A table holding `routes`, its TLS obtained by the proxy.
fn table(routes: Vec<Route>) -> String {
    serde_json::to_string(&Routing {
        tls: Tls::Automatic,
        routes,
    })
    .unwrap_or_default()
}

/// A proxy answering what it serves with each of `served` in turn, and every table it is
/// handed with `applied`.
fn proxying(served: Vec<Answer>, applied: Answer) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![(ROUTING, served), (APPLY, vec![applied])])
}

/// Every table a proxy was handed.
fn applied(http: &Fake) -> Vec<Routing> {
    #[derive(serde::Deserialize)]
    struct Told {
        table: Routing,
    }
    http.requests()
        .into_iter()
        .filter(|one| one.url.ends_with(APPLY))
        .filter_map(|one| serde_json::from_str::<Told>(one.body.as_deref()?).ok())
        .map(|told| told.table)
        .collect()
}

/// [`the_proxy`] beside [`the_comics`].
fn installed(speaking: bool) -> Vec<crate::plugin::Installed> {
    vec![the_proxy(speaking), the_comics()]
}

/// Who fills each ask with `installed` beside no stack service, `routed` trusted.
fn filled(
    project: &std::path::Path,
    installed: &[crate::plugin::Installed],
) -> crate::wiring::Fillers {
    fillers_trusting(
        Vec::new(),
        installed,
        project,
        &beside_the_bundle(&first_party("routed")),
    )
}

/// What the step settled in, where it ran.
async fn seeded(ctx: &Ctx, project: &std::path::Path, speaking: bool) -> Option<State> {
    let installed = installed(speaking);
    seed_routes(
        ctx,
        &[],
        &installed,
        &filled(project, &installed),
        &crate::baseline::Baseline::new(),
    )
    .await
    .map(|wiring| wiring.state)
}

#[tokio::test]
async fn the_proxy_is_applied_a_route_for_every_household_service_and_then_holds_it() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-applied");
    let http = proxying(
        vec![
            Answer::reply(200, table(Vec::new())),
            Answer::reply(200, table(vec![comics_route()])),
        ],
        Answer::reply(204, ""),
    );
    let ctx = contracted_ctx(&project, "proxy", true, http.clone());

    assert_eq!(seeded(&ctx, &project, true).await, Some(State::Wired));
    assert_eq!(
        applied(&http),
        vec![Routing {
            tls: Tls::Automatic,
            routes: vec![comics_route()],
        }]
    );
    assert_eq!(
        seeded(&ctx, &project, true).await,
        Some(State::AlreadyWired)
    );
    assert_eq!(applied(&http).len(), 1, "nothing was handed over again");
}

#[tokio::test]
async fn a_rehearsal_says_which_names_it_would_serve_and_hands_over_nothing() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-rehearsed");
    let http = proxying(
        vec![Answer::reply(200, table(Vec::new()))],
        Answer::reply(204, ""),
    );
    let mut ctx = contracted_ctx(&project, "proxy", true, http.clone());
    ctx.dry_run = true;

    let state = seeded(&ctx, &project, true).await;

    assert!(
        matches!(&state, Some(State::WouldWire { yours: Some(yours), ours: Some(ours) })
            if yours == "no names" && ours.starts_with("comics.home.local")),
        "{state:?}"
    );
    assert!(applied(&http).is_empty());
}

#[tokio::test]
async fn a_proxy_that_does_not_answer_or_refuses_the_table_is_said_to() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-unanswered");
    let silent = proxying(vec![Answer::reply(500, "")], Answer::reply(204, ""));
    let ctx = contracted_ctx(&project, "proxy", true, silent.clone());
    assert!(matches!(
        seeded(&ctx, &project, true).await,
        Some(State::Failed { .. })
    ));
    assert!(applied(&silent).is_empty());

    let refusing = proxying(
        vec![Answer::reply(200, table(Vec::new()))],
        Answer::reply(500, ""),
    );
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-refused");
    let ctx = contracted_ctx(&project, "proxy", true, refusing);
    let state = seeded(&ctx, &project, true).await;
    assert!(matches!(&state, Some(State::Failed { .. })), "{state:?}");
}

#[tokio::test]
async fn nothing_is_said_where_nothing_speaks_proxy_front() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-unspoken");
    let http = proxying(
        vec![Answer::reply(200, table(Vec::new()))],
        Answer::reply(204, ""),
    );
    let ctx = contracted_ctx(&project, "proxy", true, http.clone());

    assert_eq!(seeded(&ctx, &project, false).await, None);
    let comics = vec![the_comics()];
    assert_eq!(
        seed_routes(
            &ctx,
            &[],
            &comics,
            &filled(&project, &comics),
            &crate::baseline::Baseline::new()
        )
        .await,
        None
    );
    assert!(http.requests().is_empty());
}

/// A context reaching the proxy over `http`, chosen to fill `proxy.front`, with `installed`
/// recorded as installed beside the stack.
fn proxied_beside(
    project: &std::path::Path,
    http: Arc<Fake>,
    installed: Vec<crate::plugin::Installed>,
) -> Ctx {
    let ctx = contracted_ctx(project, "proxy", true, http);
    let stack =
        project_directory(&ctx.stack, ctx.settings.stack_dir.as_deref()).unwrap_or_default();
    let key = crate::plugin::key_file(&stack, "proxy");
    let _ = std::fs::create_dir_all(key.parent().unwrap_or(&stack));
    let _ = std::fs::write(&key, crate::test_support::CONTRACTED_KEY);
    assert!(crate::config::store::set(
        ctx.settings.env_file.as_deref().unwrap_or(project),
        crate::wiring::FILLS_KEY,
        "proxy.front=proxy",
    )
    .is_ok());
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
    let mut register = crate::plugin::Register::empty();
    for one in installed {
        assert!(register.record(one).is_ok());
    }
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    ctx
}

#[tokio::test]
async fn the_proxy_is_applied_again_over_what_is_installed_and_read_back() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-refronted");
    let http = proxying(
        vec![Answer::reply(200, table(vec![comics_route()]))],
        Answer::reply(204, ""),
    );
    let ctx = proxied_beside(&project, http.clone(), installed(true));

    assert_eq!(refront(&ctx).await, Some(State::Wired));
    assert!(applied(&http)
        .iter()
        .all(|table| table.routes.contains(&comics_route())
            && table.routes.iter().all(|route| route.host != "proxy")));
    assert_eq!(served(&ctx).await, vec![comics_route()]);
}

#[tokio::test]
async fn nothing_is_applied_or_read_where_the_stack_or_its_proxy_cannot_be() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-unread");
    let http = proxying(
        vec![Answer::reply(200, table(Vec::new()))],
        Answer::reply(204, ""),
    );
    let ctx = contracted_ctx(&project, "proxy", true, http.clone());

    assert_eq!(refront(&ctx).await, None);
    assert!(served(&ctx).await.is_empty());

    let mut stackless = ctx;
    stackless.stack = crate::test_support::nowhere();
    assert_eq!(refront(&stackless).await, None);
    assert!(served(&stackless).await.is_empty());
    assert!(http.requests().is_empty());
}

/// The comics, claimed against an account outside the house through an adapter handed a
/// code that lapses.
fn the_coded_comics() -> crate::plugin::Installed {
    let mut installed = crate::test_support::contracted("comics", "komga-adapter", "owner.claim");
    for adapter in &mut installed.services {
        adapter.provides.clear();
        adapter.fronts = Some("komga".to_owned());
        adapter
            .upstream
            .insert("claim_code".to_owned(), "claim-code".to_owned());
    }
    installed.services.extend(the_comics().services);
    installed.declared.secrets = vec![crate::plugin::Secret {
        id: "claim-code".to_owned(),
        of: "komga".to_owned(),
        why: "The code the account shows".to_owned(),
        minted: false,
        serves: None,
        was: None,
        needs: lemonfiber_manifest::container::choices::Needs::new(),
        needed_to_start: false,
        lapses_s: Some(240),
        captured: false,
    }];
    installed
}

/// A baseline recording a claim of the comics as `claimed`, where it records one.
fn claimed(claimed: Option<&str>) -> crate::baseline::Baseline {
    let mut baseline = crate::baseline::Baseline::new();
    if let Some(claimed) = claimed {
        baseline.record(
            "komga",
            super::super::owning::FIELD,
            claimed,
            Instant::from_seconds(1_793_404_800),
        );
    }
    baseline
}

#[tokio::test]
async fn a_part_not_yet_the_households_has_no_route_until_its_claim_is_recorded_and_drift_drops_it()
{
    for (name, recorded, routed) in [
        ("unclaimed", None, false),
        ("claimed", Some("ours"), true),
        ("no longer ours", Some("not-ours"), false),
    ] {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("front-coded-{name}"));
        let http = proxying(
            vec![Answer::reply(200, table(Vec::new()))],
            Answer::reply(204, ""),
        );
        let ctx = contracted_ctx(&project, "proxy", true, http.clone());
        let installed = vec![the_proxy(true), the_coded_comics()];
        let trusted: Vec<_> = first_party("routed")
            .into_iter()
            .chain(first_party("comics"))
            .collect();
        let fillers = fillers_trusting(
            Vec::new(),
            &installed,
            &project,
            &beside_the_bundle(&trusted),
        );

        let state = seed_routes(&ctx, &[], &installed, &fillers, &claimed(recorded)).await;

        let routes: Vec<Route> = applied(&http)
            .into_iter()
            .flat_map(|table| table.routes)
            .collect();
        let expected = if routed {
            vec![comics_route()]
        } else {
            Vec::new()
        };
        assert_eq!(routes, expected, "{name}: {state:?}");
    }
}

/// A plugin whose one service the household reaches at `waiting` once the operator gives it
/// the key it waits for.
const WAITING: &str = r#"
schema_version = 1

[plugin]
id          = "waiting"
name        = "Waiting"
version     = "1.0.0"
description = "Serves the household a page once it is given its key"
without_it  = "The page stays away"
upstream    = "https://example.invalid"
license     = "MIT"
forms       = ["library"]

[[service]]
id          = "waiter"
name        = "Waiter"
image       = "example.invalid/waiter"
digest      = "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
tag         = "1.0.0"
criticality = "optional"
listens     = 8080

[service.env]
KEY = { secret = "key" }

[[secret]]
id            = "key"
of            = "waiter"
why           = "The key copied from the waiter"
recorded_with = "recorded"
"#;

/// [`WAITING`] as installed, its service reached by the household at `waiting`.
fn the_waiting() -> Vec<crate::plugin::Installed> {
    lemonfiber_plugin::Manifest::from_toml(WAITING)
        .iter()
        .map(crate::plugin::Installed::of)
        .map(|mut installed| {
            for placed in &mut installed.services {
                placed.reached = Some(crate::plugin::Reached::Household {
                    port: 8080,
                    hostname: "waiting".to_owned(),
                    group: None,
                });
            }
            installed
        })
        .collect()
}

#[tokio::test]
async fn a_service_waiting_for_its_key_is_given_no_route_and_fronted_nowhere_until_it_is_given_it()
{
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-waiting");
    let http = proxying(
        vec![Answer::reply(200, table(Vec::new()))],
        Answer::reply(204, ""),
    );
    let waiting = the_waiting();
    assert_eq!(waiting.len(), 1, "the waiting plugin reads");
    let ctx = proxied_beside(
        &project,
        http.clone(),
        installed(true).into_iter().chain(waiting).collect(),
    );
    let routed = |http: &Fake| {
        applied(http)
            .iter()
            .any(|table| table.routes.iter().any(|route| route.host == "waiter"))
    };
    let places = |installed: &[crate::plugin::Installed]| {
        installed
            .iter()
            .any(|one| one.services.iter().any(|placed| placed.service == "waiter"))
    };
    assert!(
        crate::seed::run::read_watched(&ctx).is_ok_and(|(watched, _)| places(&watched.installed)),
        "the waiter is watched"
    );
    assert!(
        crate::seed::run::managed(&ctx).is_some_and(|(_, installed, _)| !places(&installed)),
        "the waiter is managed while it waits"
    );

    assert_eq!(refront(&ctx).await, Some(State::Wired));
    assert!(!applied(&http).is_empty());
    assert!(!routed(&http), "{:?}", applied(&http));

    crate::test_support::given_secret(&ctx, "waiting", "key");

    assert_eq!(refront(&ctx).await, Some(State::Wired));
    assert!(routed(&http), "{:?}", applied(&http));
}

/// A service another stands in for runs nowhere, so it is neither watched nor measured,
/// while the one standing in for it is.
#[tokio::test]
async fn a_proxy_another_stands_in_for_is_neither_watched_nor_measured() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-replaced");
    let parts = crate::test_support::adapted::installed_parts();
    let ctx = proxied_beside(
        &project,
        Fake::silent(),
        installed(true).into_iter().chain(parts).collect(),
    );
    let replaced = ctx
        .stack
        .manifest()
        .map(|manifest| crate::app::targets::replaced_parts(&ctx, &manifest))
        .unwrap_or_default();
    assert_eq!(replaced, ["caddy", "caddy-adapter"]);

    let Ok((watched, _)) = crate::seed::run::read_watched(&ctx) else {
        unreachable!("the stack and what is installed read")
    };
    let ids: Vec<&str> = watched
        .services
        .iter()
        .map(|service| service.id.as_str())
        .chain(
            watched
                .installed
                .iter()
                .flat_map(|one| one.services.iter().map(|placed| placed.service.as_str())),
        )
        .collect();
    assert!(ids.contains(&"proxy"), "{ids:?}");
    assert!(
        replaced.iter().all(|one| !ids.contains(&one.as_str())),
        "{replaced:?} among {ids:?}"
    );
}

/// A proxy whose published ports the project changed is created again at once, and one
/// created from what the project says is left as it runs, as is one the operator runs.
#[tokio::test]
async fn a_proxy_is_created_again_only_where_the_project_gives_it_another_entry() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-republished");
    let mut ctx = proxied_beside(&project, Fake::silent(), installed(true));
    ctx.patience = std::time::Duration::ZERO;
    let written =
        crate::app::engine::invocation(&ctx, &[], &crate::stack::compose::Action::Stop(Vec::new()))
            .await;
    assert!(written.is_ok(), "{:?}", written.err());
    let running = |ctx: &Ctx, entry: Option<&str>| {
        let runner = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
            lemonfiber_fixtures::support::spoke(""),
        )));
        let mut ctx = ctx.clone();
        ctx.seams.runner = runner.clone();
        ctx.seams.engine = Arc::new(
            lemonfiber_fixtures::support::Reporting::holding(
                &["proxy"],
                crate::ports::docker::Lifecycle::Running,
                crate::ports::docker::Health::Healthy,
            )
            .labelled("proxy", entry, &[]),
        );
        (ctx, runner)
    };
    let brought = |runner: &lemonfiber_fixtures::support::Recording| {
        runner.seen().iter().any(|argv| {
            argv.iter().any(|word| word == "up") && argv.last().is_some_and(|last| last == "proxy")
        })
    };

    let (other, ran) = running(&ctx, Some("another"));
    republished(&other).await;
    let (unlabelled, idle) = running(&ctx, None);
    republished(&unlabelled).await;
    let mut theirs = ctx.clone();
    theirs.settings.unmanaged = vec![("proxy".to_owned(), "mine to run".to_owned())];
    let (theirs, untouched) = running(&theirs, Some("another"));
    republished(&theirs).await;

    let project = lemonfiber_fixtures::scratch::Scratch::new("front-unproxied");
    let unproxied = proxied_beside(&project, Fake::silent(), vec![the_comics()]);
    let (unproxied, none) = running(&unproxied, Some("another"));
    republished(&unproxied).await;

    assert!(brought(&ran), "{:?}", ran.seen());
    assert!(!brought(&idle), "{:?}", idle.seen());
    assert!(!brought(&untouched), "{:?}", untouched.seen());
    assert!(!brought(&none), "{:?}", none.seen());
}

/// A proxy the engine would not create again is answered with why and what tries it again.
#[tokio::test]
async fn a_proxy_that_could_not_be_created_again_is_said() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-unrepublished");
    let mut ctx = proxied_beside(&project, Fake::silent(), installed(true));
    let written =
        crate::app::engine::invocation(&ctx, &[], &crate::stack::compose::Action::Stop(Vec::new()))
            .await;
    assert!(written.is_ok(), "{:?}", written.err());
    ctx.seams.runner = Arc::new(lemonfiber_fixtures::support::Recording::answering(Ok(
        lemonfiber_fixtures::support::refused("the engine is busy"),
    )));
    ctx.seams.engine = Arc::new(
        lemonfiber_fixtures::support::Reporting::holding(
            &["proxy"],
            crate::ports::docker::Lifecycle::Running,
            crate::ports::docker::Health::Healthy,
        )
        .labelled("proxy", Some("another"), &[]),
    );

    let left = republished(&ctx).await;

    let left = left.unwrap_or_else(|| unreachable!("the proxy was created again"));
    assert_eq!(left.step, "The ports proxy publishes");
    assert!(!left.why.why().is_empty());
    assert_eq!(left.remedy.detail.as_deref(), Some("lemonfiber up"));
}

/// The proxy does not say what it serves, and why in its own words.
fn refusing() -> Arc<Fake> {
    answering(500, "refused", "its table could not be read")
}

/// A proxy that answers what it serves with a problem of `kind`, saying `detail`.
fn answering(status: u16, kind: &str, detail: &str) -> Arc<Fake> {
    let problem = format!(r#"{{"type":"{kind}","detail":"{detail}"}}"#);
    let refusal = Answer::served(status, lemonfiber_contract::wire::PROBLEM, problem);
    proxying(vec![refusal], Answer::reply(204, ""))
}

/// A proxy whose configuration somebody changed keeps it: a seed is whole, an act that the
/// routes follow leaves nothing unsettled, and both say what to do and where.
#[tokio::test]
async fn a_proxy_whose_file_somebody_changed_is_left_alone_and_said_and_fails_nothing() {
    let on = "routes.json was changed. Move it aside, then run `lemonfiber seed`.";
    let changed = answering(400, "disallowed", on);
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-changed");
    let heard = Arc::new(lemonfiber_fixtures::heard::Heard::default());
    let ctx = proxied_beside(&project, changed.clone(), installed(true))
        .with_narrator(heard.clone() as Arc<dyn crate::ports::Narrator>);
    let at = crate::app::project::directory(&ctx).unwrap_or_default();
    let reason = format!("{on} The stack directory is {}.", at.display());

    let state = seeded(&ctx, &project, true).await;
    assert_eq!(
        state,
        Some(State::LeftOff {
            reason: reason.clone()
        })
    );
    assert!(state.is_some_and(|state| state.is_settled()));

    assert_eq!(reinstalled(&ctx).await.unsettled, Vec::new());
    let said = heard.said().join("\n");
    assert!(said.contains(&reason), "{said}");
    assert!(applied(&changed).is_empty(), "nothing was handed over");
}

/// What a proxy does not take is left with the proxy's own words, and one that takes its
/// routes leaves nothing.
#[tokio::test]
async fn routes_a_proxy_refuses_are_left_in_its_own_words_and_none_where_it_takes_them() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-left");
    let refused = proxied_beside(&project, refusing(), installed(true));
    let taking = proxying(
        vec![Answer::reply(200, table(vec![comics_route()]))],
        Answer::reply(204, ""),
    );
    let taken = proxied_beside(&project, taking, installed(true));

    let left = reinstalled(&refused).await.unsettled;

    assert_eq!(left.len(), 1, "{left:?}");
    assert!(
        left.iter().all(|one| one.step == "The proxy's routes"
            && one.why.why().contains("its table could not be read")),
        "{left:?}"
    );
    assert_eq!(reinstalled(&taken).await.unsettled, Vec::new());
}

/// A proxy that runs and is not asked is no proxy that is not there: it is left with why,
/// and nothing is where it does not run.
#[tokio::test]
async fn a_proxy_that_runs_and_is_not_asked_is_left_and_one_that_does_not_run_is_not() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-unasked");
    let ctx = proxied_beside(&project, refusing(), installed(true));
    crate::app::plugins::conformance::witness(&ctx, "routed", "proxy.front", None)
        .nonconforming("routing", "the answer did not read");
    let mut stopped = ctx.clone();
    stopped.seams.engine = Arc::new(lemonfiber_fixtures::support::Reporting::holding(
        &["proxy"],
        crate::ports::docker::Lifecycle::Exited,
        crate::ports::docker::Health::None,
    ));

    let project = lemonfiber_fixtures::scratch::Scratch::new("front-unanswered");
    let unanswered = proxied_beside(&project, refusing(), installed(true));

    let closed = unasked(&unanswered, "proxy.front", 1).await;
    let outside = rerouted(&ctx).await;

    assert!(
        closed.as_ref().is_some_and(|(why, remedy)| {
            why == "proxy runs and could not be asked"
                && remedy.detail.as_deref() == Some("lemonfiber seed")
        }),
        "{closed:?}"
    );

    assert!(
        outside.as_ref().is_some_and(|one| {
            one.why.why().contains("outside its contract")
                && one.remedy.detail.as_deref() == Some("lemonfiber plugin prove routed")
        }),
        "{outside:?}"
    );
    assert_eq!(rerouted(&stopped).await, None);
}

/// A change of the household's domain and a removal of a plugin hold all the same where the
/// proxy does not take the routes that follow them, and their answers name them.
#[tokio::test]
async fn an_act_whose_routes_did_not_follow_answers_with_them_and_holds() {
    let project = lemonfiber_fixtures::scratch::Scratch::new("front-act");
    let mut ctx = proxied_beside(&project, refusing(), installed(true));
    ctx.settings.stack_dir = Some(project.join("data").join("stack"));
    let settled = |agreement: Option<String>| {
        Command::Settings(crate::app::Settling::Set {
            values: [("domain".to_owned(), "home.example.org".to_owned())].into(),
            agreement,
        })
    };
    let reading = dispatch(settled(None), &ctx).await;
    let Ok(Outcome::Settings(reading)) = reading else {
        unreachable!("the change was not read: {reading:?}")
    };
    assert!(reading.unsettled.is_empty(), "{:?}", reading.unsettled);

    let agreement = reading.change.map(|change| change.agreement);
    let changed = dispatch(settled(agreement), &ctx).await;
    let Ok(Outcome::Settings(changed)) = changed else {
        unreachable!("the change was refused: {changed:?}")
    };

    assert!(changed.change.is_some_and(|change| change.applied));
    let steps: Vec<&str> = changed
        .unsettled
        .iter()
        .map(|one| one.step.as_str())
        .collect();
    assert_eq!(steps, ["The proxy's routes"]);

    let removing = |agreement: Option<String>| crate::app::plugins::Asked::Remove {
        plugin: "comics".to_owned(),
        consent: crate::app::plugins::Consent {
            agreement,
            ..crate::app::plugins::Consent::default()
        },
    };
    let read = crate::app::plugins::plugins(&ctx, &removing(None)).await;
    let read = read.unwrap_or_else(|why| unreachable!("the removal was not read: {why:?}"));
    assert!(read.unsettled.is_empty(), "{:?}", read.unsettled);
    let gone = crate::app::plugins::plugins(&ctx, &removing(read.agreement)).await;
    let gone = gone.unwrap_or_else(|why| unreachable!("the removal was refused: {why:?}"));

    assert!(gone.removal.is_some_and(|one| one.removed));
    assert!(
        gone.unsettled
            .iter()
            .any(|one| one.step == "The proxy's routes"),
        "{:?}",
        gone.unsettled
    );
}
