//! The listener on real sockets: what a container is answered over TLS, how a flood is held
//! apart from everything else the run does, and one run handing over to another.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use lemonfiber_core::app::Ctx;
use lemonfiber_core::certificate::{kept_or_made, Kept};
use lemonfiber_core::config::Settings;
use lemonfiber_core::listener::{Listens as _, Untaken};
use lemonfiber_core::ports::digest::sha256;
use lemonfiber_fixtures::scratch::Scratch;
use tokio::net::TcpStream;

use super::{Sockets, LIMITS};

/// The key the core minted for the renderer in these cases.
const KEY: &str = "a-key-minted-for-the-renderer-alone";

/// A query the renderer asks.
const QUERY: &str = "/api/metrics/query/api/v1/query?query=vector(1)&time=60";

/// A machine whose renderer was minted [`KEY`], and its certificate.
fn machine(named: &str) -> (Ctx, Kept) {
    let dir = Scratch::new(&format!("listening-{named}"));
    let kept = serde_json::json!({
        "schema": 1,
        "written_by": "0.1.0",
        "key": sha256(KEY),
        "of": "grafana",
    });
    let _ = std::fs::write(dir.join("metrics-renderer.json"), kept.to_string());
    let ctx = lemonfiber_testing::context::a_context()
        .settings(Settings {
            env_file: Some(dir.join(".env")),
            companion: Some(dir.to_path_buf()),
            ..Settings::default()
        })
        .holding(dir)
        .build()
        .with_listening(Arc::new(Sockets));
    let directory = ctx.settings.companion.clone().unwrap_or_default();
    match kept_or_made(ctx.seams.confined.as_ref(), &directory) {
        Ok(certificate) => (ctx, certificate),
        Err(why) => unreachable!("{why}"),
    }
}

/// An address on loopback nothing listens on.
fn free_address() -> SocketAddr {
    std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .unwrap_or_else(|why| unreachable!("{why}"))
}

/// What `GET` of `path` at `at` with `key` is answered over TLS pinned to `pin`: its status
/// and its body, or nothing where nothing answered.
async fn fetched(
    at: SocketAddr,
    pin: &str,
    path: &str,
    key: Option<&str>,
) -> Option<(u16, String)> {
    let client = lemonfiber_pinned::client(&[pin.to_owned()], Some(Duration::from_secs(10)))?;
    let mut asking = client.get(format!("https://{at}{path}"));
    if let Some(key) = key {
        asking = asking.bearer_auth(key);
    }
    let answered = asking.send().await.ok()?;
    let status = answered.status().as_u16();
    Some((status, answered.text().await.unwrap_or_default()))
}

#[tokio::test]
async fn it_answers_over_tls_with_its_certificate_until_it_is_let_go_of() {
    let (ctx, certificate) = machine("answers");
    let at = free_address();
    let pin = certificate.fingerprint.clone();
    assert_eq!(Sockets.free(at).await, Ok(()));
    let Ok(answering) = Sockets.opened(&ctx, at, &certificate).await else {
        unreachable!("a free loopback port could not be taken");
    };

    assert_eq!(
        Arc::strong_count(&ctx.act),
        1,
        "what answers holds the act that serves it"
    );
    assert!(Sockets.serves());
    assert!(Sockets.presents(at, &pin).await);
    assert!(!Sockets.presents(at, &sha256("another certificate")).await);
    assert_eq!(Sockets.free(at).await, Err(Untaken::Held(at)));
    assert!(matches!(
        Sockets.opened(&ctx, at, &certificate).await.map(drop),
        Err(Untaken::Held(_))
    ));
    let read = fetched(at, &pin, QUERY, Some(KEY)).await;
    assert!(
        matches!(&read, Some((200, said)) if said.contains("success")),
        "{read:?}"
    );
    assert_eq!(
        fetched(at, &pin, QUERY, None).await,
        Some((401, String::new()))
    );
    assert_eq!(
        fetched(at, &pin, "/", Some(KEY)).await,
        Some((404, String::new()))
    );

    assert!(!super::presented("not an address", &pin).await);

    drop(answering);
    assert_eq!(Sockets.free(at).await, Ok(()), "the port closes with it");
    assert!(!Sockets.presents(at, &pin).await);
}

#[tokio::test]
async fn an_address_that_is_not_this_machines_is_told_from_one_that_is_held() {
    let (ctx, certificate) = machine("elsewhere");
    let documentation: SocketAddr = (Ipv4Addr::new(192, 0, 2, 1), 20_001).into();
    assert!(matches!(
        Sockets
            .opened(&ctx, documentation, &certificate)
            .await
            .map(drop),
        Err(Untaken::Elsewhere(_))
    ));
}

/// A certificate kept with the key of another serves nothing, and the port is let go of.
#[tokio::test]
async fn a_certificate_its_key_does_not_belong_to_serves_nothing() {
    let (ctx, _) = machine("mismatched");
    let (another, _) = machine("mismatching");
    let directory = |ctx: &Ctx| ctx.settings.companion.clone().unwrap_or_default();
    let key = "key.pem";
    assert!(std::fs::copy(directory(&another).join(key), directory(&ctx).join(key)).is_ok());
    let Ok(mismatched) = kept_or_made(ctx.seams.confined.as_ref(), &directory(&ctx)) else {
        unreachable!("both halves read");
    };

    let at = free_address();
    let refused = Sockets.opened(&ctx, at, &mismatched).await.map(drop);
    assert!(
        matches!(&refused, Err(Untaken::Refused { why, .. }) if !why.is_empty()),
        "{refused:?}"
    );
    assert_eq!(Sockets.free(at).await, Ok(()));
}

