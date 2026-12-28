//! The sockets the stack's own containers reach the core on, apart from the web interface.
//!
//! Which run listens, where, and whether anything here needs it is the core's to settle;
//! this takes the one address the core names and answers on it. It answers on a runtime of
//! its own, in threads of its own, so however many ask there nothing else the run does waits
//! on them.

use std::net::SocketAddr;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_core::app::Ctx;
use lemonfiber_core::certificate::Kept;
use lemonfiber_core::listener::{Listened, Listens, Untaken};
use lemonfiber_pinned::Https;
use tokio::net::{TcpListener, TcpStream};
use tokio::runtime::Runtime;
use tokio::sync::{oneshot, watch};

use crate::ui::answering::{answering, Accepting, Limits, Shares};
use crate::ui::encrypted;

/// The bounds the listener answers under.
///
/// Everything a container sends is small and sent at once, so it is given less time than a
/// browser is; and a connection is let go of after a minute, so one that reads its answer a
/// byte at a time holds its slot no longer than that.
const LIMITS: Limits = Limits {
    headers_within: Duration::from_secs(5),
    body_within: Duration::from_secs(5),
    shares: Shares {
        at_once: 64,
        each_peer: 16,
        kept_for_here: 0,
    },
    let_go: Duration::from_secs(2),
    lives: Some(Duration::from_secs(60)),
};

/// How long one request may take, from its headers to its answer.
const REQUEST_WITHIN: Duration = Duration::from_secs(30);

/// How many threads answer.
const THREADS: usize = 2;

/// How many threads what may not wait on a thread that answers is carried out on.
const BLOCKING: usize = 4;

/// How long a look at whether something listens may take.
const LOOKED_WITHIN: Duration = Duration::from_secs(1);

/// How long what answers is given to present its certificate.
const PRESENTED_WITHIN: Duration = Duration::from_secs(5);

/// How long a stop waits for the port to be closed.
const CLOSED_WITHIN: Duration = Duration::from_secs(2);

/// This machine's own sockets.
pub(crate) struct Sockets;

/// The listener answering, which has closed its port once this is dropped.
struct Listening {
    /// Tells what answers to stop.
    stop: watch::Sender<bool>,
    /// Ends once the port is closed.
    closed: Mutex<Receiver<()>>,
}

impl Listened for Listening {}

impl Drop for Listening {
    fn drop(&mut self) {
        let _ = self.stop.send(true);
        let closed = self.closed.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = closed.recv_timeout(CLOSED_WITHIN);
    }
}

/// The socket accepted from, saying it is closed by letting go of its sender after it.
struct Accepted {
    /// The socket.
    listener: TcpListener,
    /// Let go of once the socket is.
    _closed: Sender<()>,
}

#[async_trait]
impl Accepting for Accepted {
    async fn accept(&self) -> std::io::Result<(TcpStream, SocketAddr)> {
        TcpListener::accept(&self.listener).await
    }
}

/// Why `at` could not be listened on, as the operating system answered.
///
/// Windows answers for a port it keeps for itself, and for one a program took for itself
/// alone, as something this run may not do rather than as a port in use.
fn untaken(at: SocketAddr, why: &std::io::Error) -> Untaken {
    match why.kind() {
        std::io::ErrorKind::AddrInUse | std::io::ErrorKind::PermissionDenied => Untaken::Held(at),
        std::io::ErrorKind::AddrNotAvailable => Untaken::Elsewhere(at),
        _ => Untaken::Refused {
            at,
            why: why.to_string(),
        },
    }
}

/// `at`, listened on.
fn bound(at: SocketAddr) -> Result<std::net::TcpListener, Untaken> {
    std::net::TcpListener::bind(at)
        .and_then(|listener| listener.set_nonblocking(true).map(|()| listener))
        .map_err(|why| untaken(at, &why))
}

/// A runtime of its own, and `listener` as it accepts there.
fn begun(listener: std::net::TcpListener) -> std::io::Result<(Runtime, TcpListener)> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(THREADS)
        .max_blocking_threads(BLOCKING)
        .enable_all()
        .build()?;
    let entered = runtime.enter();
    let listener = TcpListener::from_std(listener);
    drop(entered);
    Ok((runtime, listener?))
}

/// What answers on `listener` for `ctx`'s stack, presenting `certificate`, in threads of its
/// own until what this answers is dropped.
async fn answered(
    ctx: &Ctx,
    listener: std::net::TcpListener,
    at: SocketAddr,
    certificate: &Kept,
) -> Result<Listening, Untaken> {
    let refused = |why: std::io::Error| untaken(at, &why);
    let presenting = encrypted::presenting(certificate)
        .map_err(|problem| refused(std::io::Error::other(problem.with_why())))?;
    let surface = lemonfiber_api::listener::routes(ctx, REQUEST_WITHIN);
    let (stop, stopped) = watch::channel(false);
    let (closing, closed) = channel();
    let (standing, stands) = oneshot::channel();
    let answers = move || {
        let begun = begun(listener);
        let _ = standing.send(begun.as_ref().map(|_| ()).map_err(ToString::to_string));
        if let Ok((runtime, listener)) = begun {
            let accepted = Accepted {
                listener,
                _closed: closing,
            };
            runtime.block_on(answering(
                Box::new(accepted),
                surface,
                stopped,
                LIMITS,
                Some(presenting.acceptor),
            ));
            runtime.shutdown_timeout(LIMITS.let_go);
        }
    };
    std::thread::Builder::new()
        .name("stack-listener".to_owned())
        .spawn(answers)
        .map_err(refused)?;
    stands
        .await
        .map_err(std::io::Error::other)
        .and_then(|begun| begun.map_err(std::io::Error::other))
        .map_err(refused)?;
    Ok(Listening {
        stop,
        closed: Mutex::new(closed),
    })
}

/// Whether nothing listens at `at` and this machine could: asked as a client first, since a
/// program listening on every address would not keep this one from being taken.
async fn untaken_yet(at: SocketAddr) -> Result<(), Untaken> {
    let answers = tokio::time::timeout(LOOKED_WITHIN, TcpStream::connect(at)).await;
    if matches!(answers, Ok(Ok(_))) {
        return Err(Untaken::Held(at));
    }
    bound(at).map(drop)
}

/// Whether what answers at `base` presents the certificate whose SHA-256 is `pin`.
async fn presented(base: &str, pin: &str) -> bool {
    match Https::parse(base) {
        Some(base) => lemonfiber_pinned::presents(&base, pin, PRESENTED_WITHIN).await,
        None => false,
    }
}

#[async_trait]
impl Listens for Sockets {
    fn serves(&self) -> bool {
        true
    }

    async fn free(&self, at: SocketAddr) -> Result<(), Untaken> {
        untaken_yet(at).await
    }

    async fn opened(
        &self,
        ctx: &Ctx,
        at: SocketAddr,
        certificate: &Kept,
    ) -> Result<Box<dyn Listened>, Untaken> {
        let listener = bound(at)?;
        let answering = answered(ctx, listener, at, certificate).await?;
        Ok(Box::new(answering))
    }

    async fn presents(&self, at: SocketAddr, pin: &str) -> bool {
        presented(&format!("https://{at}"), pin).await
    }
}

#[cfg(test)]
mod tests;
