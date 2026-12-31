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
use futures_util::future::OptionFuture;
use lemonfiber_error::withheld::withheld_text;
use tokio::io::{
    AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWrite, BufReader, ReadBuf,
};
use tokio::process::{ChildStdin, ChildStdout, Command};
use tokio::sync::mpsc::{channel, Receiver, Sender};
use tokio::task::JoinHandle;

use lemonfiber_ports::process::{
    Emitted, Emitting, Failure, Output, Progress, Runner, Stopped, Survivor, Traced,
};

mod tree;
use tree::Running;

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
        ran(argv, &[], &Stopped::default()).await
    }

    async fn run_with(&self, argv: &[String], env: &[(String, String)]) -> Result<Output, Failure> {
        ran(argv, env, &Stopped::default()).await
    }

    async fn stream(&self, argv: &[String]) -> Result<Emitted, Failure> {
        stream(argv, &Stopped::default()).map(Emitted::of)
    }

    async fn run_apart(&self, argv: &[String]) -> Result<Output, Failure> {
        apart(argv).await
    }

    fn under(&self, stopped: &Stopped) -> Option<Arc<dyn Runner>> {
        Some(Arc::new(Under(stopped.clone())))
    }

    async fn standing(&self, these: &[Survivor]) -> Vec<Survivor> {
        tree::standing(these)
    }

    async fn started_by(&self, run: u32, since: u64) -> Traced {
        tree::started_by(run, since)
    }
}

/// Runs the programs of one operation, which notes what may still run of those it stopped.
struct Under(Stopped);

#[async_trait]
impl Runner for Under {
    async fn run(&self, argv: &[String]) -> Result<Output, Failure> {
        ran(argv, &[], &self.0).await
    }

    async fn run_with(&self, argv: &[String], env: &[(String, String)]) -> Result<Output, Failure> {
        ran(argv, env, &self.0).await
    }

    async fn stream(&self, argv: &[String]) -> Result<Emitted, Failure> {
        stream(argv, &self.0).map(Emitted::of)
    }

    async fn run_apart(&self, argv: &[String]) -> Result<Output, Failure> {
        Local.run_apart(argv).await
    }

    fn under(&self, stopped: &Stopped) -> Option<Arc<dyn Runner>> {
        Local.under(stopped)
    }

    async fn standing(&self, these: &[Survivor]) -> Vec<Survivor> {
        Local.standing(these).await
    }

    async fn started_by(&self, run: u32, since: u64) -> Traced {
        Local.started_by(run, since).await
    }
}

/// How long a program run apart is waited for before it is answered as having succeeded.
const APART_WITHIN: Duration = Duration::from_secs(10);

/// Run a program that is never stopped: unmarked, and on its own once it was waited for.
async fn apart(argv: &[String]) -> Result<Output, Failure> {
    let (program, arguments) = named(argv)?;
    let mut child = unmarked(program, arguments)
        .spawn()
        .map_err(|err| started(program, &err))?;
    let status = match tokio::time::timeout(APART_WITHIN, child.wait()).await {
        Ok(ended) => ended.ok().and_then(|status| status.code()),
        Err(_still_running) => Some(0),
    };
    Ok(Output {
        status,
        stdout: String::new(),
        stderr: String::new(),
    })
}

/// `program` with `arguments` as it is run apart: without the mark this process may itself
/// carry, and left running where this one lets go of it.
fn unmarked(program: &str, arguments: &[String]) -> Command {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .env_remove(tree::MARK)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(false);
    command
}

/// The program `argv` names, and its arguments.
fn named(argv: &[String]) -> Result<(&String, &[String]), Failure> {
    argv.split_first().ok_or_else(|| Failure::Unusable {
        program: String::new(),
        reason: "no program was given".to_owned(),
    })
}

