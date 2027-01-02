//! An engine of our own, answering only what the adapter asks.
//!
//! Deliberately not a general Docker implementation: it serves the handful of routes
//! this adapter uses and 404s the rest, because a fake that grew to cover the whole
//! API would need tests of its own.
//!
//! A module of its own rather than one inside the file that first needed it: the
//! listing, streaming and exec tests all drive it, and two engines meant to answer the
//! same way are two engines that eventually do not.

#![cfg(unix)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot::{Receiver, Sender, channel};
use tokio::task::JoinHandle;

/// What the engine says when a route is asked for.
#[derive(Debug, Clone)]
pub enum Reply {
    /// A complete body, under a status code.
    Body(u16, String),
    /// Docker's multiplexed stream framing, as logs arrive in.
    Multiplexed(Vec<(u8, String)>),
    /// The same framing, behind the protocol upgrade `exec` performs.
    Upgraded(Vec<(u8, String)>),
    /// An upgrade whose one frame promises more than it delivers.
    ///
    /// What a stream cut mid-chunk looks like from the reading end: a header
    /// saying how much is coming, and then the connection ending before it does.
    /// A real one comes from a container that died or a tunnel that dropped, and
    /// the reading end cannot tell those apart from this.
    Cut(u8, String),
    /// Docker's framing, chunked, and then the connection held open with nothing
    /// more to say — a followed container that has gone quiet.
    ///
    /// Held until the client hangs up, which is recorded among the routes asked for
    /// as [`HUNG_UP`] so a test can see whether the reading end ever let go.
    Quiet(Vec<(u8, String)>),
    /// A chunked answer that never sends a chunk, held until the client hangs up: a
    /// wait on a container that does not end.
    Held,
    /// No answer at all, the connection held until the client hangs up: an engine that
    /// took a request and stopped.
    Silent,
    /// A body promising twice what it sends before the connection ends: an archive cut
    /// off half way.
    Short(String),
}

/// What a held connection records once the client has hung up on it.
pub const HUNG_UP: &str = "hung up";

/// The API version this engine claims, which is deliberately not the one
/// the adapter was compiled against — so a test can prove the two were
/// reconciled rather than assumed.
pub const CLAIMED_VERSION: &str = "1.44";

/// The head of an upgraded response, which has no length: the body is whatever
/// arrives until the connection closes, which is the point of upgrading.
fn upgraded() -> &'static str {
    "HTTP/1.1 101 UPGRADED\r\nContent-Type: \
     application/vnd.docker.multiplexed-stream\r\n\
     Connection: Upgrade\r\nUpgrade: tcp\r\n\r\n"
}

/// One multiplexed frame: stream number, length, payload.
fn frame(stream: u8, text: &str) -> Vec<u8> {
    let length = u32::try_from(text.len()).unwrap_or_default();
    let mut out = vec![stream, 0, 0, 0];
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out
}

