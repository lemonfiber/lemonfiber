//! Both ends on loopback, before a server that says back what it is sent.

use std::error::Error;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lemonfiber_pinned::sha256;
use lemonfiber_ports::resolve::Resolver;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::TlsAcceptor;

use crate::calling::Far;
use crate::code::Code;
use crate::kept::Keeping;
use crate::meeting::known::{Met, Offered};
use crate::meeting::Meeting;
use crate::wire::Runs;
use crate::Saying;

/// How a test ends.
pub(crate) type Tested = Result<(), Box<dyn Error>>;

/// The secret in the first command.
pub(crate) const ONCE: &str = "0123456789abcdef0123456789abcdef";

/// Until when that works.
pub(crate) const UNTIL: u64 = 1_000;

/// Lines in the order they were said.
#[derive(Clone, Default)]
pub(crate) struct Said(Arc<Mutex<Vec<String>>>);

impl Said {
    pub(crate) fn saying(&self) -> Saying {
        let said = self.clone();
        Arc::new(move |line| said.lines().push(line.to_owned()))
    }

    pub(crate) fn lines(&self) -> std::sync::MutexGuard<'_, Vec<String>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A name server knowing no name.
pub(crate) struct Nobody;

#[async_trait::async_trait]
impl Resolver for Nobody {
    async fn addresses(&self, host: &str, _port: u16) -> Result<Vec<IpAddr>, String> {
        Err(format!("{host} is not known"))
    }
}

/// A directory of a test's own, gone with it.
pub(crate) struct Directory(pub(crate) PathBuf);

impl Directory {
    pub(crate) fn new() -> std::io::Result<Self> {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let made = MADE.fetch_add(1, Ordering::SeqCst);
        let at = std::env::temp_dir().join(format!("lemonfiber-far-{}-{made}", std::process::id()));
        std::fs::create_dir_all(&at)?;
        Ok(Self(at))
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What is offered with the secret `once`.
pub(crate) fn offered(once: &str) -> Offered {
    Offered {
        secret: sha256(once.as_bytes()),
        until: UNTIL,
        settled: false,
        wanted: true,
    }
}

/// The stack's end on loopback.
pub(crate) struct Stack {
    pub(crate) directory: Directory,
    pub(crate) called: SocketAddr,
    pub(crate) asked: SocketAddr,
    pub(crate) certificate: String,
    pub(crate) now: Arc<AtomicU64>,
}

impl Stack {
    /// One that offers the first command.
    pub(crate) async fn new() -> Result<Self, Box<dyn Error>> {
        let directory = Directory::new()?;
        let now = Arc::new(AtomicU64::new(1));
        let told = Arc::clone(&now);
        let files = (directory.0.join("offered"), directory.0.join("met"));
        std::fs::write(&files.0, serde_json::to_vec(&offered(ONCE))?)?;
        let meeting = Meeting::new(
            files,
            Arc::new(move || told.load(Ordering::SeqCst)),
            Said::default().saying(),
        )?;
        let made = rcgen::generate_simple_self_signed(vec!["stack".to_owned()])?;
        let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let config = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(vec![made.cert.der().clone()], PrivateKeyDer::from(key))?;
        let (calls, asks) = (listening().await?, listening().await?);
        let (called, asked) = (calls.local_addr()?, asks.local_addr()?);
        tokio::spawn(Arc::clone(&meeting).called(calls, TlsAcceptor::from(Arc::new(config))));
        tokio::spawn(meeting.asked(asks));
        Ok(Self {
            directory,
            called,
            asked,
            certificate: sha256(made.cert.der()),
            now,
        })
    }

    /// Offer `offered` from now on.
    pub(crate) fn offers(&self, offered: &Offered) -> Result<(), Box<dyn Error>> {
        Ok(std::fs::write(
            self.directory.0.join("offered"),
            serde_json::to_vec(offered)?,
        )?)
    }

    /// What it met.
    pub(crate) fn met(&self) -> Met {
        std::fs::read(self.directory.0.join("met"))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    /// The command with the secret `once` for the server at `server`.
    pub(crate) fn code(&self, server: SocketAddr, once: &str) -> Code {
        Code {
            stack: self.called.to_string(),
            certificate: self.certificate.clone(),
            server: server.to_string(),
            secret: once.to_owned(),
        }
    }

    /// What the server answers `sent` with through both ends; nothing where the connection
    /// ends without.
    pub(crate) async fn asked(&self, sent: &str) -> std::io::Result<String> {
        let mut stream = TcpStream::connect(self.asked).await?;
        stream.write_all(sent.as_bytes()).await?;
        stream.shutdown().await?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await?;
        Ok(answer)
    }
}

/// A far end calling, and what it said.
pub(crate) struct Calling {
    pub(crate) said: Said,
    pub(crate) ended: tokio::task::JoinHandle<()>,
}

impl Calling {
    /// One started with `code`, keeping what it keeps in `directory`.
    pub(crate) fn with(code: &Code, directory: &Path) -> Result<Self, Box<dyn Error>> {
        let keeping = Keeping::within(directory);
        let joined = keeping.join(code, &lemonfiber_random::Os)?;
        let said = Said::default();
        let far = Far::new(
            (keeping, joined),
            ("0.20.0", Runs::SignedIn),
            Arc::new(Nobody),
            said.saying(),
        )?;
        Ok(Self {
            said,
            ended: tokio::spawn(far.call()),
        })
    }

    /// Whether it says `line` within a while.
    pub(crate) async fn says(&self, line: &str) -> bool {
        until(|| self.said.lines().iter().any(|said| said.contains(line))).await
    }
}

/// A listener on any port of loopback.
pub(crate) async fn listening() -> std::io::Result<TcpListener> {
    TcpListener::bind("127.0.0.1:0").await
}

/// A server that says back what it is sent, beginning with a word of its own.
pub(crate) async fn echoing() -> std::io::Result<SocketAddr> {
    let listener = listening().await?;
    let at = listener.local_addr()?;
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            tokio::spawn(async move {
                stream.write_all(b"heard ").await?;
                let (mut from, mut to) = stream.split();
                tokio::io::copy(&mut from, &mut to).await
            });
        }
    });
    Ok(at)
}

/// Whether `done` comes within a while.
pub(crate) async fn until(done: impl Fn() -> bool) -> bool {
    for _ in 0..400 {
        if done() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    false
}
