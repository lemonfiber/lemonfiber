//! The far end: it calls the stack, holds connections open there, and carries over each the
//! stack asks it to what its one server is asked.

use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lemonfiber_ports::resolve::Resolver;
use rustls::pki_types::ServerName;
use tokio::io::AsyncReadExt as _;
use tokio::net::TcpStream;
use tokio::task::JoinSet;
use tokio_rustls::client::TlsStream;
use tokio_rustls::TlsConnector;

use crate::code::{beside, placed};
use crate::kept::{Joined, Keeping};
use crate::wire::{heard, passed, say, tell, Hello, Runs, Told};
use crate::wire::{ANSWERS, CARRY, LEAVE, NO, PROTOCOL, YES};
use crate::Saying;

/// How many connections wait at the stack to be asked for.
const HELD: usize = 8;

/// The most requests carried at once.
const MOST: usize = 160;

/// How long calling the stack, or reaching the server, may take.
const CONNECTING: Duration = Duration::from_secs(5);

/// How long the stack may say nothing on a connection that waits there.
const SILENT: Duration = Duration::from_secs(90);

/// How long a connection that carries a request may carry nothing.
const IDLE: Duration = Duration::from_secs(5 * 60 * 60);

/// How long it waits before it calls again where a call failed, at first.
const FIRST: Duration = Duration::from_secs(1);

/// The longest it waits so.
const LAST: Duration = Duration::from_secs(15);

/// How long it waits before it calls again where its key was not taken.
const REFUSED: Duration = Duration::from_secs(60);

/// How one call ended.
enum Ended {
    /// It is to carry a request.
    Asked(Box<TlsStream<TcpStream>>),
    /// The stack took the key, and the connection ended since.
    Gone,
    /// The stack did not take it.
    Not(Told),
    /// The stack was not reached, or what answered there is not the stack.
    Unreached(io::Error),
}

/// The far end.
pub struct Far {
    keeping: Keeping,
    joined: Mutex<Joined>,
    /// Its version.
    program: String,
    runs: Runs,
    resolver: Arc<dyn Resolver>,
    calling: TlsConnector,
    saying: Saying,
    /// What the log last said.
    said: Mutex<String>,
}

