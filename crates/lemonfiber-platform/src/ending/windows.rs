//! What Windows tells a program of the console it runs in.

use std::task::Poll;

use tokio::signal::windows::{
    ctrl_break, ctrl_c, ctrl_close, ctrl_shutdown, CtrlBreak, CtrlC, CtrlClose, CtrlShutdown,
};

/// The code a program that was interrupted ends with.
const INTERRUPTED: u8 = 130;

/// The code a program that was told to end ends with.
const TERMINATED: u8 = 143;

/// How this process was told to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ending(u8);

impl Ending {
    /// Nothing: here a process ends with a code alone.
    pub fn take(self) {
        let Self(_code) = self;
    }

    /// Whether told so again, this process is to end at once.
    #[must_use]
    pub const fn insists(self) -> bool {
        let Self(_code) = self;
        true
    }

    /// The code it ends with.
    #[must_use]
    pub const fn code(self) -> u8 {
        self.0
    }
}

/// Each thing listened for.
#[derive(Debug)]
pub struct Listening {
    interrupt: Option<CtrlC>,
    broken: Option<CtrlBreak>,
    closed: Option<CtrlClose>,
    shut_down: Option<CtrlShutdown>,
}

impl Listening {
    /// Listen for an interrupt, and for the console or the machine being closed; a program is
    /// told of its console whether or not it is `attached` to it.
    #[must_use]
    pub fn begun(_attached: bool) -> Self {
        Self {
            interrupt: ctrl_c().ok(),
            broken: ctrl_break().ok(),
            closed: ctrl_close().ok(),
            shut_down: ctrl_shutdown().ok(),
        }
    }

    /// The next one that arrives.
    pub async fn told(&mut self) -> Ending {
        let ending = std::future::poll_fn(|context| {
            let interrupted = self
                .interrupt
                .as_mut()
                .is_some_and(|heard| heard.poll_recv(context).is_ready())
                || self
                    .broken
                    .as_mut()
                    .is_some_and(|heard| heard.poll_recv(context).is_ready());
            if interrupted {
                return Poll::Ready(Ending(INTERRUPTED));
            }
            let ended = self
                .closed
                .as_mut()
                .is_some_and(|heard| heard.poll_recv(context).is_ready())
                || self
                    .shut_down
                    .as_mut()
                    .is_some_and(|heard| heard.poll_recv(context).is_ready());
            if ended {
                return Poll::Ready(Ending(TERMINATED));
            }
            Poll::Pending
        })
        .await;
        super::note();
        ending
    }
}
