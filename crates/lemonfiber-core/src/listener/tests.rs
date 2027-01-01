//! The listener as every run on one machine shares it: a machine whose ports are scripted,
//! what is kept, and what a fence and a service are told from it.

use std::collections::BTreeSet;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_fixtures::proving::Proving;
use lemonfiber_fixtures::scratch::Scratch;

use super::record::{self, Record};
use super::{Drawing, Listened, Listens, Opening, Untaken, needed, opening, settled};
use crate::app::Ctx;
use crate::certificate::Kept;
use crate::config::Settings;
use crate::platform::Environment;
use crate::ports::program::{Ran, Unran};

/// The address the engine of these cases gives this machine.
pub(super) const GATEWAY: Ipv4Addr = Ipv4Addr::new(172, 17, 0, 1);

/// What one machine's ports hold.
#[derive(Debug, Default)]
struct Held {
    /// Each address a run of lemonfiber answers on.
    ours: BTreeSet<SocketAddr>,
    /// Each port another program holds, at every address.
    others: BTreeSet<u16>,
    /// The most addresses lemonfiber answered on at once.
    most: usize,
    /// How many times a run took one.
    taken: usize,
    /// Whether no address but loopback is this machine's.
    astray: bool,
    /// Whether every port is held by another program.
    full: bool,
}

/// One machine's ports, shared by every run on it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Ports(Arc<Mutex<Held>>);

impl Ports {
    /// What they hold, changed.
    fn with<T>(&self, change: impl FnOnce(&mut Held) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Another program takes `port`.
    pub(super) fn taken_by_another(&self, port: u16) {
        self.with(|held| held.others.insert(port));
    }

    /// The other program lets go of `port`.
    pub(super) fn let_go(&self, port: u16) {
        self.with(|held| held.others.remove(&port));
    }

    /// Every port is another program's from now on.
    pub(super) fn filled(&self) {
        self.with(|held| held.full = true);
    }

    /// No address but loopback is this machine's where `astray`.
    pub(super) fn astray(&self, astray: bool) {
        self.with(|held| held.astray = astray);
    }

    /// Where lemonfiber answers now.
    pub(crate) fn ours(&self) -> Vec<SocketAddr> {
        self.with(|held| held.ours.iter().copied().collect())
    }

    /// The most addresses lemonfiber ever answered on at once, and how often one was taken.
    pub(super) fn ever(&self) -> (usize, usize) {
        self.with(|held| (held.most, held.taken))
    }

    /// Whether `at` could be taken now.
    fn could(&self, at: SocketAddr) -> Result<(), Untaken> {
        self.with(|held| {
            if held.astray && !at.ip().is_loopback() {
                return Err(Untaken::Elsewhere(at));
            }
            if held.full || held.others.contains(&at.port()) || held.ours.contains(&at) {
                return Err(Untaken::Held(at));
            }
            Ok(())
        })
    }
}

/// An address answered on for a run, let go of once dropped.
struct Taken {
    /// The machine's ports.
    ports: Ports,
    /// Where.
    at: SocketAddr,
    /// The run it answers for, which what answers holds.
    _ctx: Ctx,
}

impl Listened for Taken {}

impl Drop for Taken {
    fn drop(&mut self) {
        self.ports.with(|held| held.ours.remove(&self.at));
    }
}

#[async_trait]
impl Listens for Ports {
    fn serves(&self) -> bool {
        true
    }

    async fn free(&self, at: SocketAddr) -> Result<(), Untaken> {
        self.could(at)
    }

    async fn opened(
        &self,
        ctx: &Ctx,
        at: SocketAddr,
        _certificate: &Kept,
    ) -> Result<Box<dyn Listened>, Untaken> {
        self.could(at)?;
        self.with(|held| {
            held.ours.insert(at);
            held.most = held.most.max(held.ours.len());
            held.taken += 1;
        });
        Ok(Box::new(Taken {
            ports: self.clone(),
            at,
            _ctx: ctx.clone(),
        }))
    }