/// Spawn the program with these variables set and wait for it, or say why it could
/// not be spawned.
///
/// The program and everything it started are stopped if this is dropped before it ends, and
/// when it outlasts [`RUN_WITHIN`]. Either way what it had written is kept, and a program
/// stopped this way has no exit status, which every caller reads as a run that did not
/// succeed.
async fn ran(
    argv: &[String],
    env: &[(String, String)],
    stopped: &Stopped,
) -> Result<Output, Failure> {
    let (program, arguments) = named(argv)?;

    let mut command = Command::new(program);
    command
        .args(arguments)
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = Running::start(command, stopped).map_err(|err| started(program, &err))?;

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
async fn waited(child: &mut Running, stdout: &mut Vec<u8>, stderr: &mut Vec<u8>) -> Option<i32> {
    let (out, err) = (child.stdout(), child.stderr());
    let ending = async {
        let ((), (), exit) = tokio::join!(drained(out, stdout), drained(err, stderr), child.wait());
        exit.and_then(|exit| exit.code())
    };
    match tokio::time::timeout(RUN_WITHIN, ending).await {
        Ok(status) => status,
        Err(_overran) => {
            child.stop();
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

/// Send each line a reader produces until it is spent. A send to a receiver that has gone is
/// let go: the program was stopped with it, and the reading ends when its output does.
async fn forward<R: AsyncRead + Unpin + Send + 'static>(reader: R, sender: Sender<Progress>) {
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let _ = sender.send(Progress::Line(line)).await;
    }
}

/// A program whose lines are handed over as it writes them, then its exit.
struct Streaming {
    lines: Receiver<Progress>,
    child: Running,
    until: tokio::time::Instant,
    over: bool,
}

#[async_trait]
impl Emitting for Streaming {
    async fn next(&mut self) -> Option<Progress> {
        handed(self).await
    }
}

/// The next thing `streaming` hands over, or nothing once its exit was.
async fn handed(streaming: &mut Streaming) -> Option<Progress> {
    if streaming.over {
        return None;
    }
    let going = async {
        if let Some(line) = streaming.lines.recv().await {
            return line;
        }
        let ended = streaming.child.wait().await;
        Progress::Ended(ended.and_then(|exit| exit.code()))
    };
    let next = tokio::time::timeout_at(streaming.until, going).await;
    let next = next.unwrap_or_else(|_overran| {
        streaming.child.stop();
        Progress::Ended(None)
    });
    streaming.over = matches!(next, Progress::Ended(_));
    Some(next)
}

/// Start a program whose lines are read as they land, both of its outputs side by side, so
/// that what it writes to one is not held back until the other closes.
fn stream(argv: &[String], stopped: &Stopped) -> Result<Streaming, Failure> {
    let (program, arguments) = named(argv)?;
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = Running::start(command, stopped).map_err(|err| started(program, &err))?;
    let (sender, lines) = channel(BACKLOG);
    if let Some(out) = child.stdout() {
        tokio::spawn(forward(out, sender.clone()));
    }
    if let Some(err) = child.stderr() {
        tokio::spawn(forward(err, sender));
    }
    Ok(Streaming {
        lines,
        child,
        until: tokio::time::Instant::now() + RUN_WITHIN,
        over: false,
    })
}

/// How much of what a bridged program writes to its standard error is kept.
const SAID_AT_MOST: u64 = 8 * 1024;

/// How long a bridged program has to end once its standard output has closed.
const ENDS_WITHIN: Duration = Duration::from_secs(5);

/// How long what an ended program wrote to its standard error may take to be read.
const SAID_WITHIN: Duration = Duration::from_secs(1);

/// A program that ended badly while its standard output was bridged, with what it wrote to its standard error.
#[derive(Debug)]
pub(crate) struct Ended {
    program: String,
    status: Option<ExitStatus>,
    said: String,
}

impl fmt::Display for Ended {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let head = match self.status {
            Some(status) => format!("{} ended with {status}", self.program),
            None => format!(
                "{} closed its output and gave no exit status within {} seconds",
                self.program,
                ENDS_WITHIN.as_secs()
            ),
        };
        let said = withheld_text(self.said.trim());
        if said.is_empty() {
            formatter.write_str(&head)
        } else {
            write!(formatter, "{head}: {said}")
        }
    }
}

impl std::error::Error for Ended {}

type Ending = Pin<Box<dyn Future<Output = io::Result<()>> + Send>>;

/// A running program whose standard input and output are one stream, and whose standard error is kept for its refusal.
///
/// Dropped before it ends, the program is stopped with everything it started.
pub(crate) struct Bridged {
    program: String,
    stdin: Option<ChildStdin>,
    stdout: Option<ChildStdout>,
    child: Option<Running>,
    said: Arc<Mutex<Vec<u8>>>,
    reading: Option<JoinHandle<()>>,
    ending: Option<Ending>,
}

/// Spawn the program with its standard input and output bridged to the returned stream.
///
/// # Errors
///
/// [`Failure::NotFound`] when the program is not on the path, [`Failure::Unusable`] when it would not start.
pub(crate) fn bridged(argv: &[String]) -> Result<Bridged, Failure> {
    let (program, arguments) = named(argv)?;
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child =
        Running::start(command, &Stopped::default()).map_err(|err| started(program, &err))?;
    let said = Arc::new(Mutex::new(Vec::new()));
    let reading = child
        .stderr()
        .map(|stderr| tokio::spawn(kept(stderr, Arc::clone(&said))));
    Ok(Bridged {
        program: program.clone(),
        stdin: child.stdin(),
        stdout: child.stdout(),
        child: Some(child),
        said,
        reading,
        ending: None,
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
            let waiting = child.as_mut().map(Running::wait);
            let status = tokio::time::timeout(ENDS_WITHIN, OptionFuture::from(waiting))
                .await
                .ok()
                .flatten()
                .flatten();
            if status.is_some_and(|status| status.success()) {
                return Ok(());
            }
            drop(child);
            let _read = tokio::time::timeout(SAID_WITHIN, OptionFuture::from(reading)).await;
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
        let Some(stdout) = this.stdout.as_mut() else {
            return Poll::Ready(Ok(()));
        };
        if this.ending.is_none() {
            let before = buf.filled().len();
            let read = ready!(Pin::new(stdout).poll_read(context, buf));
            if read.is_err() || buf.filled().len() > before || buf.remaining() == 0 {
                return Poll::Ready(read);
            }
            this.ending = Some(this.ending());
        }
        let ended = ready!(this
            .ending
            .as_mut()
            .map_or(Poll::Ready(Ok(())), |ending| ending.as_mut().poll(context)));
        this.ending = None;
        this.stdout = None;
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
        let shut = this.stdin.as_mut().map_or(Poll::Ready(Ok(())), |stdin| {
            Pin::new(stdin).poll_shutdown(context)
        });
        this.stdin = this.stdin.take().filter(|_| shut.is_pending());
        shut
    }
}

#[cfg(test)]
mod tests;
