//! Why a change of a kind that is never put back is not, and what to do instead.

use super::{Refusal, Reversal, Standing};

/// Why the ask kept as `kept`, for the rest of what the house held in part, is not removed.
pub(super) fn held_in_part(kept: &str) -> Standing {
    Standing::refused(
        &format!(
            "the ask {kept} was for the rest of what the house held in part, and removing \
             it would take what was held before with it"
        ),
        Some("remove what is not wanted in the curator's own interface"),
    )
}

/// Why a revoke of the device key `name` is not put back.
pub(super) fn device_key_revoked(name: &str) -> Standing {
    Standing::refused(
        &format!(
            "the device key {name} was revoked, and a revoked device key is never made good again"
        ),
        Some("register a new device key from the phone"),
    )
}

/// Why the import of authenticator metadata numbered `serial` is not put back.
pub(super) fn metadata_imported(serial: u64) -> Standing {
    Standing::refused(
        &format!(
            "authenticator metadata numbered {serial} was imported, and an older file would \
             bring back what it changed"
        ),
        Some("import a newer file from the FIDO Alliance's Metadata Service"),
    )
}

/// Why a registration or a removal of the push endpoint `name` is not put back.
pub(super) fn only_the_phone(name: &str) -> Standing {
    Standing::refused(
        &format!("only the phone holds the keys of the push endpoint {name}"),
        Some("turn waking on or off from the phone, or use lemonfiber push-endpoint remove"),
    )
}

/// Why a device `member` let in is not put back: it holds its own session at the media
/// server.
pub(super) fn let_in(member: &str) -> Standing {
    Standing::refused(
        &format!("the device {member} let in holds its own session at the media server"),
        Some(
            format!(
                "sign the device out at the media server, or take {member} out of the \
                 household with lemonfiber remove"
            )
            .as_str(),
        ),
    )
}

/// Why a change to the overlay at `path` is not put back: the file is the operator's.
pub(super) fn the_operators(path: &str) -> Standing {
    Standing::refused(
        &format!("the overlay {path} is the operator's own file, and lemonfiber does not write it"),
        Some("edit the overlay yourself if it should hold something else"),
    )
}

/// A key is revoked because something should stop holding it, and making it good again
/// would hand back exactly what the revoke took away.
pub(super) fn key_revoked(name: &str) -> Standing {
    Standing::refused(
        &format!("the key {name} was revoked, and a revoked key is never made good again"),
        Some("mint a new key for whatever still needs one"),
    )
}

/// A quality sync: what a curator held before it is the community catalogue's to put
/// back, by syncing again.
pub(super) fn synced_again(curator: &str) -> Standing {
    Standing::refused(
        &format!("{curator}'s custom formats and scores are the community catalogue's"),
        Some("sync again: lemonfiber quality sync"),
    )
}

/// Why a replacement of `service`'s internal certificate is not put back: the one it
/// replaced is withdrawn from every holder, so only a further replacement moves it.
pub(super) fn withdrawn_for_good(service: &str) -> Standing {
    Standing::refused(
        &format!(
            "the internal certificate of {service} was replaced, and the one it replaced is \
             withdrawn from every holder"
        ),
        Some("replace it again: lemonfiber credentials --rotate internal-certificate"),
    )
}

/// Why a replacement of the certificate paired phones pin is not put back: its key is
/// gone, and the phones paired since pin the new one.
pub(super) fn repinned_for_good() -> Standing {
    Standing::refused(
        "the certificate paired phones pin was replaced, and the one it replaced was not kept",
        Some("pair each phone again: lemonfiber companion pair"),
    )
}

/// A guard moved onto its plugin: the release that moved it no longer configures the
/// stack's own service, so putting the move back would leave the guard standing nowhere.
pub(super) fn moved_for_good(service: &str, release: &str) -> Standing {
    Standing {
        reversal: Reversal::None,
        refusal: Some(Refusal {
            because: format!(
                "lemonfiber {release} moved {service} onto its plugin as that release ships it, \
                 for good, and what it ran as before is no longer configured"
            ),
            instead: Some(format!(
                "leave {service} on its plugin, or choose another filler for its capability"
            )),
            code: Some(crate::error::codes::undo::MOVED_FOR_GOOD),
        }),
    }
}

/// Why the file at `path` library cleanup deleted is not put back: the core holds no copy.
pub(super) fn cleaned(path: &str) -> Standing {
    Standing::refused(
        &format!("library cleanup deleted the file {path}, and nothing keeps a copy of it"),
        Some("ask for the title again through the request service, which fetches it again"),
    )
}

/// Why the files of `title` an undo had deleted are not put back: the core holds no copy.
pub(super) fn deleted(title: &str) -> Standing {
    Standing::refused(
        &format!("the files of {title} were deleted, and nothing keeps a copy of them"),
        Some("ask for the title again, which fetches it again"),
    )
}
