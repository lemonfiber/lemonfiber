//! What becomes of a run that is told to end: at the keyboard, by whoever started it, or by
//! its terminal going away.
//!
//! Everything it started is stopped and the stack it holds is given back before it ends as it
//! was told to.

use std::future::Future;
use std::io::IsTerminal as _;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use lemonfiber_core::app::Claim;
use lemonfiber_platform::ending::{Ending, Listening};
use tokio::runtime::{Builder, Handle, Runtime};
use tokio::sync::oneshot::{channel, Sender};

/// How long what a run was doing is given to end once the run is over, and how long giving back
/// the stack may then take.
const LET_GO: Duration = Duration::from_secs(10);

/// How soon after the first a second signal is still the same one: a terminal and a program
/// that passes it on both send it.
const AT_ONCE: Duration = Duration::from_millis(500);

/// Do `work` and answer the code it ends with, or, where this process is told to end
/// meanwhile, stop everything it started, give back the stack and end as it was told to.
pub(crate) fn unless_told(work: impl Future<Output = ExitCode>) -> ExitCode {
    let (tell, told) = channel();
    let begun = Builder::new_multi_thread()
        .enable_all()
        .build()
        .and_then(|runtime| hearing(runtime.handle().clone(), tell).map(|()| runtime));
    let runtime = match begun {
        Ok(runtime) => runtime,
        Err(why) => {
            crate::say::complained(&format!("lemonfiber could not start: {why}"));
            return ExitCode::from(crate::exit::FAILURE);
        }
    };
    let ended = runtime.block_on(async {
        tokio::select! {
            code = Box::pin(work) => Ok(code),
            Ok(ending) = told => Err(ending),
        }
    });
    Claim::owed_on(runtime.handle());
    runtime.shutdown_timeout(LET_GO);
    if let Ok(closing) = Builder::new_current_thread().enable_all().build() {
        let given_back = async { tokio::time::timeout(LET_GO, Claim::all_given_back()).await };
        let _in_time = closing.block_on(given_back);
        closing.shutdown_background();
    }
    match ended {
        Ok(_) if crate::say::lost() => ExitCode::from(crate::exit::FAILURE),
        Ok(code) => code,
        Err(ending) => {
            ending.take();
            ExitCode::from(ending.code())
        }
    }
}

/// Listen, on a thread of its own, for this process being told to end, which the work on
/// `working` and everything that ends with it leave to be heard until the process is over.
fn hearing(working: Handle, tell: Sender<Ending>) -> std::io::Result<()> {
    let runtime = Builder::new_current_thread().enable_all().build()?;
    let listening = listening(&runtime);
    std::thread::Builder::new()
        .name("told-to-end".to_owned())
        .spawn(move || runtime.block_on(heard(listening, &working, tell)))
        .map(drop)
}

/// Everything that tells this process to end, listened for on `runtime`: its terminal going
/// away too, where what it says goes to one. A program started to outlive its terminal says
/// nothing there.
fn listening(runtime: &Runtime) -> Listening {
    let _entered = runtime.enter();
    Listening::begun(std::io::stdout().is_terminal() || std::io::stderr().is_terminal())
}

/// Pass on that this process is to end, and end it at once where it is told a second time or
/// is waiting for somebody at its keyboard, which nothing else can end.
async fn heard(mut listening: Listening, working: &Handle, tell: Sender<Ending>) {
    let ending = listening.told().await;
    if crate::keyboard::waiting() {
        at_once(ending);
    }
    Claim::owed_on(working);
    let began = Instant::now();
    let _ = tell.send(ending);
    announced(ending);
    loop {
        let again = listening.told().await;
        if again.insists() && began.elapsed() >= AT_ONCE {
            at_once(again);
        }
    }
}

/// Say what happens now that this process was told to end, on a thread of its own, since a
/// terminal that is held still takes nothing. Nothing is said to a program reading along.
fn announced(ending: Ending) {
    if crate::say::for_a_parser() {
        return;
    }
    let said = if ending.insists() { STOPPING } else { CLOSED };
    let _ = std::thread::Builder::new().spawn(|| crate::say::complained(said));
}

/// What is said on being told to end.
const STOPPING: &str = "Stopping: waiting for what this started to end, then giving the stack \
                        back, a few seconds at most for each. Press Ctrl-C again to end at once; \
                        what this started may then go on.";

/// What is said where the terminal went away, for whoever reads where the errors were sent.
const CLOSED: &str = "The terminal was closed. Stopping what this started and giving the stack \
                      back.";

/// End this process as it was told to.
fn at_once(ending: Ending) -> ! {
    ending.take();
    std::process::exit(i32::from(ending.code()))
}