    async fn presents(&self, at: SocketAddr, _pin: &str) -> bool {
        self.with(|held| held.ours.contains(&at))
    }
}

/// A machine whose stack cannot be read, on `environment`, keeping its configuration under a
/// directory of its own, whose engine answers `fence gateway` with `answered`, with `ports`.
pub(super) fn machine(
    named: &str,
    environment: Environment,
    answered: Result<Ran, Unran>,
    ports: &Ports,
) -> Ctx {
    let dir = Scratch::new(&format!("listener-{named}"));
    let env = dir.join(".env");
    let _ = std::fs::write(&env, "");
    crate::test_support::a_context()
        .over(crate::test_support::nowhere())
        .environment(environment)
        .settings(Settings {
            companion: Some(dir.to_path_buf()),
            env_file: Some(env),
            ..Settings::default()
        })
        .holding(dir)
        .build()
        .with_random(Arc::new(lemonfiber_adapters::Os))
        .with_program(Proving::commanded(vec![("gateway", answered)], unasked()))
        .with_listening(Arc::new(ports.clone()))
}

/// The engine's answer where it gives this machine [`GATEWAY`].
pub(super) fn given() -> Result<Ran, Unran> {
    Proving::exited(0, &format!("{GATEWAY}\n"))
}

/// An engine that answers nothing.
pub(super) fn unasked() -> Result<Ran, Unran> {
    Err(Unran::Unreachable {
        reason: "no engine in a test".to_owned(),
    })
}

/// A machine whose engine gives it [`GATEWAY`] and forwards containers to its loopback, and
/// its ports.
pub(super) fn desktop(named: &str) -> (Ctx, Ports) {
    let ports = Ports::default();
    (machine(named, Environment::MacOs, given(), &ports), ports)
}

/// A machine with a port drawn and the listener wanted, which no run serves yet.
pub(crate) async fn wanting(named: &str) -> Ctx {
    let (ctx, _ports) = desktop(named);
    let drawn = super::drawing::prepared(&ctx, super::drawing::Drawing::Afresh).await;
    assert_eq!(drawn, Ok(true));
    ctx
}

/// Keep that a run has served the listener on `port` with a certificate made, as the run that
/// did would.
pub(crate) fn serving_on(ctx: &Ctx, port: u16) {
    let at = if ctx.environment.resolves_host_gateway() {
        Ipv4Addr::LOCALHOST
    } else {
        GATEWAY
    };
    assert!(super::asked::certificate(ctx).is_ok());
    keep(ctx, &mut |kept| {
        kept.wanted = true;
        kept.port = Some(port);
        kept.gateway = Some(GATEWAY);
        kept.served = Some((at, port).into());
    });
}

/// Keep that no fence of `ctx`'s opens to the listener, for `why`.
pub(crate) fn closed_to_fences(ctx: &Ctx, why: &str) {
    keep(ctx, &mut |kept| kept.closed = Some(why.to_owned()));
}

/// What `ctx` keeps.
pub(super) fn kept(ctx: &Ctx) -> Record {
    record::read(ctx).unwrap_or_default()
}

/// What `ctx` keeps, changed.
pub(super) fn keep(ctx: &Ctx, change: &mut dyn FnMut(&mut Record)) {
    assert_eq!(record::changed(ctx, change), Ok(()));
}

/// The fillers of a stack holding `services`, each a service and the capability it speaks.
fn fillers(services: &[(&str, &str)]) -> crate::wiring::Fillers {
    let installed: Vec<_> = services
        .iter()
        .map(|(service, capability)| crate::test_support::contracted(service, service, capability))
        .collect();
    crate::test_support::stack_fillers(
        Vec::new(),
        &installed,
        None,
        crate::plugin::first_party::EMBEDDED,
    )
}

#[test]
fn it_is_needed_only_where_a_service_tells_events_or_draws_metrics() {
    assert!(needed(&fillers(&[("drawing", "metrics.render")])));
    assert!(needed(&fillers(&[("curating", "library.curate")])));
    assert!(needed(&fillers(&[("playing", "media.serve")])));
    assert!(!needed(&fillers(&[("asking", "requests.serve")])));
    assert!(!needed(&fillers(&[])));
}

#[tokio::test]
async fn a_stack_that_needs_it_no_more_has_it_wanted_no_more_and_keeps_its_port() {
    let (ctx, _ports) = desktop("wanted");

    assert_eq!(
        settled(&ctx, &fillers(&[]), Drawing::Afresh).await,
        Ok(false)
    );
    assert!(!record::at(&ctx).is_some_and(|path| path.exists()));

    assert_eq!(
        settled(
            &ctx,
            &fillers(&[("drawing", "metrics.render")]),
            Drawing::Afresh
        )
        .await,
        Ok(true)
    );
    let drawn = kept(&ctx);
    assert!(drawn.wanted);
    assert_eq!(
        settled(&ctx, &fillers(&[]), Drawing::Afresh).await,
        Ok(false)
    );
    let after = kept(&ctx);
    assert!(!after.wanted);
    assert_eq!(after.port, drawn.port);
    assert!(after.port.is_some());
}

#[tokio::test]
async fn a_rehearsal_draws_no_port_and_keeps_nothing() {
    let (ctx, _ports) = desktop("rehearsed");
    let rehearsing = ctx.clone().rehearsing();

    assert_eq!(
        settled(
            &rehearsing,
            &fillers(&[("drawing", "metrics.render")]),
            Drawing::Afresh
        )
        .await,
        Ok(false)
    );
    assert!(!record::at(&ctx).is_some_and(|path| path.exists()));
}

/// A fence is handed the address a container reaches this machine at, not the one it is
/// served on, and only once a run has served it on the port kept.
#[test]
fn a_fence_is_handed_an_opening_only_once_a_run_has_served_it_there() {
    let (ctx, _ports) = desktop("opening");
    assert!(opening(&ctx).is_err());

    keep(&ctx, &mut |kept| {
        kept.port = Some(20_001);
        kept.gateway = Some(GATEWAY);
    });
    assert!(opening(&ctx).is_err_and(|why| why.contains("20001")));

    keep(&ctx, &mut |kept| {
        kept.served = Some((Ipv4Addr::LOCALHOST, 20_001).into());
    });
    let opened = opening(&ctx);
    assert_eq!(
        opened,
        Ok(Opening {
            address: GATEWAY,
            port: 20_001,
        })
    );
    assert_eq!(
        opened.map(|opening| opening.to_string()),
        Ok("172.17.0.1:20001".to_owned())
    );

    keep(&ctx, &mut |kept| kept.port = Some(20_002));
    assert!(opening(&ctx).is_err());
}

#[test]
fn an_opening_no_fence_opens_to_is_said_with_why() {
    let (ctx, _ports) = desktop("closed");
    keep(&ctx, &mut |kept| {
        kept.port = Some(20_001);
        kept.served = Some((Ipv4Addr::LOCALHOST, 20_001).into());
    });
    assert!(opening(&ctx).is_err_and(|why| why.contains("was not asked")));

    keep(&ctx, &mut |kept| {
        kept.ungiven = Some("it is given two".to_owned());
    });
    assert_eq!(opening(&ctx), Err("it is given two".to_owned()));

    keep(&ctx, &mut |kept| {
        kept.gateway = Some(GATEWAY);
        kept.closed = Some("no network gives itself that".to_owned());
    });
    assert_eq!(
        opening(&ctx),
        Err("no network gives itself that".to_owned())
    );
}

/// Where the engine runs on this machine it is served on the address the engine gives its
/// host, never on loopback alone and never on an address that is every machine's.
#[test]
fn it_is_bound_where_containers_reach_this_machine_and_nowhere_else() {
    let ports = Ports::default();
    let desktop = machine("bound-desktop", Environment::MacOs, given(), &ports);
    let native = machine("bound-native", Environment::LinuxNative, given(), &ports);
    let unknown = machine("bound-unknown", Environment::Unsupported, given(), &ports);
    let at = |gateway: Option<Ipv4Addr>| Record {
        port: Some(20_001),
        gateway,
        ..Record::default()
    };

    assert_eq!(
        at(Some(GATEWAY)).bound(&desktop),
        Ok((Ipv4Addr::LOCALHOST, 20_001).into())
    );
    assert_eq!(
        at(Some(GATEWAY)).bound(&native),
        Ok((GATEWAY, 20_001).into())
    );
    assert!(at(None).bound(&native).is_err());
    assert!(at(Some(GATEWAY)).bound(&unknown).is_err());
    assert!(Record::default().bound(&desktop).is_err());
    for everyones in [
        Ipv4Addr::UNSPECIFIED,
        Ipv4Addr::LOCALHOST,
        Ipv4Addr::BROADCAST,
        Ipv4Addr::new(224, 0, 0, 1),
    ] {
        assert!(at(Some(everyones)).bound(&native).is_err(), "{everyones}");
    }

    let mut remote = desktop.clone();
    remote.settings.docker = crate::ports::docker::Target::at(
        "ssh://operator@server",
        crate::ports::docker::Origin::Variable,
    );
    assert!(
        at(Some(GATEWAY))
            .bound(&remote)
            .is_err_and(|why| why.contains("another machine"))
    );
}

#[test]
fn nothing_is_kept_where_there_is_nowhere_to_keep_it() {
    let ctx = crate::test_support::a_context().build();
    assert!(opening(&ctx).is_err_and(|why| why.contains("configuration directory")));
    assert!(
        record::changed(&ctx, &mut |kept| kept.wanted = true)
            .is_err_and(|why| why.contains("configuration directory"))
    );
}

/// A run with no sockets of its own says so, and answers that nothing it could serve is
/// presented anywhere.
#[tokio::test]
async fn a_run_with_no_sockets_serves_nothing() {
    let (ctx, _ports) = desktop("nowhere");
    let at = (Ipv4Addr::LOCALHOST, 20_001).into();
    let certificate = super::asked::certificate(&ctx);
    let Ok(certificate) = certificate else {
        unreachable!("a certificate is made where none is kept");
    };
    let nowhere = super::Nowhere;

    assert!(!nowhere.serves());
    assert_eq!(nowhere.free(at).await, Ok(()));
    assert!(matches!(
        nowhere.opened(&ctx, at, &certificate).await.map(drop),
        Err(Untaken::Refused { .. })
    ));
    assert!(!nowhere.presents(at, &certificate.fingerprint).await);
}