impl Far {
    /// The far end joined as `joined` in `keeping`, of the version `program`, which runs when
    /// `runs` says.
    ///
    /// # Errors
    ///
    /// Where its encryption cannot be set up.
    pub fn new(
        (keeping, joined): (Keeping, Joined),
        (program, runs): (&str, Runs),
        resolver: Arc<dyn Resolver>,
        saying: Saying,
    ) -> Result<Arc<Self>, &'static str> {
        let config = lemonfiber_pinned::config(std::slice::from_ref(&joined.certificate))
            .ok_or("the encryption cannot be set up")?;
        Ok(Arc::new(Self {
            keeping,
            joined: Mutex::new(joined),
            program: program.to_owned(),
            runs,
            resolver,
            calling: TlsConnector::from(Arc::new(config)),
            saying,
            said: Mutex::default(),
        }))
    }

    /// Call the stack for as long as it wants this far end, and return once it does not, its
    /// key thrown away.
    pub async fn call(self: Arc<Self>) {
        let mut calls = JoinSet::new();
        let mut carried = JoinSet::new();
        let mut wait = Duration::ZERO;
        while self.joined().key.is_some() {
            let wanted = if self.joined().taken() { HELD } else { 1 };
            while calls.len() < wanted {
                calls.spawn(Arc::clone(&self).once(wait));
            }
            while carried.try_join_next().is_some() {}
            let Some(Ok(ended)) = calls.join_next().await else {
                continue;
            };
            wait = match ended {
                Ended::Asked(stream) => {
                    if carried.len() < MOST {
                        carried.spawn(Arc::clone(&self).carry(*stream));
                    }
                    Duration::ZERO
                }
                Ended::Gone => FIRST,
                Ended::Not(told) => self.not_taken(told),
                Ended::Unreached(why) => {
                    self.say(&format!("the stack is not reached: {why}"));
                    (wait * 2).clamp(FIRST, LAST)
                }
            };
        }
        self.say("the stack no longer wants this program, and its key is thrown away");
    }

    fn joined(&self) -> MutexGuard<'_, Joined> {
        self.joined.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Say `line` in the log where it is not what the log last said.
    fn say(&self, line: &str) {
        let mut said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        if *said != line {
            line.clone_into(&mut said);
            (self.saying)(line);
        }
    }

    /// Do as `told`, and how long to wait before calling again.
    fn not_taken(&self, told: Told) -> Duration {
        match told {
            Told::Leave => {
                let mut joined = self.joined();
                if let Err(why) = self.keeping.left(&mut joined) {
                    self.say(&format!("the key could not be thrown away on disk: {why}"));
                }
            }
            Told::Outdated => {
                self.say("the stack asks for a newer version: run the command it shows");
            }
            Told::Refused | Told::Taken => {
                self.say("the stack does not know this program: run the command it shows");
            }
        }
        REFUSED
    }

    /// Call the stack once `after` has passed, and hold the connection until it is asked for
    /// or ends.
    async fn once(self: Arc<Self>, after: Duration) -> Ended {
        tokio::time::sleep(after).await;
        let introduced = tokio::time::timeout(CONNECTING * 2, self.introduced()).await;
        let (mut stream, told) = match introduced {
            Ok(Ok(introduced)) => introduced,
            Ok(Err(why)) => return Ended::Unreached(why),
            Err(_) => return Ended::Unreached(io::ErrorKind::TimedOut.into()),
        };
        if told != Told::Taken {
            return Ended::Not(told);
        }
        self.say("the stack is reached");
        loop {
            let asked = tokio::time::timeout(SILENT, stream.read_u8()).await;
            let answered = match asked {
                Ok(Ok(CARRY)) => return Ended::Asked(Box::new(stream)),
                Ok(Ok(LEAVE)) => return Ended::Not(Told::Leave),
                Ok(Ok(ANSWERS)) => tell(&mut stream, self.answers().await).await,
                _ => return Ended::Gone,
            };
            if answered.is_err() {
                return Ended::Gone;
            }
        }
    }

    /// A connection to the stack, and what the stack said of the key.
    async fn introduced(&self) -> io::Result<(TlsStream<TcpStream>, Told)> {
        let answers = self.answers().await == YES;
        let Joined {
            stack, key, secret, ..
        } = self.joined().clone();
        let (host, port) = placed(&stack).ok_or(io::ErrorKind::InvalidInput)?;
        let name = host.parse::<IpAddr>().map(ServerName::from);
        let name = name
            .or_else(|_| ServerName::try_from(host.to_owned()))
            .map_err(io::Error::other)?;
        let found: Vec<SocketAddr> = self.found(host, port).await?;
        let stream = TcpStream::connect(found.as_slice()).await?;
        stream.set_nodelay(true)?;
        let mut stream = self.calling.connect(name, stream).await?;
        let hello = Hello {
            protocol: PROTOCOL,
            program: self.program.clone(),
            key: key.ok_or(io::ErrorKind::PermissionDenied)?,
            secret,
            runs: self.runs,
            answers,
        };
        say(&mut stream, &hello).await?;
        let told: Told = heard(&mut stream).await?;
        let mut joined = self.joined();
        if told == Told::Taken && !joined.taken() {
            self.keeping.took(&mut joined)?;
        }
        drop(joined);
        Ok((stream, told))
    }

    /// Where `host` stands, at `port`.
    async fn found(&self, host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
        let found = match host.parse::<IpAddr>() {
            Ok(ip) => vec![ip],
            Err(_) => self
                .resolver
                .addresses(host, port)
                .await
                .map_err(io::Error::other)?,
        };
        Ok(found
            .into_iter()
            .map(|ip| SocketAddr::new(ip, port))
            .collect())
    }

    /// Whether the server takes a connection.
    async fn answers(&self) -> u8 {
        if self.reached().await.is_ok() {
            YES
        } else {
            NO
        }
    }

    /// A connection to the one server, which stands on this machine.
    async fn reached(&self) -> io::Result<TcpStream> {
        let server = self.joined().server.clone();
        let connecting = async {
            let (host, port) = placed(&server).ok_or(io::ErrorKind::InvalidInput)?;
            let mut found = self.found(host, port).await?;
            found.retain(|at| beside(host, at.ip()));
            if found.is_empty() {
                return Err(io::Error::other("the media server is not on this machine"));
            }
            TcpStream::connect(found.as_slice()).await
        };
        tokio::time::timeout(CONNECTING, connecting)
            .await
            .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
    }

    /// Carry what the stack asks the server on `stream`.
    async fn carry(self: Arc<Self>, mut stream: TlsStream<TcpStream>) {
        match self.reached().await {
            Err(_) => {
                let _ = tell(&mut stream, NO).await;
            }
            Ok(server) => {
                let _ = server.set_nodelay(true);
                if tell(&mut stream, YES).await.is_ok() {
                    passed(stream, server, IDLE).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
