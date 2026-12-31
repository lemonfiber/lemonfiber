//! A part closed to the household on a machine whose engine runs what the project says and
//! whose proxy serves the table it was handed: no port and no name is left to it, whatever left
//! one, and what is said of it says so.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use lemonfiber_fixtures::support::{spoke, Created, One, Recording};
use lemonfiber_ports::docker::ENTRY_LABEL;
use serde_norway::Value as Yaml;

use super::super::fronting::{the_proxy, APPLY, ROUTING};
use super::*;
use crate::app::engine::first::started;
use crate::app::engine::Containers;
use crate::model::{FirstStart, Ownerless};
use crate::ports::http::{Request, Response, Unreachable};
use crate::ports::service::{Routing, Tls};
use crate::seed::run::owning::unwritten::Unwritten;
use crate::seed::run::owning::{
    settled, shut, unopened_now, unowned_here, unrestoring, Asking, FIELD,
};

mod theirs;
mod unwritten;

/// The part the household reaches at `asks`.
const PART: &str = "asker";

/// The proxy.
const PROXY: &str = "proxy";

/// The port the household reaches the part at.
const PORT: u16 = 5055;

/// The adapter in front of the part.
const ADAPTER: &str = "asker-adapter";

/// Create on `engine` every service again from the project at `project` as it is written now.
fn recreate(engine: &Created, project: &Path) {
    let read = |file: &str| -> Yaml {
        let text = std::fs::read_to_string(project.join(file)).unwrap_or_default();
        serde_norway::from_str(&text).unwrap_or_default()
    };
    let (written, labels) = (read(crate::project::FILE), read(crate::project::LABELS));
    let of = |document: &Yaml, service: &str, key: &str| {
        document
            .get("services")
            .and_then(|services| services.get(service))
            .and_then(|entry| entry.get(key))
            .cloned()
            .unwrap_or_default()
    };
    let services = [PART, ADAPTER, PROXY].map(|service| One {
        service: service.to_owned(),
        entry: of(&labels, service, "labels")
            .get(ENTRY_LABEL)
            .and_then(Yaml::as_str)
            .map(str::to_owned),
        published: of(&written, service, "ports")
            .as_sequence()
            .into_iter()
            .flatten()
            .filter_map(Yaml::as_str)
            .filter_map(published)
            .collect(),
    });
    engine.create(services.into());
}

/// A published port as the project writes it, its host's the container's where it names none.
fn published(written: &str) -> Option<(String, u16, u16)> {
    let mut parts = written.rsplitn(3, ':');
    let inside: u16 = parts.next()?.parse().ok()?;
    let host = parts.next()?.parse().unwrap_or(inside);
    Some((parts.next()?.to_owned(), host, inside))
}

/// Whether `engine` publishes the part at its port on an interface `among` holds.
fn answers(engine: &Created, among: impl Fn(&str) -> bool) -> bool {
    engine
        .running()
        .iter()
        .filter(|one| one.service == PART)
        .flat_map(|one| &one.published)
        .any(|(address, host, _)| *host == PORT && among(address))
}

/// How a service answers what it is asked.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Answers {
    /// As its contract says.
    #[default]
    Well,
    /// Outside its contract.
    Badly,
    /// Not at all: nothing takes the connection.
    Never,
    /// Nothing, the connection held.
    Hanging,
}

/// How the proxy and the part answer.
struct Answering {
    /// What the proxy serves.
    table: Mutex<Routing>,
    /// How the proxy answers.
    proxy: Mutex<Answers>,
    /// Whether the part has an owner, who is lemonfiber.
    owned: Mutex<bool>,
    /// Whether that owner is somebody else.
    theirs: Mutex<bool>,
    /// How many times the part does not say yet who owns it.
    silent: AtomicUsize,
    /// How the household reached the part when it was claimed.
    claimed: Mutex<Vec<bool>>,
    /// Where lemonfiber's record is kept.
    record: PathBuf,
    /// Whether the proxy was handed a name for the part while the record did not hold it.
    early: Mutex<bool>,
}

/// What `held` holds.
fn holds<T: Clone + Default>(held: &Mutex<T>) -> T {
    held.lock().map(|one| one.clone()).unwrap_or_default()
}

