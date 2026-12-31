//! The proof of playback statistics: the play recorded last queried back from the core's own
//! store, by its session id, and held against what the media server said of it.

use lemonfiber_contract::capabilities::media::serve;

use super::super::{Came, Proved};
use super::record::{self, Recorder};
use crate::app::Ctx;
use crate::error::Problem;
use crate::instant::{Instant, DAY};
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
/// of it when it was recorded and, where it still plays, against what it says now. One kept
/// under nobody is read back from the totals it was counted into.
pub(super) fn held(ctx: &Ctx, recorder: &Recorder, sessions: &[Streaming]) -> Came {
    let unproven = |why: &str| Came::Unproven {
        why: why.to_owned(),
    };
    let Some(last) = &recorder.recorded else {
        return unproven(NONE_RECORDED);
    };
    let Some(on) = last.counted.day() else {
        return unproven(NOT_READ_BACK);
    };
    let Ok(day) = record::day(ctx, on) else {
        return Came::Unknown {
            why: UNREADABLE.to_owned(),
        };
    };
    let Some(said) = &last.named else {
        return if day.totals.plays > 0 {
            Came::Working
        } else {
            unproven(NOT_READ_BACK)
        };
    };
    let Some(play) = day.plays.get(&said.row) else {
        return unproven(NOT_READ_BACK);
    };
    let agrees = |account: &str, item: &str| play.account == account && play.item.id == item;
    let now = sessions
        .iter()
        .find(|session| session.session == said.session);
    if agrees(&said.account, &said.item) && now.is_none_or(|now| agrees(&now.account, &now.item.id))
    {
        Came::Working
    } else {
        unproven(DISAGREES)
    }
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

/// Whether the last proof ran longer ago than a day before `now`, so a wake proves it again
/// though nothing plays.
pub(super) fn aged(ctx: &Ctx, now: Instant) -> bool {
    let last = record::proved(ctx).map(|proved| Instant::from_seconds(proved.checked));
    last.is_some_and(|last| now.since(last) >= DAY)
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
