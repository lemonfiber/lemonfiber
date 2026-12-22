//! What lemonfiber answers itself while it serves: a stand-in on the one address the
//! containers it serves reach this machine by, answering what it was given, as each host
//! sharing its port by the name it is asked by where it names them, and refusing
//! everything else.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;

use bollard::Docker;
use futures_util::{Stream, StreamExt as _};
use tokio::io::{
    AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _, BufReader,
};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tokio_rustls::TlsAcceptor;

use lemonfiber_ports::program::Unran;
use lemonfiber_ports::serving::{Answering, Asked, Body, Host, Hosts, Said, StandIn, Tls};

use super::program::refused;
use super::Daemon;

/// The most of a request read before it is answered.
const MOST: u64 = 8192;

/// The network whose gateway the engine resolves `host-gateway` to.
const BRIDGE: &str = "bridge";

/// What each engine that forwards `host-gateway` to this machine's own loopback interface
/// names itself.
const LOOPBACK_ENGINES: [&str; 2] = ["Docker Desktop", "OrbStack"];

/// What a stand-in answers anything it was not given.
const REFUSED: &str = r#"{"status":false,"error":"not answered here"}"#;

/// The status a stand-in answers anything it was not given with.
const UNANSWERED: u16 = 404;

/// The header naming what a body is, which an answer carries as JSON where the stand-in
/// names none itself.
const CONTENT_TYPE: &str = "Content-Type";

/// What opens a value a body takes from what the stand-in heard.
const HEARD: &str = "{query:";

/// The header naming the host a request over plain HTTP asks for.
const HOST: &str = "host";

/// The header naming what a request takes in answer.
const ACCEPT: &str = "accept";

/// The most requests a stand-in keeps of what it was asked, the oldest let go first.
const KEPT: usize = 256;

/// Each request a stand-in was asked, oldest first, as many of the last as [`KEPT`].
type Kept = std::sync::Mutex<VecDeque<Asked>>;

/// The value each query parameter held the last time a request to one host carried it.
type Heard = BTreeMap<String, String>;

/// What each host a stand-in answers heard, by the name it answers as, lowercased, or by
/// none where it answers one host whatever name it is asked by.
type HeardBy = BTreeMap<Option<String>, Heard>;

/// Each connection a stand-in is asked on, as it is taken.
type Accepted = Pin<Box<dyn Stream<Item = std::io::Result<TcpStream>> + Send>>;

/// The task answering a stand-in, stopped when it is dropped, the port it answers on and
/// what it was asked.
struct Answered {
    /// The task.
    task: tokio::task::JoinHandle<()>,
    /// The port.
    port: u16,
    /// What it was asked.
    kept: Arc<Kept>,
}

impl Answering for Answered {
    fn port(&self) -> u16 {
        self.port
    }

    fn asked(&self) -> Vec<Asked> {
        self.kept
            .lock()
            .map(|kept| kept.iter().cloned().collect())
            .unwrap_or_default()
    }
}