/// `held` made `value`.
fn make<T>(held: &Mutex<T>, value: T) {
    if let Ok(mut held) = held.lock() {
        *held = value;
    }
}

/// The machine.
struct Machine {
    _project: lemonfiber_fixtures::scratch::Scratch,
    ctx: Ctx,
    engine: Arc<Created>,
    answering: Arc<Answering>,
}

/// Whether the household reaches the part on `engine` and by the table `answering` serves.
fn reached(engine: &Created, answering: &Answering) -> (bool, bool) {
    let at_its_port = answers(engine, |address| !address.starts_with("127."));
    let by_its_name = answering
        .table
        .lock()
        .is_ok_and(|table| table.routes.iter().any(|route| route.host == PART));
    (at_its_port, by_its_name)
}

/// Whether `url` is asked of the proxy.
fn to_the_proxy(url: &str) -> bool {
    url.ends_with(ROUTING) || url.ends_with(APPLY)
}

/// What the proxy or the part answers `request`, or nothing where it does not answer.
fn answered(engine: &Created, answering: &Answering, request: &Request) -> Option<(u16, String)> {
    let url = request.url.as_str();
    let asks_who = url.ends_with(OWNER) || url.ends_with("/request.intake/v1/owned");
    if to_the_proxy(url) {
        match holds(&answering.proxy) {
            Answers::Never | Answers::Hanging => return None,
            Answers::Badly => return Some((503, String::new())),
            Answers::Well => {}
        }
    }
    if asks_who && answering.silent.load(Ordering::SeqCst) > 0 {
        answering.silent.fetch_sub(1, Ordering::SeqCst);
        return None;
    }
    Some(said(engine, answering, request))
}

/// What the proxy or the part says to `request`.
fn said(engine: &Created, answering: &Answering, request: &Request) -> (u16, String) {
    let who = |owned: bool| if owned { "\"ours\"" } else { "\"open\"" }.to_owned();
    let url = request.url.as_str();
    if url.ends_with(ROUTING) {
        let table = answering.table.lock().ok().map(|table| table.clone());
        return (
            200,
            table
                .map(|table| crate::test_support::json(&table))
                .unwrap_or_default(),
        );
    }
    if url.ends_with(APPLY) {
        #[derive(serde::Deserialize)]
        struct Told {
            table: Routing,
        }
        let told = request.body.as_deref();
        if let Some(told) = told.and_then(|body| serde_json::from_str::<Told>(body).ok()) {
            let kept = std::fs::read_to_string(&answering.record).unwrap_or_default();
            if told.table.routes.iter().any(|one| one.host == PART) && !kept.contains("\"ours\"") {
                make(&answering.early, true);
            }
            make(&answering.table, told.table);
        }
        return (204, String::new());
    }
    if url.ends_with("/ready") {
        return (200, "true".to_owned());
    }
    let owned = holds(&answering.owned);
    if url.ends_with(OWNER) && holds(&answering.theirs) {
        return (200, "\"theirs\"".to_owned());
    }
    if url.ends_with(OWNER) {
        return (200, who(owned));
    }
    if url.ends_with(CLAIM) {
        let (port, name) = reached(engine, answering);
        if let Ok(mut claimed) = answering.claimed.lock() {
            claimed.push(port || name);
        }
        make(&answering.owned, true);
        return (200, who(true));
    }
    if url.ends_with("/request.intake/v1/owned") {
        return (200, owned.to_string());
    }
    if url.ends_with("/request.intake/v1/answers") {
        return (if owned { 204 } else { 401 }, String::new());
    }
    (404, String::new())
}

