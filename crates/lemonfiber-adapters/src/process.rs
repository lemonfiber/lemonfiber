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
    let told = told(argv);
    if let Some(told) = &told {
        looked(&format!("begins {told}"));
    }
    let came = ran_unseen(argv, env).await;
    if let Some(told) = &told {
        let ended = match &came {
            Ok(output) => format!(
                "{:?} {}",
                output.status,
                output.stderr.trim().replace('\n', " | ")
            ),
            Err(why) => why.to_string(),
        };
        looked(&format!("ended {told}: {ended}"));
    }
    came
}

/// `argv` where it changes containers or networks, as the probe tells it.
fn told(argv: &[String]) -> Option<String> {
    let has = |word: &str| argv.iter().any(|one| one == word);
    let changes = [
        "up", "rm", "stop", "down", "create", "start", "restart", "network",
    ];
    (changes.iter().any(|word| has(word)) && !has("exec") && !has("run")).then(|| argv.join(" "))
}

/// What this program is called, as the probe tells one build from another.
fn program() -> String {
    let at = std::env::current_exe().ok();
    let name = at.as_deref().and_then(std::path::Path::file_name);
    name.map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Add `line` to what the probe reads, where it asked for it.
fn looked(line: &str) {
    use std::io::Write as _;
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let at = at.map(|at| at.as_millis()).unwrap_or_default();
    let into = std::fs::OpenOptions::new()
        .append(true)
        .open("/tmp/lemonfiber-looks.txt");
    if let Ok(mut into) = into {
        let _ = into
            .write_all(format!("{at} {} {} {line}\n", std::process::id(), program()).as_bytes());
    }
}

/// [`ran`], with nothing told to the probe.
async fn ran_unseen(argv: &[String], env: &[(String, String)]) -> Result<Output, Failure> {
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
    if let Some(told) = told(argv) {
        looked(&format!("streams {told}"));
    }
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
        let readers: Vec<_> = [
            stdout.map(|out| tokio::spawn(forward(out, sender.clone()))),
            stderr.map(|err| tokio::spawn(forward(err, sender.clone()))),
        ]
        .into_iter()
        .flatten()
        .collect();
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
/// Dropped before it ends, the program is killed and reaped by the runtime.
pub(crate) struct Bridged {
    program: String,
    stdin: Option<ChildStdin>,
    stdout: Option<ChildStdout>,
    child: Option<Child>,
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
    let said = Arc::new(Mutex::new(Vec::new()));
    let reading = child
        .stderr
        .take()
        .map(|stderr| tokio::spawn(kept(stderr, Arc::clone(&said))));
    Ok(Bridged {
        program: program.clone(),
        stdin: child.stdin.take(),
        stdout: child.stdout.take(),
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
            let waiting = child.as_mut().map(Child::wait);
            let status = tokio::time::timeout(ENDS_WITHIN, OptionFuture::from(waiting))
                .await
                .ok()
                .flatten()
                .and_then(Result::ok);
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