impl Drop for Answered {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Answer `stand_in` at the address the engine's containers reach this machine by.
pub(super) async fn stood_in(
    daemon: &Daemon,
    stand_in: &StandIn,
) -> Result<Box<dyn Answering>, Unran> {
    let docker = daemon
        .client()
        .await
        .map_err(|failure| Unran::Unreachable {
            reason: failure.to_string(),
        })?;
    let acceptor = stand_in.tls.as_ref().map(accepting).transpose()?;
    let at = SocketAddr::new(gateway(docker).await?, stand_in.port);
    let untaken = |error: std::io::Error| Unran::Refused {
        reason: format!("{at} could not be taken to answer on: {error}"),
    };
    let listener = TcpListener::bind(at).await.map_err(untaken)?;
    let port = listener.local_addr().map_err(untaken)?.port();
    let accepted = futures_util::stream::unfold(listener, |listener| async move {
        let taken = listener.accept().await.map(|(stream, _)| stream);
        Some((taken, listener))
    });
    let kept = Arc::new(Kept::default());
    Ok(Box::new(Answered {
        task: tokio::spawn(answering(
            Box::pin(accepted),
            Arc::new(stand_in.clone()),
            acceptor,
            Arc::clone(&kept),
        )),
        port,
        kept,
    }))
}

/// What takes a connection over TLS with `tls`.
fn accepting(tls: &Tls) -> Result<TlsAcceptor, Unran> {
    crate::tls::serving(tls.certificate.clone(), tls.key.clone())
        .map(|config| TlsAcceptor::from(Arc::new(config)))
        .map_err(|error| Unran::Refused {
            reason: format!("the certificate it answers over TLS with would not serve: {error}"),
        })
}

/// Answer each connection `accepted` yields as `stand_in` says, over TLS where `acceptor`
/// is given, pausing after one that could not be taken, each request it is asked kept in
/// `kept`.
async fn answering(
    mut accepted: Accepted,
    stand_in: Arc<StandIn>,
    acceptor: Option<TlsAcceptor>,
    kept: Arc<Kept>,
) {
    let heard = Arc::new(Mutex::new(HeardBy::new()));
    while let Some(taken) = accepted.next().await {
        match taken {
            Ok(stream) => {
                let stand_in = Arc::clone(&stand_in);
                let heard = Arc::clone(&heard);
                let kept = Arc::clone(&kept);
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let hearing = (&*heard, &*kept);
                    match acceptor {
                        Some(acceptor) => {
                            if let Ok(stream) = acceptor.accept(stream).await {
                                let opened = stream.get_ref().1.server_name().map(str::to_owned);
                                answered(stream, &stand_in, |_| opened, hearing).await;
                            }
                        }
                        None => answered(stream, &stand_in, std::convert::identity, hearing).await,
                    }
                });
            }
            Err(_) => tokio::time::sleep(crate::AFTER_A_FAILED_ACCEPT).await,
        }
    }
}

/// Where the engine resolves `host-gateway` to on this machine: its loopback interface
/// under an engine that forwards `host-gateway` there, and the default bridge network's
/// gateway otherwise.
async fn gateway(docker: &Docker) -> Result<IpAddr, Unran> {
    let info = docker.info().await.map_err(|error| refused(&error))?;
    if info.operating_system.as_deref().is_some_and(|system| {
        LOOPBACK_ENGINES
            .iter()
            .any(|engine| system.contains(engine))
    }) {
        return Ok(IpAddr::V4(Ipv4Addr::LOCALHOST));
    }
    let bridge = docker
        .inspect_network(BRIDGE, None)
        .await
        .map_err(|error| refused(&error))?;
    bridge
        .ipam
        .and_then(|ipam| ipam.config)
        .into_iter()
        .flatten()
        .find_map(|config| config.gateway.and_then(|gateway| gateway.parse().ok()))
        .ok_or_else(|| Unran::Refused {
            reason: "the engine's bridge network names no gateway to answer on".to_owned(),
        })
}

/// Read one request from `stream`, its headers to their end, and answer it as the host of
/// `stand_in` it asks for says, closing after: the host `naming` makes of the request's
/// `Host` header, which over TLS is the name the connection was opened for. What cannot be
/// read is answered as far as it was read, a question for a host the stand-in does not
/// answer is closed unanswered, and a connection that cannot be written to is left. Each
/// request is kept in what `hearing` keeps, with what it was answered.
async fn answered<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    stand_in: &StandIn,
    naming: impl FnOnce(Option<String>) -> Option<String>,
    (heard, kept): (&Mutex<HeardBy>, &Kept),
) {
    let mut reading = BufReader::new((&mut stream).take(MOST));
    let mut first = Vec::new();
    let mut header = Vec::new();
    let mut named = None;
    let mut accept = None;
    let _ = reading.read_until(b'\n', &mut first).await;
    while reading
        .read_until(b'\n', &mut header)
        .await
        .is_ok_and(|read| read > 0)
        && !header.trim_ascii().is_empty()
    {
        named = named.or_else(|| host_of(&header));
        accept = accept.or_else(|| valued(&header, ACCEPT));
        header.clear();
    }
    let name = naming(named);
    let first = String::from_utf8_lossy(&first);
    let mut asked = first.split(' ');
    let method = asked.next().unwrap_or_default();
    let target = asked.next().unwrap_or_default();
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let hearing = |status| Asked {
        host: name.clone(),
        method: method.to_owned(),
        path: path.to_owned(),
        query: query.to_owned(),
        accept: accept.clone(),
        status,
    };
    let Some(host) = stand_in.answering(name.as_deref()) else {
        keep(kept, hearing(None));
        let _ = stream.shutdown().await;
        return;
    };
    keep(
        kept,
        hearing(Some(
            answer(host, method, path, query).map_or(UNANSWERED, |said| said.status),
        )),
    );
    let by = match &stand_in.hosts {
        Hosts::Any(_) => None,
        Hosts::Named(_) => name.map(|name| name.to_ascii_lowercase()),
    };
    let response = {
        let mut heard = heard.lock().await;
        let heard = heard.entry(by).or_default();
        heard.extend(pairs(query).map(|(name, value)| (name.to_owned(), value.to_owned())));
        response(host, method, path, query, heard)
    };
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;
}

