use std::net::{IpAddr, Ipv4Addr};
use std::sync::Arc;

use lemonfiber_contract::capabilities::server::connect;
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::networked::Interfaced;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::support::Recording;
use lemonfiber_manifest::container::{Own, ToldAt};
use serde_json::json;

use super::{guessing_said, marked, owning, recorded};
use crate::app::{Connecting, Ctx, Leaving, Owning, SigningIn};
use crate::config::paths::CONNECTED;
use crate::error::codes::connect as codes;
use crate::error::Code;
use crate::model::{ConnectionMaking, ConnectionReport, ConnectionStanding};
use crate::ports::http::Request;
use crate::ports::service::{Answering, ApprovalCode, Guessing, LetIn};
use crate::test_support::adapted::{answered, path_of, unavailable};
use crate::test_support::media;
use crate::test_support::requests::{intake, REQUESTS};

pub(super) const HERE: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20));
pub(super) const LAN: &str = "http://192.168.1.20:8096";
pub(super) const ID: &str = "4815162342";
const THEIR_PASSWORD: &str = "a-password-of-theirs";

/// Where `operation` of `server.connect` is asked.
pub(super) fn at(operation: &str) -> &'static str {
    path_of(connect::CAPABILITY, connect::MAJOR, operation)
}

/// What a server that calls itself `id` says it is, set up where `set_up`.
pub(super) fn who(id: &str, set_up: bool) -> Answer {
    answered(&Answering {
        id: id.to_owned(),
        name: "Living room".to_owned(),
        version: "10.11.11".to_owned(),
        supported: true,
        set_up,
    })
}

/// The server lemonfiber runs, as its adapter answers until another stands in its place.
pub(super) fn ours() -> Answer {
    who("the-stacks-own", true)
}

/// What the server says of itself to anybody.
pub(super) fn about() -> String {
    json!({ "id": ID, "version": "10.11.11", "name": "Living room" }).to_string()
}

/// A transport the server answers over as `who` once it was offered and agreed to, letting lemonfiber in as each of `let_in`
/// in turn.
pub(super) fn serving(who: Answer, let_in: &[LetIn]) -> Arc<Fake> {
    serving_beside(who, let_in, false)
}

/// [`serving`], its request service `set_up` or not.
pub(super) fn serving_beside(who: Answer, let_in: &[LetIn], set_up: bool) -> Arc<Fake> {
    Fake::by_path_in_turn(vec![
        ("/about", vec![Answer::reply(200, about())]),
        (
            media::serve("declared"),
            vec![answered(&lemonfiber_fixtures::upstream::media::declared())],
        ),
        (at("guessing"), vec![answered(&Guessing::LocksNone)]),
        (intake("initialized"), vec![answered(&set_up)]),
        (at("who"), vec![ours(), ours(), who]),
        (
            at("ask_in"),
            vec![answered(&Some(ApprovalCode {
                code: "482913".to_owned(),
                lasts_s: 600,
            }))],
        ),
        (at("let_in"), let_in.iter().map(answered).collect()),
    ])
}

/// A machine whose media server may be one the operator runs, holding [`HERE`], answering
/// over `http` and running programs as `runner` does.
pub(super) fn machine(name: &str, http: &Arc<Fake>, runner: &Arc<Recording>) -> Ctx {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(&format!("connecting-{name}"));
    let (stack, env) = (scratch.join("stack"), scratch.join(".env"));
    let mut ctx = crate::test_support::a_context()
        .holding(scratch)
        .over(crate::test_support::embedded())
        .engine(Arc::new(media::running().alongside(REQUESTS.running())))
        .runner(Arc::clone(runner) as Arc<dyn crate::ports::process::Runner>)
        .build()
        .with_http(Arc::clone(http) as Arc<dyn crate::ports::http::Http>);
    ctx.settings.stack_dir = Some(stack);
    ctx.settings.env_file = Some(env);
    ctx.seams.interfaces = Interfaced::holding(&[HERE]);
    ctx.seams.program = Proving::exiting(
        0,
        &json!({
            "address": HERE, "certificate_sha256": null, "trusted": true,
            "status": 200, "location": null, "body": about(),
        })
        .to_string(),
    );
    let mut moved = media::moved().unwrap_or_else(|| unreachable!("the bundle pins it"));
    for placed in &mut moved.services {
        if placed.service == media::ADAPTER {
            placed
                .speaks
                .push(format!("{}@{}", connect::CAPABILITY, connect::MAJOR));
        } else {
            placed.fields.own = Some(Own {
                from: "10.11".to_owned(),
                majors: vec![10, 12],
                told_at: ToldAt {
                    path: "/about".to_owned(),
                    id: "/id".to_owned(),
                    version: "/version".to_owned(),
                    name: "/name".to_owned(),
                },
            });
        }
    }
    media::MOVED.moved_in_as(&ctx, moved);
    REQUESTS.moved_in(&ctx);
    ctx
}

