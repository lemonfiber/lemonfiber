//! Both ends on loopback, before a server that says back what it is sent.

use std::error::Error;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lemonfiber_fixtures::ports::Resolving;
use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_pin::sha256;
use lemonfiber_random::Os;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::client::TlsStream;
use tokio_rustls::TlsConnector;

use crate::calling::Far;
use crate::code::Code;
use crate::kept::Keeping;
use crate::meeting::known::{Met, Offered};
use crate::meeting::presenting::Presenting;
use crate::meeting::Meeting;
use crate::proof::{bound, Key};
use crate::wire::{heard, say, Answer, Hello, Runs, PROTOCOL};
use crate::Saying;

/// How a test ends.
pub(crate) type Tested = Result<(), Box<dyn Error>>;

/// The secret in the first command.
pub(crate) const ONCE: &str = "0123456789abcdef0123456789abcdef";

/// Until when that works.
pub(crate) const UNTIL: u64 = 1_000;

/// This machine, as whoever connects to it from itself.
pub(crate) const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// How often a connection that waits is asked, where a test does not wait for it.
pub(crate) const SELDOM: Duration = Duration::from_secs(20);

/// How often, where it does.
pub(crate) const OFTEN: Duration = Duration::from_millis(50);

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

/// What is offered with the secret `once`.
pub(crate) fn offered(once: &str) -> Offered {
    Offered {
        secret: sha256(once.as_bytes()),
        until: UNTIL,
        settled: false,
        wanted: true,
        withdrawn: None,
    }
}

/// A certificate made for one test, and its key.
pub(crate) fn certified(
) -> Result<(CertificateDer<'static>, PrivateKeyDer<'static>), Box<dyn Error>> {
    let made = rcgen::generate_simple_self_signed(vec!["stack".to_owned()])?;
    let key = PrivatePkcs8KeyDer::from(made.signing_key.serialize_der());
    Ok((made.cert.der().clone(), PrivateKeyDer::from(key)))
}

/// The stack's end on loopback.
pub(crate) struct Stack {
    pub(crate) kept: Scratch,
    pub(crate) called: SocketAddr,
    pub(crate) line: SocketAddr,
    pub(crate) certificate: String,
    pub(crate) now: Arc<AtomicU64>,
}

impl Stack {
    /// One that offers the first command and seldom asks a connection that waits.
    pub(crate) async fn new() -> Result<Self, Box<dyn Error>> {
        Self::with(HERE, SELDOM).await
    }

    /// One whose line asks from `line`, and that asks a connection that waits every `asking`.
    pub(crate) async fn with(line: IpAddr, asking: Duration) -> Result<Self, Box<dyn Error>> {
        let kept = Scratch::new("stack");
        let now = Arc::new(AtomicU64::new(1));
        let told = Arc::clone(&now);
        let files = (kept.join("offered"), kept.join("met"));
        std::fs::write(&files.0, serde_json::to_vec(&offered(ONCE))?)?;
        let (certificate, key) = certified()?;
        let presenting = Presenting::with(certificate, key)?;
        let presented = presenting.certificate.clone();
        let meeting = Meeting::asking(
            files,
            presenting,
            (Arc::new(move || told.load(Ordering::SeqCst)), Arc::new(Os)),
            (Said::default().saying(), asking),
        )?;
        let (calls, asks) = (listening().await?, listening().await?);
        let stack = Self {
            kept,
            called: calls.local_addr()?,
            line: asks.local_addr()?,
            certificate: presented,
            now,
        };
        tokio::spawn(Arc::clone(&meeting).called(calls));
        tokio::spawn(meeting.asked(asks, line));
        Ok(stack)
    }

    /// Offer `offered` from now on.
    pub(crate) fn offers(&self, offered: &Offered) -> Tested {
        Ok(std::fs::write(
            self.kept.join("offered"),
            serde_json::to_vec(offered)?,
        )?)
    }

    /// What it met.
    pub(crate) fn met(&self) -> Met {
        std::fs::read(self.kept.join("met"))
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

    /// An encrypted connection to it at `at`.
    async fn reached(&self, at: SocketAddr) -> std::io::Result<TlsStream<TcpStream>> {
        let config = lemonfiber_pin::config(std::slice::from_ref(&self.certificate))
            .ok_or(std::io::ErrorKind::InvalidInput)?;
        let stream = TcpStream::connect(at).await?;
        TlsConnector::from(Arc::new(config))
            .connect(ServerName::from(at.ip()), stream)
            .await
    }

    /// A connection of the line that sent `sent`.
    pub(crate) async fn opened(&self, sent: &str) -> std::io::Result<TlsStream<TcpStream>> {
        let mut stream = self.reached(self.line).await?;
        stream.write_all(sent.as_bytes()).await?;
        stream.flush().await?;
        Ok(stream)
    }

    /// Everything the server answers `sent` with through both ends.
    pub(crate) async fn answers(&self, sent: &str) -> std::io::Result<String> {
        let mut stream = self.opened(sent).await?;
        stream.shutdown().await?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await?;
        Ok(answer)
    }

    /// Whether a request is carried to a server that says back what it is sent.
    pub(crate) async fn carries(&self, path: &str) -> bool {
        let sent = request(path);
        let answer = self.answers(&sent).await.unwrap_or_default();
        answer == format!("heard {sent}")
    }
}

/// A caller that does as a test says, and no more.
pub(crate) struct Caller {
    pub(crate) stream: TlsStream<TcpStream>,
    pub(crate) answer: Answer,
}

impl Caller {
    /// One that calls `stack` with the key made from `seed` and the secret `once`, having
    /// started as `run`, its proof made with the key made from `proving`.
    pub(crate) async fn calls(
        stack: &Stack,
        (seed, proving): (u8, u8),
        run: u8,
        once: Option<&str>,
    ) -> std::io::Result<Self> {
        let mut stream = stack.reached(stack.called).await?;
        let made = |seed: u8| {
            Key::of(&format!("{seed:02x}").repeat(32)).ok_or(std::io::ErrorKind::InvalidInput)
        };
        let hello = Hello {
            protocol: PROTOCOL,
            program: "0.20.0".to_owned(),
            key: made(seed)?.public(),
            proof: made(proving)?.proof(&bound(stream.get_ref().1)?),
            run: format!("{run:02x}").repeat(16),
            secret: once.map(str::to_owned),
            runs: Runs::Always,
            answers: true,
        };
        say(&mut stream, &hello).await?;
        let answer = heard(&mut stream).await?;
        Ok(Self { stream, answer })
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
        Self::finding(code, directory, &Resolving::failing("no name is known"))
    }

    /// The same, asking `resolver` which addresses a name stands for.
    pub(crate) fn finding(
        code: &Code,
        directory: &Path,
        resolver: &Arc<Resolving>,
    ) -> Result<Self, Box<dyn Error>> {
        let keeping = Keeping::within(directory);
        let joined = keeping.join(code, &Os)?;
        let said = Said::default();
        let far = Far::new(
            (keeping, joined),
            ("0.20.0", Runs::SignedIn),
            (Arc::<Resolving>::clone(resolver), &Os),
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

    /// Whether it says within a while that the stack is reached.
    pub(crate) async fn reaches(&self) -> bool {
        self.says("the stack is reached").await
    }

    /// The number it showed.
    pub(crate) fn number(&self) -> Option<String> {
        self.said
            .lines()
            .iter()
            .find_map(|line| Some(line.split_once("asks for it: ")?.1.to_owned()))
    }
}

/// A request for `path`.
pub(crate) fn request(path: &str) -> String {
    format!("GET {path} HTTP/1.1\r\nHost: media\r\n\r\n")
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
