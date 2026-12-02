//! An engine at an `ssh://` endpoint, reached through the system `ssh` running `docker system dial-stdio`.

use std::future::{ready, Ready};
use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use bollard::{BollardRequest, Docker};
use hyper::Uri;
use hyper_util::client::legacy::connect::{Connected, Connection};
use hyper_util::client::legacy::Client;
use hyper_util::rt::{TokioExecutor, TokioIo, TokioTimer};

use lemonfiber_ports::docker::{Destination, Failure};
use lemonfiber_ports::process::Failure as Unstarted;

use crate::process::{bridged, Bridged};

/// The program an `ssh://` endpoint is reached through, found on `PATH`.
pub(super) const PROGRAM: &str = "ssh";

/// What `ssh` is told before the destination: no terminal, and never a prompt.
const OPTIONS: [&str; 3] = ["-T", "-o", "BatchMode=yes"];

/// The command run on the remote host, the one the Docker command line sends.
const REMOTE: [&str; 3] = ["docker", "system", "dial-stdio"];

/// The address requests are written to; the bridged stream is the only place they go.
const DIALLED: &str = "http://dial-stdio";

/// How long an idle connection, and the `ssh` behind it, is kept for the next request.
const IDLE_FOR: Duration = Duration::from_secs(30);

/// How many idle connections, each an `ssh` holding a session, are kept at once.
const IDLE_AT_MOST: usize = 2;

/// The arguments `ssh` is run with for this destination, each one apart.
pub(super) fn argv(program: &str, destination: &Destination) -> Vec<String> {
    let mut argv = vec![program.to_owned()];
    argv.extend(OPTIONS.map(str::to_owned));
    if let Some(user) = &destination.user {
        argv.extend(["-l".to_owned(), user.clone()]);
    }
    if let Some(port) = destination.port {
        argv.extend(["-p".to_owned(), port.to_string()]);
    }
    argv.extend(["--".to_owned(), destination.host.clone()]);
    argv.extend(REMOTE.map(str::to_owned));
    argv
}

/// A client whose every connection is a new `ssh` bridged to the remote engine.
pub(super) fn connected(
    program: &str,
    destination: &Destination,
    timeout: u64,
) -> Result<Docker, bollard::errors::Error> {
    let client = Client::builder(TokioExecutor::new())
        .pool_timer(TokioTimer::new())
        .pool_idle_timeout(IDLE_FOR)
        .pool_max_idle_per_host(IDLE_AT_MOST)
        .build(Dialler {
            argv: argv(program, destination).into(),
        });
    Docker::connect_with_custom_transport(
        move |request: BollardRequest| {
            let client = client.clone();
            async move {
                client
                    .request(request)
                    .await
                    .map_err(bollard::errors::Error::from)
            }
        },
        Some(DIALLED),
        timeout,
        bollard::API_DEFAULT_VERSION,
    )
}

/// The refusal for a client whose program was not on this machine, where that is what the error says.
pub(super) fn missing(error: &bollard::errors::Error) -> Option<Failure> {
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(under) = cause {
        let unstarted = under
            .downcast_ref::<io::Error>()
            .and_then(io::Error::get_ref)
            .and_then(<dyn std::error::Error + Send + Sync>::downcast_ref::<Unstarted>);
        if let Some(Unstarted::NotFound { program }) = unstarted {
            return Some(Failure::NoClient {
                program: program.clone(),
            });
        }
        cause = under.source();
    }
    None
}

#[derive(Clone)]
struct Dialler {
    argv: Arc<[String]>,
}

impl tower_service::Service<Uri> for Dialler {
    type Response = Dialled;
    type Error = io::Error;
    type Future = Ready<Result<Dialled, io::Error>>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<Result<(), io::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, _dialled: Uri) -> Self::Future {
        ready(
            bridged(&self.argv)
                .map(|stream| Dialled(TokioIo::new(stream)))
                .map_err(unstarted),
        )
    }
}

fn unstarted(failure: Unstarted) -> io::Error {
    let kind = match failure {
        Unstarted::NotFound { .. } => io::ErrorKind::NotFound,
        Unstarted::Unusable { .. } => io::ErrorKind::Other,
    };
    io::Error::new(kind, failure)
}

struct Dialled(TokioIo<Bridged>);

impl Connection for Dialled {
    fn connected(&self) -> Connected {
        Connected::new()
    }
}

impl hyper::rt::Read for Dialled {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buf: hyper::rt::ReadBufCursor<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_read(context, buf)
    }
}

impl hyper::rt::Write for Dialled {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().0).poll_write(context, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_flush(context)
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().0).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests;
