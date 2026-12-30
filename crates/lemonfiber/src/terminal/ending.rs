//! What becomes of a run that is told to end: at the keyboard, by whoever started it, or by
//! its terminal going away.
//!
//! Everything it started is stopped and the stack it holds is given back before it ends as it
//! was told to.

use std::future::Future;
use std::io::IsTerminal as _;
use std::process::ExitCode;
use std::time::Duration;

use lemonfiber_core::app::Claim;
use lemonfiber_platform::ending::{Ending, Listening};
use tokio::runtime::{Builder, Handle};
use tokio::sync::oneshot::{channel, Sender};

/// How long what a run was doing is given to be stopped once it was told to end.
const LET_GO: Duration = Duration::from_secs(10);

/// Do `work` and answer the code it ends with, or, where this process is told to end
/// meanwhile, stop everything it started, give back the stack and end as it was told to.
pub(crate) fn unless_told(work: impl Future<Output = ExitCode>) -> ExitCode {
    let runtime = match Builder::new_multi_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(why) => {
            crate::say::complained(&format!("lemonfiber could not start: {why}"));
            return ExitCode::from(crate::exit::FAILURE);
        }
    };
    let (tell, told) = channel();
    let entered = runtime.enter();
    let listening = Listening::begun(std::io::stderr().is_terminal());
    drop(entered);
    runtime.spawn(heard(listening, tell));
    let ended = runtime.block_on(async {
        tokio::select! {
            code = Box::pin(work) => Ok(code),
            Ok(ending) = told => Err(ending),
        }
    });
    Claim::owed_on(runtime.handle());
    match ended {
        Ok(_) => drop(runtime),
        Err(_) => runtime.shutdown_timeout(LET_GO),
    }
    if let Ok(closing) = Builder::new_current_thread().enable_all().build() {
        closing.block_on(Claim::all_given_back());
    }
    ended.unwrap_or_else(|ending: Ending| {
        ending.take();
        ExitCode::from(ending.code())
    })
}

/// Pass on that this process is to end, and end it at once where it is told a second time or
/// is waiting for somebody at its keyboard, which nothing else can end.
async fn heard(mut listening: Listening, tell: Sender<Ending>) {
    let ending = listening.told().await;
    if crate::keyboard::waiting() {
        at_once(ending);
    }
    Claim::owed_on(&Handle::current());
    let _ = tell.send(ending);
    at_once(listening.told().await);
}

/// End this process as it was told to.
fn at_once(ending: Ending) -> ! {
    ending.take();
    std::process::exit(i32::from(ending.code()))
}
