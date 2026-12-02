//! Running programs on this machine.

use std::fmt;
use std::future::Future;
use std::io;
use std::pin::Pin;
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{ready, Context, Poll};
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_error::withheld::withheld_text;
use tokio::io::{
    AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite, BufReader, ReadBuf,
};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::mpsc::{channel, Sender};
use tokio::task::JoinHandle;

use lemonfiber_ports::process::{Failure, Output, Progress, Runner};

/// How many emitted lines may wait unread before the process is made to pause —
/// a display keeps up with a pull's output, so a small buffer is enough.
const BACKLOG: usize = 64;

/// How long a program run to completion may take before it is stopped.
///
/// Two hours, sized against the longest thing run this way: an update pulls each
/// service's new image through one of these, and an image of a few hundred
/// megabytes over a slow line takes most of an hour. Past this a program is hung
/// rather than slow, and stopping it gives the run back to whoever is waiting on it.
const RUN_WITHIN: Duration = Duration::from_secs(2 * 60 * 60);

/// Runs programs as child processes of this one.
#[derive(Debug, Default, Clone, Copy)]
pub struct Local;

#[async_trait]
impl Runner for Local {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        ran(argv, &[]).await
    }

    async fn run_with(&self, argv: &[String], env: &[(String, String)]) -> Result<Output, Failure> {
        ran(argv, env).await
    }

    async fn stream(
        &self,
        argv: &[String],
    ) -> Result<tokio::sync::mpsc::Receiver<Progress>, Failure> {
        stream(argv)
    }
}

/// Spawn the program with these variables set and wait for it, or say why it could
/// not be spawned.
///
/// The child is killed if this is dropped before it ends — work ended part-way
/// takes the program it was running with it rather than leaving it to finish on
/// its own — and when it outlasts [`RUN_WITHIN`]. Either way what it had written is
/// kept, and a program stopped this way has no exit status, which is what every
/// caller already reads as a run that did not succeed.
async fn ran(argv: &[String], env: &[(String, String)]) -> Result<Output, Failure> {
    let Some((program, arguments)) = argv.split_first() else {
        return Err(Failure::Unusable {
            program: String::new(),
            reason: "no program was given".to_owned(),
        });
    };

    let mut child = Command::new(program)
        .args(arguments)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| started(program, &err))?;

    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let status = waited(&mut child, &mut stdout, &mut stderr).await;
    Ok(Output {
        status,
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
    })
}

/// Read a child's output out and wait for it to end, for [`RUN_WITHIN`] at most.
///
/// What it writes is read into buffers this borrows rather than owns, so what had
/// arrived when the time ran out is still there once the wait is abandoned.
async fn waited(child: &mut Child, stdout: &mut Vec<u8>, stderr: &mut Vec<u8>) -> Option<i32> {
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let ending = async {
        let ((), (), exit) = tokio::join!(drained(out, stdout), drained(err, stderr), child.wait());
        exit.ok().and_then(|exit| exit.code())
    };
    match tokio::time::timeout(RUN_WITHIN, ending).await {
        Ok(status) => status,
        Err(_overran) => {
            let _killed = child.kill().await;
            None
        }
    }
}

/// Everything a reader produces, read into a buffer this borrows: a read abandoned
/// part-way leaves what had arrived in it.
async fn drained<R: AsyncRead + Unpin>(reader: Option<R>, into: &mut Vec<u8>) {
    let reading = reader.map(|mut reader| async move {
        let _read = reader.read_to_end(into).await;
    });
    futures_util::future::OptionFuture::from(reading).await;
}

/// Turn an I/O error from spawning a program into the failure that names its
/// cause — a program that is not installed apart from one that will not start,
/// because the remedies differ.
fn started(program: &str, err: &std::io::Error) -> Failure {
    if err.kind() == std::io::ErrorKind::NotFound {
        Failure::NotFound {
            program: program.to_owned(),
        }
    } else {
        Failure::Unusable {
            program: program.to_owned(),
            reason: err.to_string(),
        }
    }
}