/// A key dropped while the listener runs, as a restore drops it by putting another file in the
/// place of the one it was kept in, opens nothing at the next query.
#[tokio::test]
async fn a_key_dropped_while_it_answers_is_refused_at_the_next_query() {
    let (ctx, certificate) = machine("dropped");
    let at = free_address();
    let pin = certificate.fingerprint.clone();
    let Ok(_answering) = Sockets.opened(&ctx, at, &certificate).await else {
        unreachable!("a free loopback port could not be taken");
    };
    let before = fetched(at, &pin, QUERY, Some(KEY)).await;
    assert!(matches!(before, Some((200, _))), "{before:?}");

    let config = ctx.settings.companion.clone().unwrap_or_default();
    let copy = config.join("restored.json");
    assert!(std::fs::write(&copy, r#"{"schema":1,"written_by":"0.1.0"}"#).is_ok());
    assert!(std::fs::rename(&copy, config.join("metrics-renderer.json")).is_ok());

    assert_eq!(
        fetched(at, &pin, QUERY, Some(KEY)).await,
        Some((401, String::new()))
    );
}

/// Every way an operating system refuses an address, as the core tells them apart.
#[test]
fn each_refusal_of_an_address_is_told_apart() {
    let at = free_address();
    let refused = |kind| super::untaken(at, &std::io::Error::from(kind));
    assert_eq!(refused(std::io::ErrorKind::AddrInUse), Untaken::Held(at));
    assert_eq!(
        refused(std::io::ErrorKind::PermissionDenied),
        Untaken::Held(at)
    );
    assert_eq!(
        refused(std::io::ErrorKind::AddrNotAvailable),
        Untaken::Elsewhere(at)
    );
    assert!(matches!(
        refused(std::io::ErrorKind::OutOfMemory),
        Untaken::Refused { .. }
    ));
}

/// Connections past the ceiling are closed as they arrive, and those that say nothing are let
/// go of, so the listener answers again after a flood with nothing done to it.
#[tokio::test]
async fn a_flood_of_silent_connections_is_let_go_of() {
    let (ctx, certificate) = machine("flooded");
    let at = free_address();
    let Ok(_answering) = Sockets.opened(&ctx, at, &certificate).await else {
        unreachable!("a free loopback port could not be taken");
    };
    let mut flood = Vec::new();
    for _ in 0..LIMITS.shares.at_once * 2 {
        flood.push(TcpStream::connect(at).await);
    }
    let began = Instant::now();
    let answered = loop {
        let read = fetched(at, &certificate.fingerprint, QUERY, Some(KEY)).await;
        if read.is_some() || began.elapsed() > LIMITS.headers_within * 4 {
            break read;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    };
    assert!(matches!(answered, Some((200, _))), "{answered:?}");
    drop(flood);
}

/// What `work` comes to on a runtime of its own, in a thread of its own.
fn apart<T: Send + 'static>(
    work: impl std::future::Future<Output = T> + Send + 'static,
) -> std::thread::JoinHandle<Option<T>> {
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .ok()
            .map(|runtime| runtime.block_on(work))
    })
}

/// It answers while the one thread this run waits on is taken up, since nothing it does is
/// carried out there.
#[tokio::test]
async fn it_answers_in_threads_of_its_own() {
    let (ctx, certificate) = machine("threads");
    let at = free_address();
    let Ok(_answering) = Sockets.opened(&ctx, at, &certificate).await else {
        unreachable!("a free loopback port could not be taken");
    };
    let pin = certificate.fingerprint.clone();
    let asking = apart(async move { fetched(at, &pin, QUERY, Some(KEY)).await });
    let read = asking.join().ok().flatten().flatten();
    assert!(matches!(read, Some((200, _))), "{read:?}");
}

/// What a run does beside the listener keeps its own time while the listener is flooded with
/// queries, with their key and without.
#[tokio::test]
async fn a_flood_slows_nothing_else_the_run_does() {
    let (ctx, certificate) = machine("apart");
    let at = free_address();
    let Ok(_answering) = Sockets.opened(&ctx, at, &certificate).await else {
        unreachable!("a free loopback port could not be taken");
    };
    let pin = certificate.fingerprint.clone();
    let flooding = apart(async move {
        let heavy = "/api/metrics/query/api/v1/query_range?\
                     query=sum(vector(1))&start=0&end=600000&step=60";
        let until = Instant::now() + Duration::from_secs(4);
        let mut asking = tokio::task::JoinSet::new();
        for one in 0..48 {
            let pin = pin.clone();
            asking.spawn(async move {
                let mut answered = 0_u32;
                while Instant::now() < until {
                    let key = (one % 2 == 0).then_some(KEY);
                    answered += u32::from(fetched(at, &pin, heavy, key).await.is_some());
                }
                answered
            });
        }
        let mut answered = 0;
        while let Some(one) = asking.join_next().await {
            answered += one.unwrap_or_default();
        }
        answered
    });

    let every = Duration::from_millis(100);
    let mut due = tokio::time::interval(every);
    due.tick().await;
    let mut late = Duration::ZERO;
    for _ in 0..30 {
        let began = Instant::now();
        due.tick().await;
        late = late.max(began.elapsed().saturating_sub(every));
    }
    assert!(late < Duration::from_secs(1), "a wake was {late:?} late");
    let answered = flooding.join().ok().flatten().unwrap_or_default();
    assert!(answered > 0, "the flood was answered nothing");
}