/// Everything a reply puts on the wire, headers included.
fn rendered(reply: &Reply) -> Vec<u8> {
    match reply {
        Reply::Body(status, body) => {
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let mut out = head.into_bytes();
            out.extend_from_slice(body.as_bytes());
            out
        }
        Reply::Multiplexed(frames) => {
            let body: Vec<u8> = frames
                .iter()
                .flat_map(|(stream, text)| frame(*stream, text))
                .collect();
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/vnd.docker.multiplexed-stream\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let mut out = head.into_bytes();
            out.extend_from_slice(&body);
            out
        }
        // An upgraded response has no length: the body is whatever arrives
        // until the connection closes, which is the point of upgrading.
        Reply::Upgraded(frames) => {
            let mut out = upgraded().as_bytes().to_vec();
            for (stream, text) in frames {
                out.extend_from_slice(&frame(*stream, text));
            }
            out
        }
        Reply::Quiet(frames) => {
            let body: Vec<u8> = frames
                .iter()
                .flat_map(|(stream, text)| frame(*stream, text))
                .collect();
            let mut out = b"HTTP/1.1 200 OK\r\nContent-Type: \
                application/vnd.docker.multiplexed-stream\r\n\
                Transfer-Encoding: chunked\r\n\r\n"
                .to_vec();
            out.extend_from_slice(format!("{:x}\r\n", body.len()).as_bytes());
            out.extend_from_slice(&body);
            out.extend_from_slice(b"\r\n");
            out
        }
        Reply::Short(body) => {
            let head = format!(
                "HTTP/1.1 200 X\r\nContent-Type: application/x-tar\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n",
                body.len().saturating_mul(2)
            );
            let mut out = head.into_bytes();
            out.extend_from_slice(body.as_bytes());
            out
        }
        Reply::Silent => Vec::new(),
        Reply::Held => b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n\
            Transfer-Encoding: chunked\r\n\r\n"
            .to_vec(),
        Reply::Cut(stream, text) => {
            let mut out = upgraded().as_bytes().to_vec();
            // A header for twice what follows. The reading end waits for the
            // rest, the connection ends, and the chunk never completes.
            let promised = u32::try_from(text.len().saturating_mul(2)).unwrap_or_default();
            out.push(*stream);
            out.extend_from_slice(&[0, 0, 0]);
            out.extend_from_slice(&promised.to_be_bytes());
            out.extend_from_slice(text.as_bytes());
            out
        }
    }
}

/// Read one request, far enough to know what was asked for: its method and its path.
///
/// Bodies are read and discarded rather than ignored: a server that answers
/// before the client has finished sending leaves the client writing into a
/// closed socket, which surfaces as a transport error in a test that was
/// about something else entirely.
async fn request(socket: &mut UnixStream) -> Option<(String, String, Vec<u8>)> {
    let mut received = Vec::new();
    let mut byte = [0_u8; 1];
    while !received.ends_with(b"\r\n\r\n") && socket.read(&mut byte).await.ok()? != 0 {
        received.push(byte[0]);
    }

    // Matched without regard to case, because header names are
    // case-insensitive and the client that will actually call this sends
    // them in lower case. Matching the spelling in the specification
    // instead is a body silently never read.
    let head = String::from_utf8_lossy(&received).into_owned();
    let length: usize = head
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse().ok())
        .unwrap_or_default();
    let mut body = vec![0_u8; length];
    socket.read_exact(&mut body).await.ok()?;
    if head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked")
    {
        while let Some(piece) = chunk(socket).await {
            body.extend(piece);
        }
    }

    let mut said = head.lines().next()?.split_whitespace();
    let method = said.next()?.to_owned();
    let path = said.next()?.to_owned();
    Some((method, path, body))
}

/// The next piece of a body sent in pieces, or nothing once it ends or breaks off.
async fn chunk(socket: &mut UnixStream) -> Option<Vec<u8>> {
    let mut size = Vec::new();
    while !size.ends_with(b"\r\n") {
        size.push(socket.read_u8().await.ok()?);
    }
    let size = usize::from_str_radix(String::from_utf8_lossy(&size).trim(), 16).ok()?;
    let mut piece = vec![0_u8; size + 2];
    socket.read_exact(&mut piece).await.ok()?;
    piece.truncate(size);
    (size > 0).then_some(piece)
}

/// `path` without the API version this engine claims, which the client asks every path
/// under, so a route and an assertion name the path beneath it.
fn unversioned(path: &str) -> String {
    let at = format!("/v{CLAIMED_VERSION}/");
    match path.strip_prefix(at.as_str()) {
        Some(rest) => format!("/{rest}"),
        None => path.to_owned(),
    }
}

/// An engine listening on a socket of its own.
pub struct Engine {
    /// Where it is listening.
    pub socket: PathBuf,
    asked: UnboundedReceiver<String>,
    sent: UnboundedReceiver<Vec<u8>>,
    stopping: Option<Sender<()>>,
    serving: Option<JoinHandle<()>>,
}

impl Engine {
    /// Every route this engine was asked for, in order, without the API version it was asked at.
    pub fn asked_for(&mut self) -> Vec<String> {
        self.asked_as_sent()
            .iter()
            .map(|path| unversioned(path))
            .collect()
    }

