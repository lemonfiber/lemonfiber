//! Where a member's own requests carry what they were given.

use super::super::acting::{DEVICE, POSITION, SEASON, TITLE};
use lemonfiber_api::actions::{Arguments, Handed};
use lemonfiber_core::app::{Automating, CleanupAction, Command, Live, PlayFrom, Viewing, Wishing};
use lemonfiber_core::notify::configuring::Asked as Notifying;
use lemonfiber_core::ports::media::Kind;
use lemonfiber_core::push::run::Asked as Pushing;

pub(super) fn give_device(given: &mut Arguments) {
    given.device = Some(DEVICE.to_owned());
}

/// Whether the command has the device a grant, a browser's play or a channel opened for a
/// browser opens a session for in it.
pub(super) fn carries_device(command: &Command) -> bool {
    matches!(command, Command::Viewing(Viewing::Grant { device, .. }) if device == DEVICE)
        || matches!(command, Command::Viewing(Viewing::Play {
            from: PlayFrom::Device(device),
            ..
        }) if device == DEVICE)
        || matches!(command, Command::Viewing(Viewing::Tune {
            live: Live::OpenInBrowser { device, .. },
            ..
        }) if device == DEVICE)
}

/// A live stream an earlier answer named.
const STREAM: &str = "ls1";

pub(super) fn give_stream(given: &mut Arguments) {
    given.stream = Some(STREAM.to_owned());
}

/// Whether the command renews the live stream named.
pub(super) fn carries_stream(command: &Command) -> bool {
    matches!(command, Command::Viewing(Viewing::Tune {
        live: Live::Renew(stream),
        ..
    }) if stream == STREAM)
}

pub(super) fn give_stop(given: &mut Arguments) {
    given.stop = Some(true);
}

/// Whether the command closes a live stream.
pub(super) fn carries_stop(command: &Command) -> bool {
    matches!(
        command,
        Command::Viewing(Viewing::Tune {
            live: Live::Stop(_),
            ..
        })
    )
}

/// A pass a browser holds.
const PASS: &str = "bm9uY2U.1800000300.c2VhbGVk";

pub(super) fn give_pass(given: &mut Arguments) {
    given.pass = Some(Handed(PASS.to_owned()));
}

/// Whether the command holds the pass a browser handed back.
pub(super) fn carries_pass(command: &Command) -> bool {
    matches!(command, Command::Viewing(Viewing::Play {
        from: PlayFrom::Pass(pass),
        ..
    }) if pass == PASS)
}

pub(super) fn give_title(given: &mut Arguments) {
    given.id = Some(TITLE.to_owned());
}

/// Whether the command has the title a player reported on, a member asked for, the wake
/// a phone confirms, or the cleanup plan the operator applies, in it.
pub(super) fn carries_title(command: &Command) -> bool {
    matches!(command, Command::Viewing(Viewing::Watched { id, .. }) if id == TITLE)
        || matches!(command, Command::Viewing(Viewing::Play { id, .. }) if id == TITLE)
        || matches!(command, Command::Viewing(Viewing::FlagSubtitle { id, .. }) if id == TITLE)
        || matches!(command, Command::Viewing(Viewing::Tune {
            live: Live::Open(id) | Live::OpenInBrowser { channel: id, .. },
            ..
        }) if id == TITLE)
        || matches!(command, Command::Wish(Wishing::Ask { wish, .. }) if wish.id == TITLE)
        || matches!(command, Command::PushEndpoints(Pushing::Woken { id, .. }) if id == TITLE)
        || matches!(
            command,
            Command::Automations(Automating::Cleanup(CleanupAction::Apply { id })) if id == TITLE
        )
        || super::automating::filter_named(command) == Some(TITLE)
}

pub(super) fn give_language(given: &mut Arguments) {
    given.language = Some("nl".to_owned());
}

/// Whether the command has the language of the subtitle flagged in it.
pub(super) fn carries_language(command: &Command) -> bool {
    matches!(command, Command::Viewing(Viewing::FlagSubtitle { language, .. }) if language == "nl")
}

/// A code another device's own app shows.
const SHOWN: &str = "482913";

pub(super) fn give_code(given: &mut Arguments) {
    given.code = Some(Handed(SHOWN.to_owned()));
}

/// Whether the command has the code another device shows in it.
pub(super) fn carries_code(command: &Command) -> bool {
    matches!(command, Command::Viewing(Viewing::ApproveDevice { code, .. }) if code.0 == SHOWN)
}

pub(super) fn give_backends(given: &mut Arguments) {
    given.backends = vec!["another-way".to_owned()];
}

/// Whether the command has the ways to be told a member chose in it.
pub(super) fn carries_backends(command: &Command) -> bool {
    matches!(command, Command::Notify(Notifying::Choose { backends, .. })
        if backends == &["another-way".to_owned()])
}

pub(super) fn give_kind(given: &mut Arguments) {
    given.kind = Some("movies".to_owned());
}

/// Whether the command has the kind of title a member asked for in it, and not the kind
/// every action is given by default.
pub(super) fn carries_kind(command: &Command) -> bool {
    matches!(command, Command::Wish(Wishing::Ask { wish, .. }) if wish.kind == Kind::Movies)
}

pub(super) fn give_unit(given: &mut Arguments) {
    if given.kind.is_some() {
        given.kind = Some("music".to_owned());
        given.seasons = Vec::new();
    }
    given.unit = Some("artist".to_owned());
}

/// Whether the command asks for the unit of music a member named.
pub(super) fn carries_unit(command: &Command) -> bool {
    matches!(
        command,
        Command::Wish(Wishing::Collect {
            unit: lemonfiber_core::collected::Unit::Music(
                lemonfiber_core::ports::service::MusicUnit::Artist
            ),
            ..
        })
    )
}

pub(super) fn give_seasons(given: &mut Arguments) {
    given.seasons = vec![SEASON + 1];
}

/// Whether the command has the seasons a member asked for in it.
pub(super) fn carries_seasons(command: &Command) -> bool {
    matches!(command, Command::Wish(Wishing::Ask { wish, .. }) if wish.seasons == [SEASON + 1])
}

pub(super) fn give_found(given: &mut Arguments) {
    given.found = Some("another-token".to_owned());
}

/// Whether the command has the token a member's search vouched for the title with in it.
pub(super) fn carries_found(command: &Command) -> bool {
    matches!(command, Command::Wish(Wishing::Ask { found, .. }) if found.as_deref() == Some("another-token"))
}

pub(super) fn give_position(given: &mut Arguments) {
    given.position = Some(POSITION + 1);
}

/// Whether the command has how far the member got in it.
pub(super) fn carries_position(command: &Command) -> bool {
    matches!(command, Command::Viewing(Viewing::Watched { how_far, .. })
        if how_far.position == POSITION + 1)
}

pub(super) fn give_ended(given: &mut Arguments) {
    given.ended = Some(true);
}

/// Whether the command has that the member finished it in it.
pub(super) fn carries_ended(command: &Command) -> bool {
    matches!(command, Command::Viewing(Viewing::Watched { how_far, .. }) if how_far.ended)
}