pub(super) fn connecting(agreement: Option<&str>) -> Owning {
    Owning::Connect(Connecting {
        address: LAN.to_owned(),
        household: None,
        certificate: None,
        agreement: agreement.map(str::to_owned),
        agree_start_over: false,
    })
}

/// Leaving the server under the offer called `agreement`.
fn giving_up(agreement: Option<&str>) -> Owning {
    Owning::Disconnect(Leaving {
        agreement: agreement.map(str::to_owned),
        ..Leaving::default()
    })
}

/// Leave a server that never let lemonfiber in, agreeing to the offer, the one lemonfiber runs
/// answering over `http` once it stands again.
async fn given_up(ctx: &Ctx, http: &Fake) -> Result<ConnectionReport, Code> {
    let name = told(ctx, &giving_up(None)).await?.agreement;
    http.from_now(at("who"), vec![ours()]);
    told(ctx, &giving_up(name.as_deref())).await
}

/// What `asked` answers, or the code it is refused with.
pub(super) async fn told(ctx: &Ctx, asked: &Owning) -> Result<ConnectionReport, Code> {
    Box::pin(owning(ctx, asked)).await.map_err(|why| why.code)
}

/// What offering the server answers, and the name the offer goes by.
async fn offered(ctx: &Ctx) -> (ConnectionReport, String) {
    let report = told(ctx, &connecting(None)).await;
    let report = report.unwrap_or_else(|why| unreachable!("{why}"));
    let name = report.agreement.clone().unwrap_or_default();
    (report, name)
}

/// Connect the server, agreeing to its offer.
pub(super) async fn agreed(ctx: &Ctx) -> Result<ConnectionReport, Code> {
    let (_, name) = offered(ctx).await;
    told(ctx, &connecting(Some(&name))).await
}

/// Every call of `operation` in `http`.
pub(super) fn asked(http: &Fake, operation: &str) -> Vec<Request> {
    http.requests()
        .into_iter()
        .filter(|one| one.url.ends_with(at(operation)))
        .collect()
}

/// Whether anything of the connection is kept beside the env file of `ctx`.
pub(super) fn kept(ctx: &Ctx) -> bool {
    recorded(ctx).ok().flatten().is_some()
}