/// Send each line a reader produces until it is spent. A send to a receiver that
/// has walked away is let go rather than acted on: the task that owns the child
/// kills it once the receiver is gone, and the reading ends when its output does.
async fn forward<R: AsyncRead + Unpin + Send + 'static>(reader: R, sender: Sender<Progress>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let _ = sender.send(Progress::Line(line)).await;
    }
}

/// Nothing of the runner's is read: a stream is the child it spawns and the two
/// readers draining it, and the runner holds nothing that changes either.
fn stream(argv: &[String]) -> Result<tokio::sync::mpsc::Receiver<Progress>, Failure> {
    let Some((program, arguments)) = argv.split_first() else {
        return Err(Failure::Unusable {
            program: String::new(),
            reason: "no program was given".to_owned(),
        });
    };

    let mut child = Command::new(program)
        .args(arguments)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| started(program, &err))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (sender, receiver) = channel(BACKLOG);
    // One task owns the child; a reader task per stream sends lines as they
    // land, so stderr (where compose writes its progress) is not held back
    // until stdout closes. The exit follows once both streams are spent.
    //
    // A receiver that goes away first is work that was ended part-way, and the
    // child goes with it: dropped here, it is killed rather than left to finish a
    // start or a pull nobody is waiting on any more. One that outlasts
    // [`RUN_WITHIN`] is killed too, and ends with no exit status, as a run does.
    tokio::spawn(async move {
        let mut readers = Vec::new();
        if let Some(out) = stdout {
            readers.push(tokio::spawn(forward(out, sender.clone())));
        }
        if let Some(err) = stderr {
            readers.push(tokio::spawn(forward(err, sender.clone())));
        }
        let ended = {
            let ending = async {
                for reader in readers {
                    let _ = reader.await;
                }
                child.wait().await.ok().and_then(|exit| exit.code())
            };
            tokio::select! {
                status = ending => Some(status),
                () = sender.closed() => return,
                () = tokio::time::sleep(RUN_WITHIN) => None,
            }
        };
        let status = if let Some(status) = ended {
            status
        } else {
            let _killed = child.kill().await;
            None
        };
        let _ = sender.send(Progress::Ended(status)).await;
    });
    Ok(receiver)
}

/// How much of what a bridged program writes to its standard error is kept.
const SAID_AT_MOST: u64 = 8 * 1024;

/// How long a bridged program has to end once its standard output has closed.
const ENDS_WITHIN: Duration = Duration::from_secs(5);

/// How long what an ended program wrote to its standard error may take to be read.
const SAID_WITHIN: Duration = Duration::from_secs(1);

/// A child whose end is awaited, or which is killed and awaited in the background when dropped.
struct Reaped(Option<Child>);

impl Reaped {
    async fn ended(&mut self) -> io::Result<ExitStatus> {
        match self.0.as_mut() {
            Some(child) => child.wait().await,
            None => Err(io::ErrorKind::BrokenPipe.into()),
        }
    }
}

impl Drop for Reaped {
    fn drop(&mut self) {
        let Some(mut child) = self.0.take() else {
            return;
        };
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        let _killed = child.start_kill();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            drop(runtime.spawn(async move {
                let _ended = child.wait().await;
            }));
        }
    }
}

/// A program that ended badly while its standard output was bridged, with what it wrote to its standard error.
#[derive(Debug)]
pub(crate) struct Ended {
    program: String,
    status: Option<ExitStatus>,
    said: String,
}

impl fmt::Display for Ended {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let said = withheld_text(self.said.trim());
        match self.status {
            Some(status) => write!(formatter, "{} ended with {status}", self.program)?,
            None => write!(
                formatter,
                "{} did not end within {} seconds of closing its output",
                self.program,
                ENDS_WITHIN.as_secs()
            )?,
        }
        if said.is_empty() {
            Ok(())
        } else {
            write!(formatter, ": {said}")
        }
    }
}

impl std::error::Error for Ended {}

type Ending = Pin<Box<dyn Future<Output = io::Result<()>> + Send>>;

