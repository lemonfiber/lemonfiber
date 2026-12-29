//! The proof of playback statistics: the play recorded last queried back from the core's own
//! store, by its session id, and held against what the media server said of it.

use lemonfiber_contract::capabilities::media::serve;

use super::super::{Came, Proved};
use super::record::{self, Recorder};
use crate::app::Ctx;
use crate::error::Problem;
use crate::ports::service::Streaming;

/// Why nothing is proved before a play is recorded.
const NONE_RECORDED: &str = "no play has been recorded yet";

/// Why a play recorded and not read back is not proved.
const NOT_READ_BACK: &str = "the play recorded last could not be read back from the record";

/// Why a play read back that disagrees with the media server is not proved.
const DISAGREES: &str =
    "the play recorded last does not hold the account and the title the media server said";

/// Why the record could not be asked.
const UNREADABLE: &str = "the record of viewing could not be read";

/// Why the media server could not be asked.
const SILENT: &str = "the media server did not answer what is playing";

/// What the proof comes to against `sessions`, the media server's answer now: the play the
/// recorder recorded last, read back from the record and held against what the server said
/// of it when it was recorded and, where it still plays, against what it says now.
pub(super) fn held(ctx: &Ctx, recorder: &Recorder, sessions: &[Streaming]) -> Came {
    let Some(last) = &recorder.recorded else {
        return Came::Unproven {
            why: NONE_RECORDED.to_owned(),
        };
    };
    let Some(on) = last.filed.day() else {
        return Came::Unproven {
            why: NOT_READ_BACK.to_owned(),
        };
    };
    let Ok(day) = record::day(ctx, on) else {
        return Came::Unknown {
            why: UNREADABLE.to_owned(),
        };
    };
    let Some(play) = day.plays.get(&last.session) else {
        return Came::Unproven {
            why: NOT_READ_BACK.to_owned(),
        };
    };
    let now = sessions
        .iter()
        .find(|session| session.session == last.session);
    let agrees = |account: Option<&str>, item: Option<&str>| {
        same(play.account.as_deref(), account)
            && same(play.item.as_ref().map(|held| held.id.as_str()), item)
    };
    let held_then = agrees(last.account.as_deref(), last.item.as_deref());
    let held_now =
        now.is_none_or(|said| agrees(Some(said.account.as_str()), Some(said.item.id.as_str())));
    if held_then && held_now {
        Came::Working
    } else {
        Came::Unproven {
            why: DISAGREES.to_owned(),
        }
    }
}

/// Whether what is kept is what was said, where both are.
fn same(kept: Option<&str>, said: Option<&str>) -> bool {
    kept.zip(said).is_none_or(|(kept, said)| kept == said)
}

/// Keep what the proof came to, run now.
///
/// # Errors
///
/// Where it cannot be written.
pub(super) fn kept(ctx: &Ctx, came_to: Came) -> Result<(), Box<Problem>> {
    record::keep_proved(
        ctx,
        &Proved {
            checked: ctx.stamp().seconds(),
            came_to,
        },
    )
}

/// Run the proof now, asking the media server what is playing.
pub(super) async fn proved(ctx: &Ctx, server: Option<&dyn serve::Fills>) -> Came {
    let Ok(recorder) = record::recorder(ctx) else {
        return Came::Unknown {
            why: UNREADABLE.to_owned(),
        };
    };
    let Some(server) = server else {
        return Came::Unknown {
            why: SILENT.to_owned(),
        };
    };
    match server.sessions().await {
        Ok(sessions) => held(ctx, &recorder, &sessions),
        Err(_) => Came::Unknown {
            why: SILENT.to_owned(),
        },
    }
}