impl Machine {
    /// A machine running the proxy and the part, which speaks `capability` in `speaks`, held by
    /// lemonfiber and open to the household.
    async fn open(name: &str, (capability, speaks): (&str, &str)) -> Self {
        let project = lemonfiber_fixtures::scratch::Scratch::new(&format!("shutting-{name}"));
        let mut ctx = contracted_ctx(&project, ADAPTER, true, Fake::silent());
        let stack = crate::app::project::directory(&ctx).unwrap_or_default();
        for service in [ADAPTER, PROXY] {
            let key = crate::plugin::key_file(&stack, service);
            assert!(std::fs::create_dir_all(key.parent().unwrap_or(&stack)).is_ok());
            assert!(std::fs::write(&key, crate::test_support::CONTRACTED_KEY).is_ok());
        }
        assert!(crate::config::store::set(
            ctx.settings.env_file.as_deref().unwrap_or(&project),
            crate::wiring::FILLS_KEY,
            "proxy.front=proxy",
        )
        .is_ok());
        let mut part = contracted("asking", ADAPTER, capability);
        for adapter in &mut part.services {
            adapter.speaks = vec![speaks.to_owned()];
            adapter.fronts = Some(PART.to_owned());
        }
        let mut fronted = crate::test_support::a_placed(PART, &[], Some(PORT));
        fronted.reached = Some(crate::plugin::Reached::Household {
            port: PORT,
            hostname: "asks".to_owned(),
            group: None,
        });
        part.services.insert(0, fronted);
        let mut register = crate::plugin::Register::empty();
        for one in [the_proxy(true), part] {
            assert!(register.record(one).is_ok());
        }
        let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
        assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
        let engine = Arc::new(Created::default());
        let answering = Arc::new(Answering {
            table: Mutex::new(Routing {
                tls: Tls::Automatic,
                routes: Vec::new(),
            }),
            proxy: Mutex::new(Answers::Well),
            owned: Mutex::new(true),
            theirs: Mutex::new(false),
            silent: AtomicUsize::new(0),
            claimed: Mutex::new(Vec::new()),
            record: crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE)
                .unwrap_or_default(),
            early: Mutex::new(false),
        });
        let (runs, answers) = (Arc::clone(&engine), Arc::clone(&answering));
        ctx.seams.http = Fake::handing(move |request| {
            if to_the_proxy(&request.url) && holds(&answers.proxy) == Answers::Hanging {
                return Box::pin(std::future::pending());
            }
            let came = answered(&runs, &answers, &request)
                .map(|(status, body)| Response {
                    status,
                    headers: Vec::new(),
                    body,
                })
                .ok_or_else(|| Unreachable::once(&request.url, "nothing answers there"));
            Box::pin(std::future::ready(came))
        });
        let runs = Arc::clone(&engine);
        ctx.seams.runner =
            Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || recreate(&runs, &stack)));
        ctx.seams.engine = engine.clone();
        let machine = Self {
            _project: project,
            ctx,
            engine,
            answering,
        };
        machine.record("ours");
        machine.up().await;
        assert_eq!(
            super::super::super::fronting::refront(&machine.ctx).await,
            Some(State::Wired)
        );
        assert_eq!(machine.reached(), (true, true), "{name}");
        machine
    }

    /// The machine whose part is a request service.
    async fn asking(name: &str) -> Self {
        Self::open(name, ("request.intake", "request.intake@1.4")).await
    }

    /// Record who holds the part as `held`.
    fn record(&self, held: &str) {
        let mut baseline = Baseline::new();
        baseline.record(PART, FIELD, held, self.ctx.stamp());
        crate::seed::run::save_baseline(&self.ctx, &baseline);
    }

    /// Declare the part as `changing` makes it.
    fn declared(&self, changing: impl Fn(&mut crate::plugin::Placed)) {
        let mut register = crate::plugin::Register::empty();
        for one in crate::app::plugins::read_or_empty(&self.ctx).installed() {
            let mut one = one.clone();
            for placed in one.services.iter_mut().filter(|one| one.service == PART) {
                changing(placed);
            }
            assert!(register.record(one).is_ok());
        }
        let kept = crate::app::targets::beside_env(&self.ctx, crate::config::paths::PLUGINS);
        assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    }

    /// Declare that the part is reached as `reached`.
    fn reached_as(&self, reached: &crate::plugin::Reached) {
        self.declared(|placed| placed.reached = Some(reached.clone()));
    }

    /// The machine whose part is closed on record and by its port, its name still served by a
    /// proxy that answers as `proxy` from then on.
    async fn still_named(name: &str, proxy: Answers) -> Self {
        let machine = Self::asking(name).await;
        make(&machine.answering.owned, false);
        machine.record("not-ours");
        machine.up().await;
        make(&machine.answering.proxy, proxy);
        machine
    }

    /// Every service brought up on the project as a start writes it, and nothing more.
    async fn up(&self) {
        let services = [PART, ADAPTER, PROXY].map(str::to_owned);
        let brought = crate::settings::restarting::brought_up(&self.ctx, &services, &[]).await;
        assert!(brought.is_ok(), "{brought:?}");
    }

    /// What a start of the part came to, the engine having brought up what the project says.
    async fn started(&self) -> FirstStart {
        self.up().await;
        started(&self.ctx, &Containers::default(), &[PART.to_owned()]).await
    }

    /// Whether the household reaches the part at its port, and by its name.
    fn reached(&self) -> (bool, bool) {
        reached(&self.engine, &self.answering)
    }

    /// Whether the part is published at its port on this machine.
    fn answers_here(&self) -> bool {
        answers(&self.engine, |address| address.starts_with("127."))
    }

    /// How the part is said to stand.
    async fn stands(&self) -> Option<Ownerless> {
        let said = unowned_here(&self.ctx, Asking::Every).await;
        said.iter()
            .find(|one| one.service == PART)
            .map(|one| one.standing)
    }
}

