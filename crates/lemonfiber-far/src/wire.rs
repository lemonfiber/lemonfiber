//! What the two ends say to each other: a line each as a connection is made, and one byte at
//! a time after that until it carries a request.

use std::io;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::time::Instant;

/// How the two ends speak. The stack also speaks as the one before it.
pub const PROTOCOL: u32 = 1;

/// The versions of the far end with a known fault, which the stack takes no call from.
pub const FAULTY: [&str; 0] = [];

/// The most bytes read at once of what is carried.
const CARRIED: usize = 16 * 1024;

/// The most bytes a line may take.
const LONGEST: usize = 1024;

/// What the stack says for the far end to open a connection to its server and carry it.
pub(crate) const CARRY: u8 = 1;

/// What the stack says to hear whether the server answers.
pub(crate) const ANSWERS: u8 = 2;

/// What the stack says once the far end is no longer wanted.
pub(crate) const LEAVE: u8 = 3;

/// What the far end says where its server took a connection.
pub(crate) const YES: u8 = 1;

/// What it says where its server did not.
pub(crate) const NO: u8 = 0;

/// When the far end runs on its machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Runs {
    /// From when the machine starts.
    Always,
    /// Only once somebody signed in on it.
    SignedIn,
}

/// What the far end says first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// How it speaks.
    pub protocol: u32,
    /// Its version.
    pub program: String,
    /// The public half of its key.
    pub key: String,
    /// The proof that it holds the other half, good for this connection alone.
    pub proof: String,
    /// What it drew when it started, which tells it from another that holds the same key.
    pub run: String,
    /// The secret of its command, until the stack knows its key.
    #[serde(default)]
    pub secret: Option<String>,
    /// When it runs.
    pub runs: Runs,
    /// Whether its server takes connections.
    pub answers: bool,
}

/// What the stack says to that.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// What it is told.
    pub told: Told,
    /// What the stack drew once it had taken the key, until connecting is finished.
    #[serde(default)]
    pub nonce: Option<String>,
}

/// What the far end is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Told {
    /// Its key is known, and the connection is held.
    Taken,
    /// Its key is not.
    Refused,
    /// Another that holds its key is calling already.
    Elsewhere,
    /// Its version is one the stack no longer speaks with.
    Outdated,
    /// It is no longer wanted.
    Leave,
}

/// Whether the stack takes a call from `program`, which speaks as `protocol` says.
pub(crate) fn spoken(protocol: u32, program: &str) -> bool {
    (protocol == PROTOCOL || protocol.saturating_add(1) == PROTOCOL) && !FAULTY.contains(&program)
}

/// Say `line` on `stream`.
///
/// # Errors
///
/// Where it cannot be sent.
pub(crate) async fn say(
    stream: &mut (impl AsyncWrite + Unpin),
    line: &impl Serialize,
) -> io::Result<()> {
    let mut written = serde_json::to_vec(line)?;
    written.push(b'\n');
    stream.write_all(&written).await?;
    stream.flush().await
}

/// Say `byte` on `stream`.
///
/// # Errors
///
/// Where it cannot be sent.
pub(crate) async fn tell(stream: &mut (impl AsyncWrite + Unpin), byte: u8) -> io::Result<()> {
    stream.write_all(&[byte]).await?;
    stream.flush().await
}

/// The line `stream` says next, of [`LONGEST`] bytes at most.
///
/// # Errors
///
/// Where it says none, or one that does not read.
pub(crate) async fn heard<T: DeserializeOwned>(
    stream: &mut (impl AsyncRead + Unpin),
) -> io::Result<T> {
    let mut line = Vec::new();
    loop {
        match stream.read_u8().await? {
            b'\n' => return Ok(serde_json::from_slice(&line)?),
            _ if line.len() == LONGEST => return Err(io::ErrorKind::InvalidData.into()),
            byte => line.push(byte),
        }
    }
}

/// Carry what each of `one` and `other` sends to the other until both are done, one is gone,
/// or neither sent anything for `idle`.
pub(crate) async fn passed(
    one: impl AsyncRead + AsyncWrite,
    other: impl AsyncRead + AsyncWrite,
    idle: Duration,
) {
    let (mut from_one, mut to_one) = tokio::io::split(one);
    let (mut from_other, mut to_other) = tokio::io::split(other);
    let sent = Mutex::new(Instant::now());
    let both = async {
        tokio::try_join!(
            sending(&mut from_one, &mut to_other, &sent),
            sending(&mut from_other, &mut to_one, &sent),
        )
    };
    tokio::select! {
        _ = both => {}
        () = silent(&sent, idle) => {}
    }
}

/// Send `to` what `from` sends until that is done, noting in `sent` when it last sent any.
async fn sending(
    from: &mut (impl AsyncRead + Unpin),
    to: &mut (impl AsyncWrite + Unpin),
    sent: &Mutex<Instant>,
) -> io::Result<()> {
    let mut held = vec![0_u8; CARRIED];
    loop {
        let count = from.read(&mut held).await?;
        *sent.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now();
        if count == 0 {
            return to.shutdown().await;
        }
        to.write_all(held.get(..count).unwrap_or_default()).await?;
        to.flush().await?;
    }
}

/// Nothing having been sent since `sent` for as long as `idle`.
async fn silent(sent: &Mutex<Instant>, idle: Duration) {
    loop {
        let last = *sent.lock().unwrap_or_else(PoisonError::into_inner);
        if last.elapsed() >= idle {
            return;
        }
        tokio::time::sleep_until(last + idle).await;
    }
}

#[cfg(test)]
mod tests;