    /// Every path this engine was asked for, in order, as it arrived.
    pub fn asked_as_sent(&mut self) -> Vec<String> {
        let mut seen = Vec::new();
        while let Ok(path) = self.asked.try_recv() {
            seen.push(path);
        }
        seen
    }

    /// Every body this engine was sent that was not empty, in order.
    pub fn sent(&mut self) -> Vec<Vec<u8>> {
        let mut seen = Vec::new();
        while let Ok(body) = self.sent.try_recv() {
            seen.push(body);
        }
        seen
    }

    /// Stop answering, and wait until it has actually stopped.
    ///
    /// Tests end by calling this rather than by walking away, so a socket
    /// is never still being served while the next test binds its own.
    pub async fn stop(mut self) {
        if let Some(stopping) = self.stopping.take() {
            let _ = stopping.send(());
        }
        if let Some(serving) = self.serving.take() {
            let _ = serving.await;
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.socket);
    }
}

/// Start an engine answering `routes`, each matched as a substring of the path, or of the
/// method and the path with a space between them where a route names a method.
///
/// The version route is always present, because the adapter settles the API
/// version before it asks anything else and every test would otherwise have
/// to declare that route itself.
///
/// Each engine has a socket no other in the process has, whatever `name` it is given.
pub fn engine(name: &str, routes: Vec<(&'static str, Reply)>) -> Engine {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    // Not the platform's temporary directory: a Unix socket path is capped
    // near a hundred characters, and macOS puts per-user temporaries deep
    // enough to exceed it.
    let socket = PathBuf::from(format!(
        "/tmp/lf-{}-{}-{name}.sock",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_file(&socket);

    let version = format!(r#"{{"ApiVersion":"{CLAIMED_VERSION}","Version":"29.4.0"}}"#);
    let mut table: Vec<(String, Reply)> = vec![("/version".to_owned(), Reply::Body(200, version))];
    table.extend(
        routes
            .into_iter()
            .map(|(path, reply)| (path.to_owned(), reply)),
    );

    let (asked, receiver) = unbounded_channel();
    let (sending, sent) = unbounded_channel();
    let (stopping, stopped) = channel();
    let serving = UnixListener::bind(&socket)
        .ok()
        .map(|listener| tokio::spawn(answer(listener, table, (asked, sending), stopped)));

    Engine {
        socket,
        asked: receiver,
        sent,
        stopping: Some(stopping),
        serving,
    }
}

/// Answer requests until asked to stop.
async fn answer(
    listener: UnixListener,
    table: Vec<(String, Reply)>,
    (asked, sending): (UnboundedSender<String>, UnboundedSender<Vec<u8>>),
    mut stopped: Receiver<()>,
) {
    loop {
        tokio::select! {
            Ok((mut socket, _)) = listener.accept() => {
                let table = table.clone();
                let asked = asked.clone();
                let sending = sending.clone();
                tokio::spawn(async move {
                    if let Some((method, path, body)) = request(&mut socket).await {
                        if !body.is_empty() {
                            let _ = sending.send(body);
                        }
                        let _ = asked.send(path.clone());
                        let line = format!("{method} {}", unversioned(&path));

                        let found = table
                            .iter()
                            .find(|(route, _)| line.contains(route.as_str()))
                            .map(|(_, reply)| reply.clone());
                        let reply = found.unwrap_or(Reply::Body(
                            404,
                            r#"{"message":"no such route in this engine"}"#.to_owned(),
                        ));

                        let _ = socket.write_all(&rendered(&reply)).await;
                        let _ = socket.flush().await;
                        if matches!(reply, Reply::Quiet(_) | Reply::Held | Reply::Silent) {
                            let mut rest = [0_u8; 64];
                            while socket.read(&mut rest).await.is_ok_and(|read| read > 0) {}
                            let _ = asked.send(HUNG_UP.to_owned());
                        }
                        let _ = socket.shutdown().await;
                    }
                });
            }
            _ = &mut stopped => break,
        }
    }
}