/// How `said` says the part was turned, where it says so.
fn turned<'a>(said: &'a [Wiring], way: &str) -> Vec<&'a State> {
    said.iter()
        .filter(|one| one.connection.ends_with(&format!("{way} the household")))
        .map(|one| &one.state)
        .collect()
}

/// **The port and the name go with the owner and come back with the next.** The project is
/// written before a container is compared with it, or the part would be said closed on the port
/// it still has.
#[tokio::test(start_paused = true)]
async fn a_part_that_lost_its_owner_has_no_port_and_no_name_until_it_has_one_again() {
    let machine = Machine::asking("turned").await;
    make(&machine.answering.owned, false);

    let (closed, _) = shut(&machine.ctx, &|_| false).await;

    assert_eq!(machine.reached(), (false, false), "{closed:?}");
    assert!(
        !machine.answers_here(),
        "nothing here asks it before its owner exists"
    );
    assert_eq!(turned(&closed, "closed to"), [&State::Wired]);
    assert_eq!(machine.stands().await, Some(Ownerless::Closed));

    make(&machine.answering.owned, true);
    let unopened = unopened_now(&machine.ctx);
    let opened = settled(&machine.ctx, &unopened).await;

    assert_eq!(machine.reached(), (true, true), "{opened:?}");
    assert_eq!(turned(&opened, "open to"), [&State::Wired]);
    assert_eq!(machine.stands().await, None);
    assert!(settled(&machine.ctx, &unopened_now(&machine.ctx))
        .await
        .is_empty());
}

/// **Whatever left a way to a closed part, the next start takes it**, and until then nothing
/// says that nobody can reach it: a restore that forgot who holds it, a run cut off once it was
/// recorded as nobody's, and a proxy that did not answer when it was to drop the name.
#[tokio::test(start_paused = true)]
async fn every_way_left_to_a_closed_part_is_taken_by_the_next_start() {
    for left_by in ["a-restore", "a-cut-off", "a-silent-proxy"] {
        let machine = Machine::asking(left_by).await;
        make(&machine.answering.owned, false);
        match left_by {
            "a-restore" => {
                let forgetting = unrestoring(&machine.ctx, None).ok().flatten();
                assert!(forgetting.is_some_and(|one| one.done().is_ok()));
            }
            "a-cut-off" => machine.record("not-ours"),
            _ => {
                make(&machine.answering.proxy, Answers::Never);
                let first = machine.started().await;
                make(&machine.answering.proxy, Answers::Well);
                assert!(
                    matches!(
                        turned(&first.opened, "closed to").as_slice(),
                        [State::Failed { .. } | State::Skipped { .. }]
                    ),
                    "{first:?}"
                );
                assert_eq!(
                    first.unowned.first().map(|one| one.standing),
                    Some(Ownerless::Reachable)
                );
            }
        }
        assert!(machine.reached().1, "{left_by}: its name is still served");
        assert_eq!(
            machine.stands().await,
            Some(Ownerless::Reachable),
            "{left_by}"
        );

        let first = machine.started().await;

        assert_eq!(machine.reached(), (false, false), "{left_by}: {first:?}");
        assert_eq!(
            turned(&first.opened, "closed to"),
            [&State::Wired],
            "{left_by}"
        );
        assert_eq!(
            first.unowned.first().map(|one| one.standing),
            Some(Ownerless::Closed),
            "{left_by}"
        );
        assert!(
            turned(&machine.started().await.opened, "closed to").is_empty(),
            "{left_by}: there is nothing left to close"
        );
    }
}

