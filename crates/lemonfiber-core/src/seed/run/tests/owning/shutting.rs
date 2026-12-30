//! A part closed to the household on a machine whose engine runs what the project says and
//! whose proxy serves the table it was handed: no port and no name is left to it, whatever left
//! one, and what is said of it says so.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use lemonfiber_fixtures::support::{spoke, Recording};
use lemonfiber_ports::docker::{
    Container, Engine, ExecOutput, Failure as EngineFailure, LogLine, LogQuery, Stats, ENTRY_LABEL,
};
use serde_norway::Value as Yaml;
use tokio::sync::mpsc::Receiver;

use super::super::fronting::{the_proxy, APPLY, ROUTING};
use super::*;
use crate::app::engine::first::started;
use crate::app::engine::Containers;
use crate::model::{FirstStart, Ownerless};
use crate::ports::http::{Request, Response};
use crate::ports::service::{Route, Routing, Tls};
use crate::seed::run::owning::{
    settled, shut, unopened_now, unowned_here, unrestoring, Asking, FIELD,
};

/// The part the household reaches at `asks`.
const PART: &str = "asker";

/// The proxy.
const PROXY: &str = "proxy";

/// The port the household reaches the part at.
const PORT: u16 = 5055;

/// What the project publishes of one service, with the entry it is created from.
struct Created {
    service: String,
    entry: Option<String>,
    published: Vec<(String, u16, u16)>,
}

/// An engine running each service as the project said when it was last brought up.
struct Running {
    project: PathBuf,
    created: Mutex<Vec<Created>>,
}

impl Running {
    /// Create every service again from the project as it is written now.
    fn recreate(&self) {
        let read = |file: &str| -> Yaml {
            let text = std::fs::read_to_string(self.project.join(file)).unwrap_or_default();
            serde_norway::from_str(&text).unwrap_or_default()
        };
        let (project, labels) = (read(crate::project::FILE), read(crate::project::LABELS));
        let of = |document: &Yaml, service: &str, key: &str| {
            document
                .get("services")
                .and_then(|services| services.get(service))
                .and_then(|entry| entry.get(key))
                .cloned()
                .unwrap_or_default()
        };
        let created = [PART, PROXY].map(|service| Created {
            service: service.to_owned(),
            entry: of(&labels, service, "labels")
                .get(ENTRY_LABEL)
                .and_then(Yaml::as_str)
                .map(str::to_owned),
            published: of(&project, service, "ports")
                .as_sequence()
                .into_iter()
                .flatten()
                .filter_map(Yaml::as_str)
                .filter_map(published)
                .collect(),
        });
        if let Ok(mut held) = self.created.lock() {
            *held = created.into();
        }
    }
}

/// A published port as the project writes it, its host's the container's where it names none.
fn published(written: &str) -> Option<(String, u16, u16)> {
    let mut parts = written.rsplitn(3, ':');
    let inside: u16 = parts.next()?.parse().ok()?;
    let host = parts.next()?.parse().unwrap_or(inside);
    Some((parts.next()?.to_owned(), host, inside))
}

#[async_trait::async_trait]
impl Engine for Running {
    async fn list(&self, project: &str) -> Result<Vec<Container>, EngineFailure> {
        let mut engine = Reporting::holding(&[], Lifecycle::Running, Health::Healthy);
        if let Ok(created) = self.created.lock() {
            for one in created.iter() {
                let ports: Vec<(&str, &str, u16, u16)> = one
                    .published
                    .iter()
                    .map(|(address, host, inside)| {
                        (one.service.as_str(), address.as_str(), *host, *inside)
                    })
                    .collect();
                engine = engine.alongside(
                    Reporting::holding(&[&one.service], Lifecycle::Running, Health::Healthy)
                        .forwarding(&ports)
                        .labelled(&one.service, one.entry.as_deref(), &[]),
                );
            }
        }
        engine.list(project).await
    }

    async fn exec(&self, container: &str, argv: &[String]) -> Result<ExecOutput, EngineFailure> {
        Reporting::absent().exec(container, argv).await
    }

    async fn stats(&self, project: &str) -> Result<Receiver<(String, Stats)>, EngineFailure> {
        Reporting::absent().stats(project).await
    }

    async fn logs(
        &self,
        project: &str,
        services: &[String],
        query: LogQuery,
    ) -> Result<Receiver<LogLine>, EngineFailure> {
        Reporting::absent().logs(project, services, query).await
    }
}

/// How the proxy and the part answer.
struct Answering {
    /// What the proxy serves.
    table: Mutex<Routing>,
    /// Whether the proxy answers.
    proxy: Mutex<bool>,
    /// Whether the part has an owner, who is lemonfiber.
    owned: Mutex<bool>,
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
    engine: Arc<Running>,
    answering: Arc<Answering>,
}