/// `asked` kept in `kept`, the oldest let go where it already holds [`KEPT`].
fn keep(kept: &Kept, asked: Asked) {
    let mut kept = kept
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if kept.len() >= KEPT {
        kept.pop_front();
    }
    kept.push_back(asked);
}

/// What a request's header line `line` holds, trimmed, where it is the header `named`.
fn valued(line: &[u8], named: &str) -> Option<String> {
    let line = String::from_utf8_lossy(line);
    let (name, value) = line.split_once(':')?;
    name.trim()
        .eq_ignore_ascii_case(named)
        .then(|| value.trim().to_owned())
}

/// The host a request's header line `line` asks for, without its port, where it is the
/// `Host` header.
fn host_of(line: &[u8]) -> Option<String> {
    let value = valued(line, HOST)?;
    let value = value.as_str();
    let host = value
        .rsplit_once(':')
        .filter(|(_, port)| !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(value, |(host, _)| host);
    Some(host.to_owned())
}

/// The whole answer `host` gives `method` at `path` asked with `query`, its headers and
/// body included, each value a body takes from `heard` filled in.
fn response(host: &Host, method: &str, path: &str, query: &str, heard: &Heard) -> String {
    let said = answer(host, method, path, query);
    let status = said.map_or(UNANSWERED, |said| said.status);
    let body = said.map_or(Some(Body::Json(REFUSED.to_owned())), |said| {
        said.body.clone()
    });
    let json = matches!(body, Some(Body::Json(_)));
    let body = body.map(|body| match body {
        Body::Json(text) => filled(&text, heard),
        Body::Text(text) => text,
    });
    let mut response = format!("HTTP/1.1 {status} \r\n");
    for (name, value) in &host.headers {
        let _ = write!(response, "{name}: {value}\r\n");
    }
    if let Some(body) = &body {
        if json
            && !host
                .headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case(CONTENT_TYPE))
        {
            let _ = write!(response, "{CONTENT_TYPE}: application/json\r\n");
        }
        let _ = write!(response, "Content-Length: {}\r\n", body.len());
    }
    response.push_str("Connection: close\r\n\r\n");
    response.push_str(&body.unwrap_or_default());
    response
}

/// Each query parameter in `query` that has a value, as its name and that value.
fn pairs(query: &str) -> impl Iterator<Item = (&str, &str)> {
    query.split('&').filter_map(|pair| pair.split_once('='))
}

/// `body` with each `{query:<name>}` in it the value `heard` holds for `<name>`, written as
/// JSON string content, and nothing where it holds none.
fn filled(body: &str, heard: &Heard) -> String {
    let mut written = String::new();
    let mut rest = body;
    while let Some((before, after)) = rest.split_once(HEARD) {
        written.push_str(before);
        let Some((name, tail)) = after.split_once('}') else {
            written.push_str(HEARD);
            rest = after;
            break;
        };
        let value = heard.get(name).map(String::as_str).unwrap_or_default();
        let quoted = serde_json::Value::from(value).to_string();
        let content = quoted
            .strip_prefix('"')
            .and_then(|open| open.strip_suffix('"'));
        written.push_str(content.unwrap_or_default());
        rest = tail;
    }
    written.push_str(rest);
    written
}

/// What `host` answers `method` at `path` asked with `query` with, where it answers it.
fn answer<'a>(host: &'a Host, method: &str, path: &str, query: &str) -> Option<&'a Said> {
    let held = |name: &str, value: &str| pairs(query).any(|pair| pair == (name, value));
    host.answers.iter().find(|said| {
        said.method == method
            && said.path.eq_ignore_ascii_case(path)
            && said
                .query
                .as_ref()
                .is_none_or(|(name, value)| held(name, value))
    })
}

#[cfg(test)]
mod tests;