/// A proxy that runs and does not say what it serves is never taken for one that serves
/// nothing, and one that does not run is.
#[tokio::test(start_paused = true)]
async fn a_name_nobody_can_say_is_gone_is_not_said_to_be_gone() {
    let machine = Machine::asking("unsaid").await;
    make(&machine.answering.owned, false);
    machine.record("not-ours");
    machine.up().await;
    make(&machine.answering.proxy, Answers::Never);

    assert_eq!(machine.stands().await, Some(Ownerless::Reachable));

    machine.engine.stop(PROXY);
    assert_eq!(machine.stands().await, Some(Ownerless::Closed));
}

/// **A seed closes a part nobody owns before it does anything else**, and says so.
#[tokio::test(start_paused = true)]
async fn a_seed_closes_a_part_that_lost_its_owner() {
    let machine = Machine::asking("seeded").await;
    make(&machine.answering.owned, false);

    let seeded = crate::seed::run::seed(&machine.ctx, false).await;

    let said = seeded.map(|report| report.wirings).unwrap_or_default();
    assert_eq!(machine.reached(), (false, false));
    assert_eq!(turned(&said, "closed to"), [&State::Wired], "{said:?}");
}

/// **A seed writes down that it holds a part before the proxy is handed its name**, so one cut off
/// between the two leaves no part open that its record calls closed.
#[tokio::test(start_paused = true)]
async fn a_seed_that_finds_a_part_held_writes_it_down_before_it_opens_it() {
    let machine = Machine::asking("written-first").await;
    machine.record("not-ours");
    make(&machine.answering.owned, false);
    let _ = machine.started().await;
    assert_eq!(machine.reached(), (false, false));
    make(&machine.answering.owned, true);

    let seeded = crate::seed::run::seed(&machine.ctx, false).await;

    let said = seeded.map(|report| report.wirings).unwrap_or_default();
    assert_eq!(machine.reached(), (true, true), "{said:?}");
    assert_eq!(turned(&said, "open to"), [&State::Wired], "{said:?}");
    assert!(!holds(&machine.answering.early));
}

/// **A part claimed over `owner.claim` is closed before it is claimed**, whether it says that
/// nobody owns it as the start comes to it or only once it has started, and open again once it
/// is lemonfiber's.
#[tokio::test(start_paused = true)]
async fn a_claimed_part_that_lost_its_owner_is_closed_while_it_is_claimed() {
    for (name, silent) in [("claimed-at-once", 0), ("claimed-once-up", 1)] {
        let machine = Machine::open(name, ("owner.claim", "owner.claim@1")).await;
        make(&machine.answering.owned, false);
        machine.answering.silent.store(silent, Ordering::SeqCst);

        let first = machine.started().await;

        assert_eq!(holds(&machine.answering.claimed), [false], "{name}");
        assert_eq!(machine.reached(), (true, true), "{name}: {first:?}");
        assert_eq!(
            turned(&first.opened, "closed to"),
            [&State::Wired],
            "{name}"
        );
        assert_eq!(turned(&first.opened, "open to"), [&State::Wired], "{name}");
    }
}

/// A part that is held and runs without its port, as one an install claimed does, is opened by
/// the next seed or start.
#[tokio::test(start_paused = true)]
async fn a_held_part_that_runs_without_its_port_is_given_it() {
    let machine = Machine::asking("unpublished").await;
    machine.record("not-ours");
    machine.up().await;
    machine.record("ours");
    assert_eq!(machine.reached(), (false, true));

    let first = settled(&machine.ctx, &unopened_now(&machine.ctx)).await;

    assert_eq!(machine.reached(), (true, true), "{first:?}");
    assert_eq!(turned(&first, "open to"), [&State::Wired]);
}