/// A running program whose standard input and output are one stream, and whose standard error is kept for its refusal.
pub(crate) struct Bridged {
    program: String,
    stdin: Option<ChildStdin>,
    stdout: ChildStdout,
    child: Option<Reaped>,
    said: Arc<Mutex<Vec<u8>>>,
    reading: Option<JoinHandle<()>>,
    ending: Option<Ending>,
    ended: bool,
}

/// Spawn the program with its standard input and output bridged to the returned stream.
///
/// # Errors
///
/// [`Failure::NotFound`] when the program is not on the path, [`Failure::Unusable`] when it would not start.
pub(crate) fn bridged(argv: &[String]) -> Result<Bridged, Failure> {
    let Some((program, arguments)) = argv.split_first() else {
        return Err(Failure::Unusable {
            program: String::new(),
            reason: "no program was given".to_owned(),
        });
    };
    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| started(program, &err))?;
    let (stdin, stdout, stderr) = (child.stdin.take(), child.stdout.take(), child.stderr.take());
    let reaped = Reaped(Some(child));
    let Some(stdout) = stdout else {
        return Err(Failure::Unusable {
            program: program.clone(),
            reason: "its standard output could not be read".to_owned(),
        });
    };
    let said = Arc::new(Mutex::new(Vec::new()));
    let reading = stderr.map(|stderr| tokio::spawn(kept(stderr, Arc::clone(&said))));
    Ok(Bridged {
        program: program.clone(),
        stdin,
        stdout,
        child: Some(reaped),
        said,
        reading,
        ending: None,
        ended: false,
    })
}

async fn kept<R: AsyncRead + Unpin>(reader: R, said: Arc<Mutex<Vec<u8>>>) {
    let mut limited = reader.take(SAID_AT_MOST);
    let mut chunk = [0_u8; 1024];
    while let Ok(read @ 1..) = limited.read(&mut chunk).await {
        said.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(chunk.get(..read).unwrap_or_default());
    }
    let _rest = tokio::io::copy(&mut limited.into_inner(), &mut tokio::io::sink()).await;
}

impl Bridged {
    fn ending(&mut self) -> Ending {
        let program = self.program.clone();
        let mut child = self.child.take();
        let said = Arc::clone(&self.said);
        let reading = self.reading.take();
        Box::pin(async move {
            let status = match child.as_mut() {
                Some(child) => tokio::time::timeout(ENDS_WITHIN, child.ended()).await,
                None => return Ok(()),
            };
            let status = match status {
                Ok(Ok(status)) if status.success() => return Ok(()),
                Ok(Ok(status)) => Some(status),
                Ok(Err(error)) => return Err(error),
                Err(_overran) => None,
            };
            drop(child);
            if let Some(reading) = reading {
                let _read = tokio::time::timeout(SAID_WITHIN, reading).await;
            }
            let said =
                String::from_utf8_lossy(&said.lock().unwrap_or_else(PoisonError::into_inner))
                    .into_owned();
            Err(io::Error::other(Ended {
                program,
                status,
                said,
            }))
        })
    }

    fn stdin(&mut self) -> io::Result<Pin<&mut ChildStdin>> {
        self.stdin
            .as_mut()
            .map(Pin::new)
            .ok_or_else(|| io::ErrorKind::BrokenPipe.into())
    }
}

impl AsyncRead for Bridged {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.ended {
            return Poll::Ready(Ok(()));
        }
        if this.ending.is_none() {
            let before = buf.filled().len();
            ready!(Pin::new(&mut this.stdout).poll_read(context, buf))?;
            if buf.filled().len() > before || buf.remaining() == 0 {
                return Poll::Ready(Ok(()));
            }
            this.ending = Some(this.ending());
        }
        let ended = match this.ending.as_mut() {
            Some(ending) => ready!(ending.as_mut().poll(context)),
            None => Ok(()),
        };
        this.ending = None;
        this.ended = true;
        Poll::Ready(ended)
    }
}

impl AsyncWrite for Bridged {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        self.get_mut().stdin()?.poll_write(context, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.get_mut().stdin()?.poll_flush(context)
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.stdin.is_some() {
            ready!(this.stdin()?.poll_shutdown(context))?;
            this.stdin = None;
        }
        Poll::Ready(Ok(()))
    }
}

#[cfg(test)]
mod tests;