/// Whether the household reaches the part on `engine` and by the table `answering` serves.
fn reached(engine: &Running, answering: &Answering) -> (bool, bool) {
    let at_its_port = engine.created.lock().is_ok_and(|created| {
        created
            .iter()
            .filter(|one| one.service == PART)
            .flat_map(|one| &one.published)
            .any(|(address, host, _)| *host == PORT && !address.starts_with("127."))
    });
    let by_its_name = answering
        .table
        .lock()
        .is_ok_and(|table| table.routes.iter().any(|route| route.host == PART));
    (at_its_port, by_its_name)
}

/// What the proxy or the part answers `request`.
fn answered(engine: &Running, answering: &Answering, request: &Request) -> (u16, String) {
    let who = |owned: bool| if owned { "\"ours\"" } else { "\"open\"" }.to_owned();
    let url = request.url.as_str();
    let to_the_proxy = url.ends_with(ROUTING) || url.ends_with(APPLY);
    if to_the_proxy && !holds(&answering.proxy) {
        return (503, String::new());
    }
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
    let asks_who = url.ends_with(OWNER) || url.ends_with("/request.intake/v1/owned");
    if asks_who && answering.silent.load(Ordering::SeqCst) > 0 {
        answering.silent.fetch_sub(1, Ordering::SeqCst);
        return (500, String::new());
    }
    let owned = holds(&answering.owned);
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
        let mut ctx = contracted_ctx(&project, PART, true, Fake::silent());
        let stack = crate::app::project::directory(&ctx).unwrap_or_default();
        for service in [PART, PROXY] {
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
        let mut part = contracted("asking", PART, capability);
        for placed in &mut part.services {
            placed.speaks = vec![speaks.to_owned()];
            placed.reached = Some(crate::plugin::Reached::Household {
                port: PORT,
                hostname: "asks".to_owned(),
                group: None,
            });
        }
        let mut register = crate::plugin::Register::empty();
        for one in [the_proxy(true), part] {
            assert!(register.record(one).is_ok());
        }
        let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::PLUGINS);
        assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
        let engine = Arc::new(Running {
            project: stack,
            created: Mutex::new(Vec::new()),
        });
        let answering = Arc::new(Answering {
            table: Mutex::new(Routing {
                tls: Tls::Automatic,
                routes: Vec::new(),
            }),
            proxy: Mutex::new(true),
            owned: Mutex::new(true),
            silent: AtomicUsize::new(0),
            claimed: Mutex::new(Vec::new()),
            record: crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE)
                .unwrap_or_default(),
            early: Mutex::new(false),
        });
        let (runs, answers) = (Arc::clone(&engine), Arc::clone(&answering));
        ctx.seams.http = Fake::handing(move |request| {
            let (status, body) = answered(&runs, &answers, &request);
            Box::pin(async move {
                Ok(Response {
                    status,
                    headers: Vec::new(),
                    body,
                })
            })
        });
        let runs = Arc::clone(&engine);
        ctx.seams.runner =
            Arc::new(Recording::answering(Ok(spoke(""))).on("up", move || runs.recreate()));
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

    /// Every service brought up on the project as a start writes it, and nothing more.
    async fn up(&self) {
        let services = [PART, PROXY].map(str::to_owned);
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
        let created = self.engine.created.lock();
        created.is_ok_and(|created| {
            created
                .iter()
                .filter(|one| one.service == PART)
                .flat_map(|one| &one.published)
                .any(|(address, host, _)| *host == PORT && address.starts_with("127."))
        })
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

    let closed = shut(&machine.ctx, &|_| false).await;

    assert_eq!(machine.reached(), (false, false), "{closed:?}");
    assert!(machine.answers_here(), "this machine still asks it");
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
                make(&machine.answering.proxy, false);
                let first = machine.started().await;
                make(&machine.answering.proxy, true);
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
    make(&machine.answering.proxy, false);

    assert_eq!(machine.stands().await, Some(Ownerless::Reachable));

    if let Ok(mut created) = machine.engine.created.lock() {
        created.retain(|one| one.service != PROXY);
    }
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

    let said = shut(&machine.ctx, &|_| false).await;

    assert!(allow(0o700));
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
    let mut register = crate::app::plugins::read_or_empty(&machine.ctx);
    let mut installed: Vec<_> = register.installed().to_vec();
    register = crate::plugin::Register::empty();
    for one in &mut installed {
        for placed in one.services.iter_mut().filter(|one| one.service == PART) {
            placed.reached = Some(crate::plugin::Reached::Loopback {
                port: PORT,
                group: None,
            });
        }
        assert!(register.record(one.clone()).is_ok());
    }
    let kept = crate::app::targets::beside_env(&machine.ctx, crate::config::paths::PLUGINS);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());

    assert_eq!(machine.stands().await, Some(Ownerless::Lost));
    assert!(shut(&machine.ctx, &|_| false).await.is_empty());
}