/// A household tier the operator keeps on this machine leaves nothing to open.
#[tokio::test(start_paused = true)]
async fn a_held_part_the_operator_keeps_on_this_machine_is_left_there() {
    let machine = Machine::asking("kept-here").await;
    let env = machine.ctx.settings.env_file.clone().unwrap_or_default();
    assert!(crate::config::store::set(&env, crate::config::LAN_BIND_KEY, "127.0.0.1").is_ok());
    machine.up().await;
    assert_eq!(machine.reached(), (false, true));

    let said = settled(&machine.ctx, &unopened_now(&machine.ctx)).await;

    assert!(said.is_empty(), "{said:?}");
}

/// Where that nobody owns a part cannot be written down, it stays open and that is said.
#[cfg(unix)]
#[tokio::test(start_paused = true)]
async fn a_part_whose_loss_cannot_be_written_down_is_said_to_be_open() {
    use std::os::unix::fs::PermissionsExt as _;
    let machine = Machine::asking("unwritten").await;
    make(&machine.answering.owned, false);
    let kept = crate::app::targets::beside_env(&machine.ctx, crate::config::paths::BASELINE);
    let beside = kept
        .as_deref()
        .and_then(std::path::Path::parent)
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let allow =
        |mode| std::fs::set_permissions(&beside, std::fs::Permissions::from_mode(mode)).is_ok();
    assert!(allow(0o500));

    let (_, open) = shut(&machine.ctx, &|_| false).await;

    assert!(allow(0o700));
    let said: Vec<Wiring> = open.iter().map(Unwritten::said).collect();
    assert!(
        matches!(turned(&said, "closed to").as_slice(), [State::Failed { detail }]
            if detail.contains("could not be written down")),
        "{said:?}"
    );
    assert_eq!(machine.stands().await, Some(Ownerless::Lost));
}

/// A part of the machine's own that the household does not reach is named all the same.
#[tokio::test(start_paused = true)]
async fn a_part_the_household_does_not_reach_is_named_where_nobody_owns_it() {
    let machine = Machine::asking("unreached").await;
    make(&machine.answering.owned, false);
    machine.reached_as(&crate::plugin::Reached::Loopback {
        port: PORT,
        group: None,
    });

    assert_eq!(machine.stands().await, Some(Ownerless::Lost));
    assert!(shut(&machine.ctx, &|_| false).await.0.is_empty());
}

/// **A part claimed over `owner.claim` is still asked by this machine while it is closed**, at the
/// port an install's proofs ask it at.
#[tokio::test(start_paused = true)]
async fn a_closed_part_that_is_claimed_answers_this_machine_alone() {
    let machine = Machine::open("asked-here", ("owner.claim", "owner.claim@1")).await;
    make(&machine.answering.owned, false);

    let (closed, _) = shut(&machine.ctx, &|_| false).await;

    assert_eq!(machine.reached(), (false, false), "{closed:?}");
    assert!(machine.answers_here());
}

/// A proxy that keeps the connection and says nothing is waited on no longer than a reading may
/// take, and what it may still serve is said to be reachable.
#[tokio::test(start_paused = true)]
async fn a_name_a_hanging_proxy_may_serve_is_said_to_be_reachable() {
    let machine = Machine::still_named("hanging", Answers::Hanging).await;

    assert_eq!(machine.stands().await, Some(Ownerless::Reachable));
}

/// **A part the household may still reach fails the seed, and is named by the act that changed what
/// is installed**, with the command that tries it again.
#[tokio::test(start_paused = true)]
async fn a_part_that_could_not_be_closed_is_named_by_a_seed_and_by_an_install() {
    let machine = Machine::still_named("named", Answers::Never).await;

    let unsure = crate::seed::run::owning::unsure(&machine.ctx).await;
    let left = crate::seed::run::reopened_since(&machine.ctx, &[]).await;

    assert!(
        matches!(unsure.as_slice(), [one] if matches!(one.state, State::Failed { .. })),
        "{unsure:?}"
    );
    assert!(
        left.iter()
            .any(|one| one.step.ends_with("closed to the household")
                && one.remedy.detail.as_deref() == Some("lemonfiber seed")),
        "{left:?}"
    );
}

