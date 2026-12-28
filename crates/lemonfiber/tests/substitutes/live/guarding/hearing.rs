//! What arrives at this machine and from where, and what a client sends without end.

use std::io::Read as _;
use std::net::{IpAddr, TcpListener};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::{docker, waited_every, TOOLS};

/// The container that sends without end from inside the client's network namespace.
const SENDER: &str = "lemonfiber-arm-sender";

/// What the sender runs: a line a second to `$PORT` at `$ADDRESS`, connected again wherever
/// the connection ends.
const SENDING: &str = r#"while :; do
  while :; do echo sent; sleep 1; done | nc -w 5 "$ADDRESS" "$PORT"
  sleep 1
done"#;

/// A listener on every address of this machine, keeping the address each connection to
/// it came from and how much arrived over all of them.
pub(super) struct Heard {
    /// The port it listens on.
    pub(super) port: u16,
    /// Where each connection came from.
    from: Arc<Mutex<Vec<IpAddr>>>,
    /// How many bytes arrived.
    arrived: Arc<AtomicUsize>,
}

impl Heard {
    /// It listening.
    ///
    /// # Errors
    ///
    /// Where no port can be bound.
    pub(super) fn listening() -> Result<Self, String> {
        let listener = TcpListener::bind(("0.0.0.0", 0)).map_err(|why| why.to_string())?;
        let port = listener.local_addr().map_err(|why| why.to_string())?.port();
        let from = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&from);
        let arrived = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&arrived);
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                if let Ok(at) = stream.peer_addr() {
                    kept.lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .push(at.ip());
                }
                let counted = Arc::clone(&counted);
                std::thread::spawn(move || {
                    let mut read = [0; 1024];
                    while let Ok(bytes @ 1..) = stream.read(&mut read) {
                        counted.fetch_add(bytes, Ordering::SeqCst);
                    }
                });
            }
        });
        Ok(Self {
            port,
            from,
            arrived,
        })
    }

    /// Where every connection so far came from.
    pub(super) fn sources(&self) -> Vec<IpAddr> {
        self.from
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// How many bytes arrived so far.
    pub(super) fn bytes(&self) -> usize {
        self.arrived.load(Ordering::SeqCst)
    }

    /// Whether more arrives within `within`.
    pub(super) fn grows(&self, within: Duration) -> bool {
        let before = self.bytes();
        waited_every(within, Duration::from_secs(1), || self.bytes() > before)
    }
}

/// A container sending without end from inside a client's network namespace, removed where
/// it is dropped.
pub(super) struct Sender;

impl Sender {
    /// One sending to `port` at `address` from inside the network namespace of `inside`, any
    /// earlier one removed.
    ///
    /// # Errors
    ///
    /// Where it does not start.
    pub(super) fn from_inside(inside: &str, address: &str, port: u16) -> Result<Self, String> {
        Self::removed();
        docker(&[
            "run",
            "-d",
            "--name",
            SENDER,
            "--network",
            &format!("container:{inside}"),
            "-e",
            &format!("ADDRESS={address}"),
            "-e",
            &format!("PORT={port}"),
            TOOLS,
            "sh",
            "-c",
            SENDING,
        ])?;
        Ok(Self)
    }

    /// Any sender removed.
    pub(super) fn removed() {
        let _ = docker(&["rm", "-fv", SENDER]);
    }
}

impl Drop for Sender {
    fn drop(&mut self) {
        Self::removed();
    }
}
