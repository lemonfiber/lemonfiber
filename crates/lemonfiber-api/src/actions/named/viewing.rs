//! The requests a member's own client makes when they sit down to watch.
//!
//! Apart from the table that names the rest because each is a member's: a grant for a
//! device to play on their account, how far they got, a channel's live stream, a title
//! played in their browser, a subtitle flagged as wrong, the code another device shows
//! approved and their client saying it is in use. A member's request is narrowed to them
//! whatever it names; the operator names the member, and naming nobody is refused by the
//! core, which knows who is in the household.

use lemonfiber_core::app::{Command, Live, PlayFrom, Shown, Viewing};
use lemonfiber_core::ports::service::HowFar;

use crate::actions::{Arguments, Handed, Refused};

/// The requests this file answers.
const ADDRESSED: [&str; 7] = [
    "grant",
    "watched",
    "tune",
    "play",
    "subtitle-flag",
    "device-approve",
    "spoke",
];

/// Whether this action is one of them.
#[must_use]
pub(super) fn about_viewing(action: &str) -> bool {
    ADDRESSED.contains(&action)
}

/// A pair of arguments that names two requests of one of them at once: a channel and a
/// stream to tune, a channel and a stop, a browser's device and a stream to tune, or a
/// device and a pass to play on.
pub(super) fn alongside(action: &str, given: &Arguments) -> Option<Refused> {
    let (argument, alongside) = match action {
        "tune" if given.id.is_some() && given.stream.is_some() => ("id", "stream"),
        "tune" if given.id.is_some() && given.stop == Some(true) => ("id", "stop"),
        "tune" if given.device.is_some() && given.stream.is_some() => ("device", "stream"),
        "play" if given.device.is_some() && given.pass.is_some() => ("device", "pass"),
        _ => return None,
    };
    Some(Refused::Together {
        action: action.to_owned(),
        argument: argument.to_owned(),
        alongside: alongside.to_owned(),
    })
}

/// The command one of them names, or why it names none.
pub(super) fn asked_for(action: &str, given: Arguments) -> Result<Command, Refused> {
    let Arguments {
        name,
        device,
        id,
        position,
        ended,
        stream,
        stop,
        pass,
        language,
        code,
        ..
    } = given;
    let member = name.unwrap_or_default();
    let missing = |argument: &str| Refused::Missing {
        action: action.to_owned(),
        argument: argument.to_owned(),
    };
    let viewing = match action {
        "grant" => Viewing::Grant {
            member,
            device: device.ok_or_else(|| missing("device"))?,
        },
        "tune" => Viewing::Tune {
            member,
            live: match (id, device, stream, stop.unwrap_or(false)) {
                (Some(channel), Some(device), _, _) => Live::OpenInBrowser { channel, device },
                (Some(channel), None, _, _) => Live::Open(channel),
                (None, _, Some(stream), false) => Live::Renew(stream),
                (None, _, Some(stream), true) => Live::Stop(stream),
                (None, _, None, _) => return Err(missing("id")),
            },
        },
        "play" => Viewing::Play {
            member,
            id: id.ok_or_else(|| missing("id"))?,
            from: match (device, pass) {
                (Some(device), _) => PlayFrom::Device(device),
                (None, Some(Handed(pass))) => PlayFrom::Pass(pass),
                (None, None) => return Err(missing("device")),
            },
        },
        "subtitle-flag" => Viewing::FlagSubtitle {
            member,
            id: id.ok_or_else(|| missing("id"))?,
            language: language.ok_or_else(|| missing("language"))?,
        },
        "device-approve" => Viewing::ApproveDevice {
            member,
            code: code
                .map(|Handed(code)| Shown(code))
                .ok_or_else(|| missing("code"))?,
        },
        "spoke" => Viewing::Spoke { member },
        _ => Viewing::Watched {
            member,
            id: id.ok_or_else(|| missing("id"))?,
            how_far: HowFar {
                position: position.ok_or_else(|| missing("position"))?,
                ended: ended.unwrap_or(false),
            },
        },
    };
    Ok(Command::Viewing(viewing))
}