/// A proxy that answers outside its contract is asked nothing until it is put right, and a part
/// whose name it may still serve is said not to be closed for that.
#[tokio::test(start_paused = true)]
async fn a_part_behind_a_proxy_that_answers_badly_is_not_said_to_be_closed() {
    let machine = Machine::still_named("badly", Answers::Badly).await;
    let _ = machine.started().await;

    let first = machine.started().await;

    assert!(
        matches!(turned(&first.opened, "closed to").as_slice(), [State::Skipped { reason }]
            if reason.contains("asked nothing")),
        "{first:?}"
    );
}

/// Where the project cannot be written, a part that is to be closed is said not to be.
#[tokio::test(start_paused = true)]
async fn a_part_whose_project_cannot_be_written_is_not_said_to_be_closed() {
    let machine = Machine::asking("unwritable").await;
    make(&machine.answering.owned, false);
    let stack = crate::app::project::directory(&machine.ctx).unwrap_or_default();
    let written = stack.join(crate::project::FILE);
    assert!(std::fs::remove_file(&written).is_ok());
    assert!(std::fs::create_dir_all(written.join("in-its-place")).is_ok());

    let first = settled(&machine.ctx, &unopened_now(&machine.ctx)).await;
    let closed = Box::pin(crate::app::engine::first::started(
        &machine.ctx,
        &Containers::default(),
        &[PART.to_owned()],
    ))
    .await;

    assert!(first.is_empty(), "it is held as yet: {first:?}");
    assert!(
        matches!(
            turned(&closed.opened, "closed to").as_slice(),
            [State::Failed { .. }]
        ),
        "{closed:?}"
    );
}

/// A part the household reaches by its name alone is closed by its name.
#[tokio::test(start_paused = true)]
async fn a_part_reached_by_its_name_alone_is_closed_by_its_name() {
    let machine = Machine::asking("by-name").await;
    machine.reached_as(&crate::plugin::Reached::Proxied {
        port: PORT,
        hostname: "asks".to_owned(),
        group: None,
    });
    machine.up().await;
    make(&machine.answering.owned, false);

    let (said, _) = shut(&machine.ctx, &|_| false).await;

    assert_eq!(machine.reached(), (false, false), "{said:?}");
    assert_eq!(turned(&said, "closed to"), [&State::Wired]);
}

/// The port the proxy publishes in the place of a part that declares egress is a way to that
/// part, for as long as the proxy publishes it.
#[tokio::test(start_paused = true)]
async fn a_port_the_proxy_publishes_in_its_place_is_a_way_to_a_part() {
    use lemonfiber_manifest::container::egressed::{Egress, Host};
    let machine = Machine::asking("in-its-place").await;
    make(&machine.answering.owned, false);
    machine.record("not-ours");
    machine.declared(|placed| {
        placed.fields.egress = Some(Egress {
            hosts: vec![Host {
                host: "api.example.invalid".to_owned(),
                read_from: vec!["index.ts:1".to_owned()],
            }],
            opens: Vec::new(),
            read_at: None,
        });
    });
    if let Ok(mut table) = machine.answering.table.lock() {
        table.routes.clear();
    }
    let running = |published: Vec<(String, u16, u16)>| {
        let part = One {
            service: PART.to_owned(),
            ..One::default()
        };
        let proxy = One {
            service: PROXY.to_owned(),
            entry: None,
            published: published
                .into_iter()
                .chain([("127.0.0.1".to_owned(), 8080, 8080)])
                .collect(),
        };
        machine.engine.create(vec![part, proxy]);
    };

    running(vec![("0.0.0.0".to_owned(), PORT, PORT)]);
    assert_eq!(machine.stands().await, Some(Ownerless::Reachable));

    running(Vec::new());
    assert_eq!(machine.stands().await, Some(Ownerless::Closed));
}