#[tokio::test(start_paused = true)]
async fn before_the_yes_everything_made_is_named_and_nothing_is_changed() {
    let http = serving(who(ID, true), &[]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("offer", &http, &runner);

    let (report, name) = offered(&ctx).await;

    let mark = marked(&name).unwrap_or_default();
    assert_eq!(report.standing, ConnectionStanding::Offered);
    assert_eq!(report.guessing, Some(Guessing::LocksNone));
    assert_eq!(
        report.guessing_said.as_deref(),
        Some(guessing_said(Guessing::LocksNone))
    );
    assert_eq!(report.reads, super::folders::READS);
    assert!(report.folders.is_empty());
    assert!(report.replaces.is_some_and(|ours| !ours.is_empty()));
    assert!(report.server.is_some_and(|one| one.on_this_machine));
    assert_eq!(
        report.makes,
        [
            ConnectionMaking::Account {
                name: format!("lemonfiber-{mark}"),
            },
            ConnectionMaking::Keys { ending: mark },
            ConnectionMaking::People,
            ConnectionMaking::Library,
        ]
    );
    assert!(!kept(&ctx));
    assert!(runner.seen().is_empty(), "{:?}", runner.seen());
    for operation in ["ask_in", "let_in"] {
        assert!(asked(&http, operation).is_empty(), "{operation}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_answer_to_another_offer_changes_nothing() {
    let http = serving(who(ID, true), &[]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("moved", &http, &runner);

    for name in ["a1b2c3-0123456789abcdef0123456789abcdef", "yes"] {
        assert_eq!(
            told(&ctx, &connecting(Some(name))).await.err(),
            Some(codes::CONNECTION_OFFER_MOVED)
        );
    }
    assert!(!kept(&ctx) && runner.seen().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_rehearsed_yes_is_the_offer_and_changes_nothing() {
    let http = serving(who(ID, true), &[]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("rehearsed", &http, &runner);
    let (_, name) = offered(&ctx).await;

    let report = told(&ctx.clone().rehearsing(), &connecting(Some(&name))).await;

    assert_eq!(
        report.map(|one| one.standing),
        Ok(ConnectionStanding::Offered)
    );
    assert!(!kept(&ctx) && runner.seen().is_empty());
}

#[tokio::test(start_paused = true)]
async fn a_yes_puts_the_server_in_place_under_the_mark_that_was_read_and_asks_for_a_code() {
    let http = serving(who(ID, true), &[]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("agreed", &http, &runner);
    let (_, name) = offered(&ctx).await;

    let report = told(&ctx, &connecting(Some(&name))).await;

    assert_eq!(
        report.map(|one| (one.standing, one.code, one.agreement)),
        Ok((ConnectionStanding::Waiting, Some("482913".to_owned()), None))
    );
    let connected = recorded(&ctx).ok().flatten();
    assert_eq!(
        connected.map(|one| (Some(one.mark), one.server.id, one.line.address, one.account)),
        Some((marked(&name), ID.to_owned(), LAN.to_owned(), None))
    );
    assert!(runner
        .seen()
        .iter()
        .any(|argv| argv.iter().any(|word| word == "up")));
    assert_eq!(
        told(&ctx, &connecting(None)).await.err(),
        Some(codes::ALREADY_CONNECTED)
    );
}

/// What the server's adapter reads as its upstream's credential.
pub(super) fn handed(ctx: &Ctx) -> serde_json::Value {
    media::key_at(ctx)
        .map(|key| key.with_file_name(lemonfiber_contract::adapter::UPSTREAM_FILE))
        .and_then(|at| std::fs::read(at).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// The password of lemonfiber's own server kept for it here and handed to its adapter: what
/// that adapter then holds.
pub(super) fn holding_ours(ctx: &Ctx) -> serde_json::Value {
    let password = crate::test_support::a_password();
    let recorded = crate::app::targets::record_secret(
        ctx,
        crate::config::IDENTITY_SOURCE_ADMIN_PASSWORD_KEY,
        &password,
        crate::seed::OPERATION,
    );
    assert!(recorded.is_ok());
    let candidate = super::Candidate::here(ctx).ok();
    assert!(candidate.is_some_and(|one| one.server.hand_upstream(ctx, &password).is_ok()));
    json!({ "username": "admin", "password": password })
}

/// The password of lemonfiber's own server is taken from the adapter before another server
/// stands behind it, is not back while the containers are exchanged, and is once that one is
/// left and its own answers.
#[tokio::test(start_paused = true)]
async fn no_credential_of_lemonfibers_own_server_reaches_the_other_one() {
    let http = serving(who(ID, true), &[]);
    let held = Arc::new(std::sync::Mutex::new(Vec::new()));
    let runner = crate::test_support::egress::ran();
    let ctx = machine("withheld", &http, &runner);
    let of_ours = holding_ours(&ctx);
    assert_eq!(handed(&ctx), of_ours, "the adapter holds it before");
    let looked = ctx.clone();
    let seen = Arc::clone(&held);
    let looking = Recording::answering(Ok(crate::ports::process::Output {
        status: Some(0),
        stdout: String::new(),
        stderr: String::new(),
    }))
    .on("up", move || {
        if let Ok(mut seen) = seen.lock() {
            seen.push(handed(&looked));
        }
    });
    let mut ctx = ctx;
    ctx.seams.runner = Arc::new(looking);

    assert!(agreed(&ctx).await.is_ok());
    assert!(given_up(&ctx, &http).await.is_ok());

    let seen = held.lock().map(|seen| seen.clone()).unwrap_or_default();
    assert!(seen.len() >= 2, "{seen:?}");
    assert!(seen.iter().all(|one| *one == json!({ "server": ID })));
    assert_eq!(handed(&ctx), of_ours);
}

/// Nothing signs in there while lemonfiber has no account there, whatever password it holds.
#[tokio::test(start_paused = true)]
async fn a_seed_before_it_was_let_in_signs_in_nowhere() {
    let http = serving(who(ID, true), &[LetIn::Waiting {}]);
    let ctx = machine("unlet", &http, &crate::test_support::egress::ran());
    assert!(agreed(&ctx).await.is_ok());
    assert!(told(&ctx, &Owning::LetIn(None)).await.is_ok());

    let seeded = crate::seed::run::seeded(&ctx, false).await;

    assert!(seeded.is_ok());
    assert_eq!(handed(&ctx), json!({ "server": ID }));
    assert!(!http.asked_for(media::identity("startup_completed")));
    assert!(!http.asked_for(media::identity("whoever")));
}

#[tokio::test(start_paused = true)]
async fn a_server_that_is_another_or_was_never_set_up_is_left_and_nothing_is_kept() {
    for (tag, answer, code) in [
        ("another", who("another", true), codes::NOT_ONE_SERVER),
        ("unset", who(ID, false), codes::OWN_SERVER_NOT_SET_UP),
        ("silent", Answer::unreached("refused"), codes::FILLER_SILENT),
    ] {
        let asks = usize::try_from(crate::patience::RESTART.asks).unwrap_or_default();
        let times = if tag == "silent" { asks } else { 1 };
        let http = serving(answer.clone(), &[]);
        let turns = [ours(), ours()].into_iter();
        let turns = turns.chain(std::iter::repeat_n(answer, times));
        http.from_now(at("who"), turns.chain([ours()]).collect());
        let runner = crate::test_support::egress::ran();
        let ctx = machine(tag, &http, &runner);

        assert_eq!(agreed(&ctx).await.err(), Some(code), "{tag}");
        assert!(!kept(&ctx), "{tag}");
        assert!(asked(&http, "ask_in").is_empty(), "{tag}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_approved_code_makes_one_account_whose_password_was_kept_before_it() {
    let http = serving(
        who(ID, true),
        &[
            LetIn::Waiting {},
            LetIn::NameTaken {},
            LetIn::Made {
                id: "77".to_owned(),
            },
        ],
    );
    let runner = crate::test_support::egress::ran();
    let ctx = machine("let-in", &http, &runner);
    assert!(agreed(&ctx).await.is_ok());

    let waiting = told(&ctx, &Owning::LetIn(None)).await;
    assert_eq!(
        waiting.map(|one| one.standing),
        Ok(ConnectionStanding::Waiting)
    );
    let held =
        crate::app::targets::recorded_secret(&ctx, crate::config::CONNECTED_SERVER_PASSWORD_KEY);
    let password = held.unwrap_or_default();
    assert!(!password.is_empty());

    let made = told(&ctx, &Owning::LetIn(None)).await;

    assert_eq!(
        made.map(|one| one.standing),
        Ok(ConnectionStanding::Connected)
    );
    let account = recorded(&ctx)
        .ok()
        .flatten()
        .and_then(|one| one.account)
        .map(|one| (one.name.ends_with("-2"), one.id));
    assert_eq!(account, Some((true, "77".to_owned())));
    let sent = asked(&http, "let_in");
    assert_eq!(sent.len(), 3);
    assert!(sent.iter().all(|one| one
        .body
        .as_deref()
        .is_some_and(|body| body.contains(&password))));
}

#[tokio::test(start_paused = true)]
async fn a_sign_in_is_used_once_and_its_password_is_written_nowhere() {
    let http = serving(who(ID, true), &[LetIn::NoAdministrator {}]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("signing-in", &http, &runner);
    assert!(agreed(&ctx).await.is_ok());
    let signing_in = SigningIn {
        name: "ana".to_owned(),
        password: THEIR_PASSWORD.to_owned(),
    };
    assert!(!format!("{signing_in:?}").contains(THEIR_PASSWORD));

    let report = told(&ctx, &Owning::LetIn(Some(signing_in))).await;

    assert_eq!(
        report.map(|one| one.standing),
        Ok(ConnectionStanding::NoAdministrator)
    );
    assert_eq!(asked(&http, "let_in").len(), 1);
    let beside = ctx
        .settings
        .env_file
        .as_deref()
        .and_then(std::path::Path::parent)
        .and_then(|directory| std::fs::read_dir(directory).ok());
    for file in beside.into_iter().flatten().flatten() {
        let written = std::fs::read_to_string(file.path()).unwrap_or_default();
        assert!(!written.contains(THEIR_PASSWORD), "{:?}", file.path());
    }
}

#[tokio::test(start_paused = true)]
async fn a_lapsed_code_is_answered_with_a_new_one() {
    let http = serving(who(ID, true), &[LetIn::Lapsed {}]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("lapsed", &http, &runner);
    assert!(agreed(&ctx).await.is_ok());

    let report = told(&ctx, &Owning::LetIn(None)).await;

    assert_eq!(
        report.map(|one| (one.standing, one.code)),
        Ok((ConnectionStanding::Lapsed, Some("482913".to_owned())))
    );
}

#[tokio::test(start_paused = true)]
async fn every_name_taken_is_refused_and_no_account_is_kept() {
    let http = serving(who(ID, true), &[LetIn::NameTaken {}]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("taken", &http, &runner);
    assert!(agreed(&ctx).await.is_ok());

    assert_eq!(
        told(&ctx, &Owning::LetIn(None)).await.err(),
        Some(codes::NAMES_TAKEN)
    );
    let account = recorded(&ctx).ok().flatten().and_then(|one| one.account);
    assert_eq!(account, None);
}

#[tokio::test(start_paused = true)]
async fn one_nobody_let_in_is_given_up_and_the_stacks_own_is_started_again() {
    let http = serving(who(ID, true), &[]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("given-up", &http, &runner);
    assert!(agreed(&ctx).await.is_ok());
    let before = runner.seen().len();

    let offered = told(&ctx, &Owning::Disconnect(Leaving::default())).await;
    assert_eq!(
        offered.map(|one| one.standing),
        Ok(ConnectionStanding::Leaving)
    );
    assert_eq!(
        told(&ctx, &giving_up(Some("another"))).await.err(),
        Some(codes::CONNECTION_OFFER_MOVED)
    );
    assert!(kept(&ctx) && runner.seen().len() == before);

    let report = given_up(&ctx, &http).await;

    assert_eq!(report.map(|one| one.standing), Ok(ConnectionStanding::None));
    assert!(!kept(&ctx));
    assert!(runner.seen().len() > before);
}

#[tokio::test(start_paused = true)]
async fn nothing_connected_is_read_as_none_and_refused_to_be_let_in_or_given_up() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("none", &http, &crate::test_support::egress::ran());

    let read = told(&ctx, &Owning::Read).await;
    assert_eq!(read.map(|one| one.standing), Ok(ConnectionStanding::None));
    for asked in [Owning::LetIn(None), Owning::Disconnect(Leaving::default())] {
        assert_eq!(told(&ctx, &asked).await.err(), Some(codes::NOT_CONNECTED));
    }
}

#[tokio::test(start_paused = true)]
async fn a_certificate_digest_that_is_none_is_refused_and_one_written_in_pairs_is_read() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("digest", &http, &crate::test_support::egress::ran());
    let held_to = |certificate: String| {
        Owning::Connect(Connecting {
            address: LAN.to_owned(),
            household: None,
            certificate: Some(certificate),
            agreement: None,
            agree_start_over: false,
        })
    };

    assert_eq!(
        told(&ctx, &held_to("0011".to_owned())).await.err(),
        Some(codes::NOT_A_DIGEST)
    );
    let paired = ["AB"; 32].join(":");
    let report = told(&ctx, &held_to(paired)).await;
    assert_eq!(
        report.map(|one| one.server.and_then(|server| server.certificate)),
        Ok(Some("ab".repeat(32)))
    );
}

#[tokio::test(start_paused = true)]
async fn an_unreadable_record_refuses_every_ask() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("unread", &http, &crate::test_support::egress::ran());
    let at = crate::app::targets::beside_env(&ctx, CONNECTED).unwrap_or_default();
    assert!(std::fs::write(at, "not a record").is_ok());

    for asked in [
        Owning::Read,
        connecting(None),
        Owning::LetIn(None),
        Owning::Disconnect(Leaving::default()),
    ] {
        assert_eq!(
            told(&ctx, &asked).await.err(),
            Some(crate::error::codes::config::CONFIG_UNREADABLE)
        );
    }
}

#[test]
fn guessing_is_said_in_words_that_ask_for_a_long_password() {
    for guessing in [
        Guessing::LocksNone,
        Guessing::LocksWhereSet,
        Guessing::NotKnown,
    ] {
        assert!(guessing_said(guessing).contains("long passwords"));
    }
}

/// The service the server stands in the place of says whose it is, where, and whether it
/// answers, and no other does.
#[tokio::test(start_paused = true)]
async fn the_status_says_of_the_one_service_that_it_is_the_operators_own() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("shown", &http, &crate::test_support::egress::ran());
    let own = |report: crate::model::StatusReport| -> Vec<crate::docker::OwnServer> {
        report
            .services
            .into_iter()
            .filter_map(|service| service.own)
            .collect()
    };
    let before = crate::app::engine::status(&ctx, &[]).await.map(own);
    assert_eq!(before, Ok(Vec::new()));

    assert!(agreed(&ctx).await.is_ok());

    let after = crate::app::engine::status(&ctx, &[]).await.map(own);
    assert_eq!(
        after,
        Ok(vec![crate::docker::OwnServer {
            name: "Living room".to_owned(),
            address: LAN.to_owned(),
            answers: false,
            folders: Vec::new(),
        }])
    );
}

/// Naming the operator's server to be started, stopped, restarted or updated is left to
/// them, and nothing is run for it.
#[tokio::test(start_paused = true)]
async fn the_operators_server_is_never_started_stopped_restarted_or_updated() {
    use crate::app::{dispatch, Command, Halting, Restarting, Waiting};

    let http = serving(who(ID, true), &[]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("theirs", &http, &runner);
    assert!(agreed(&ctx).await.is_ok());
    let services = recorded(&ctx)
        .ok()
        .flatten()
        .map(|one| one.service)
        .into_iter()
        .collect::<Vec<String>>();
    let before = runner.seen().len();

    for command in [
        Command::Start {
            forms: Vec::new(),
            services: services.clone(),
        },
        Command::Halt(Halting {
            forms: Vec::new(),
            services: services.clone(),
            wait: Waiting::Never,
        }),
        Command::Restart(Restarting {
            forms: Vec::new(),
            services: services.clone(),
            offer: None,
        }),
        Command::Update(crate::update::run::Asked {
            approved: Vec::new(),
            service: services.first().cloned(),
            confirm: true,
            underway: crate::update::run::Underway::Unsaid,
            offer: None,
        }),
    ] {
        assert_eq!(
            dispatch(command.clone(), &ctx)
                .await
                .err()
                .map(|why| why.code),
            Some(crate::error::codes::seed::SERVICE_LEFT_TO_OPERATOR),
            "{command:?}"
        );
    }
    assert_eq!(runner.seen().len(), before);
}

#[tokio::test(start_paused = true)]
async fn the_server_lemonfiber_runs_is_never_connected_as_somebodys_own() {
    let http = Fake::by_path(vec![
        ("/about", Answer::reply(200, about())),
        (at("who"), who(ID, true)),
    ]);
    let runner = crate::test_support::egress::ran();
    let ctx = machine("ours", &http, &runner);

    assert_eq!(
        told(&ctx, &connecting(None)).await.err(),
        Some(codes::OUR_OWN)
    );
    assert!(!kept(&ctx) && runner.seen().is_empty());
}

/// A stack whose request service answers `initialized` as `answer`, and runs where `runs`.
fn requesting(name: &str, answer: Answer, runs: bool) -> Ctx {
    let http = Fake::by_path(vec![
        ("/about", Answer::reply(200, about())),
        (
            media::serve("declared"),
            answered(&lemonfiber_fixtures::upstream::media::declared()),
        ),
        (at("guessing"), answered(&Guessing::LocksNone)),
        (at("who"), ours()),
        (intake("initialized"), answer),
    ]);
    let mut ctx = machine(name, &http, &crate::test_support::egress::ran());
    if !runs {
        ctx.seams.engine = Arc::new(media::running());
    }
    ctx
}

#[tokio::test(start_paused = true)]
async fn a_request_service_that_does_not_say_whether_it_is_set_up_is_refused() {
    for (tag, answer, runs, code) in [
        ("fresh", answered(&false), true, None),
        ("used", answered(&true), true, None),
        ("failing", unavailable(), true, Some(codes::REQUESTS_IN_USE)),
        (
            "stopped",
            answered(&false),
            false,
            Some(codes::REQUESTS_IN_USE),
        ),
    ] {
        let ctx = requesting(&format!("requests-{tag}"), answer, runs);
        assert_eq!(told(&ctx, &connecting(None)).await.err(), code, "{tag}");
        assert!(!kept(&ctx), "{tag}");
    }
}

/// The code is read again after the answer that gave it is gone, and is gone once it ended.
#[tokio::test(start_paused = true)]
async fn the_code_is_in_the_reading_until_it_ends() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("coded", &http, &crate::test_support::egress::ran());
    let answered = agreed(&ctx).await;

    let read = told(&ctx, &Owning::Read).await;

    let code = |report: Result<ConnectionReport, Code>| {
        report.map(|one| (one.standing, one.code, one.code_ends))
    };
    let ends = answered.as_ref().ok().and_then(|one| one.code_ends);
    assert!(ends.is_some());
    assert_eq!(code(answered), code(read));

    let past = crate::app::record::changed::<Option<crate::app::targets::connected::Connected>>(
        &ctx,
        CONNECTED,
        &mut |kept| {
            if let Some(code) = kept.as_mut().and_then(|one| one.code.as_mut()) {
                code.ends = crate::instant::Instant::from_seconds(1);
            }
        },
    );
    assert!(past.is_ok());
    assert_eq!(
        code(told(&ctx, &Owning::Read).await),
        Ok((ConnectionStanding::Lapsed, None, None))
    );
}

/// An account lemonfiber asked for and never heard of is named as the server is given up.
#[tokio::test(start_paused = true)]
async fn an_account_asked_for_and_never_heard_of_is_named_on_giving_up() {
    let http = serving(who(ID, true), &[]);
    http.from_now(at("let_in"), vec![Answer::went_quiet("no answer")]);
    let ctx = machine("unheard", &http, &crate::test_support::egress::ran());
    assert!(agreed(&ctx).await.is_ok());
    assert!(told(&ctx, &Owning::LetIn(None)).await.is_err());
    let mark = recorded(&ctx).ok().flatten().map(|one| one.mark);

    let report = given_up(&ctx, &http).await;

    let left = report.ok().and_then(|one| one.leaving).map(|one| one.left);
    let left: Vec<String> = left.into_iter().flatten().map(|one| one.what).collect();
    assert_eq!(left, [format!("lemonfiber-{}", mark.unwrap_or_default())]);
}

#[tokio::test(start_paused = true)]
async fn an_account_that_was_not_made_is_not_named_on_giving_up() {
    let http = serving(who(ID, true), &[LetIn::Waiting {}, LetIn::NameTaken {}]);
    let ctx = machine("unmade", &http, &crate::test_support::egress::ran());
    assert!(agreed(&ctx).await.is_ok());
    assert!(told(&ctx, &Owning::LetIn(None)).await.is_ok());
    assert!(told(&ctx, &Owning::LetIn(None)).await.is_err());

    let report = given_up(&ctx, &http).await;

    let left = report.ok().and_then(|one| one.leaving).map(|one| one.left);
    assert_eq!(left, Some(Vec::new()));
}

/// The operator opens no session on the account of somebody who was there before, and records
/// nothing as them; that person, signed in, does.
#[tokio::test(start_paused = true)]
async fn the_operator_uses_no_account_that_was_there_before() {
    use crate::app::{dispatch, Command, Viewing};

    let http = serving(who(ID, true), &[]);
    let ctx = machine("as-them", &http, &crate::test_support::egress::ran());
    assert!(agreed(&ctx).await.is_ok());
    http.from_now(
        media::identity("household"),
        vec![answered(&[media::member("9", "carol", true)])],
    );
    http.from_now(
        media::serve("signed_in"),
        vec![answered(&Some("a-token".to_owned()))],
    );
    let grant = || {
        Command::Viewing(Viewing::Grant {
            member: "carol".to_owned(),
            device: "a-phone-of-carols".to_owned(),
        })
    };

    for ctx in [ctx.clone(), ctx.clone().rehearsing()] {
        assert_eq!(
            dispatch(grant(), &ctx).await.err().map(|why| why.code),
            Some(crate::error::codes::seed::SERVICE_LEFT_TO_OPERATOR)
        );
    }
    assert!(!http.asked_for(media::serve("signed_in")));

    let carol = ctx.spoken_by(Some("9".to_owned()));
    assert!(dispatch(grant(), &carol).await.is_ok());
    assert!(http.asked_for(media::serve("signed_in")));
}
