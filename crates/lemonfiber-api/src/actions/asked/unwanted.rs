//! Whether an action was given an argument its command has nowhere to put.
//!
//! Apart from the lists it reads, in [`super::takers`], because the two grow for
//! different reasons: a list is a statement about one argument, and this is the one
//! table that holds every argument the carrier knows against them.

use super::takers::{
    TAKES_ADDRESS, TAKES_AGREED, TAKES_AGREEMENT, TAKES_ALLOWANCE, TAKES_APPROVALS, TAKES_APPROVED,
    TAKES_ARCHIVE, TAKES_BACKENDS, TAKES_BUNDLING, TAKES_CAPABILITY, TAKES_CHECK, TAKES_CODE,
    TAKES_CONSENT, TAKES_CREDENTIAL, TAKES_DECLINED, TAKES_DEVICE, TAKES_DISRUPTION,
    TAKES_DOWNLOAD, TAKES_FILTER, TAKES_FOLDER, TAKES_FORMS, TAKES_HIDDEN, TAKES_INTERRUPTING,
    TAKES_ITEM, TAKES_ITEM_ID, TAKES_KEPT, TAKES_KEY, TAKES_LANGUAGE, TAKES_LEAVING, TAKES_LINE,
    TAKES_LOST, TAKES_MEDIA_TYPE, TAKES_NAME, TAKES_NARROWING, TAKES_NOW, TAKES_PASS,
    TAKES_PASSWORD, TAKES_PLUGIN, TAKES_POLICY, TAKES_PRESET, TAKES_PROGRESS, TAKES_REASON,
    TAKES_RECIPE, TAKES_REQUEST, TAKES_RUN, TAKES_SECRET, TAKES_SELECTING, TAKES_SERVER_PASSWORD,
    TAKES_SERVICE, TAKES_SERVICES, TAKES_SETTINGS, TAKES_SHARING, TAKES_SOURCE, TAKES_START_OVER,
    TAKES_STREAM, TAKES_TERM, TAKES_TIER, TAKES_TITLE, TAKES_TRACKER, TAKES_UNSEEN, TAKES_VALUE,
    TAKES_VALUES, TAKES_WAITING, TAKES_WISH, TAKES_WITH_CODE,
};
use super::Arguments;
use crate::actions::Refused;
use lemonfiber_core::app::Waiting;
use lemonfiber_core::bundle::Filenames;
use lemonfiber_core::update::run::Interrupting;

/// One argument the carrier holds, the actions whose command has somewhere to put it,
/// and whether a request gave it.
pub(crate) struct Taken {
    /// Its name, as a request body spells it.
    pub(crate) name: &'static str,
    /// Every action whose command carries it.
    pub(crate) takers: &'static [&'static str],
    /// Whether a request gave it, rather than leaving it at what giving nothing reads as.
    pub(crate) given: fn(&Arguments) -> bool,
}

/// Every argument the carrier holds, against the actions that take it.
///
/// The one table both questions are asked of: whether an action was given something
/// its command has nowhere to put, and which arguments the contract lists an action as
/// taking.
pub(crate) const TAKEN: &[Taken] = &[
    Taken {
        name: "forms",
        takers: TAKES_FORMS,
        given: |arguments| !arguments.forms.is_empty(),
    },
    Taken {
        name: "services",
        takers: TAKES_SERVICES,
        given: |arguments| !arguments.services.is_empty(),
    },
    Taken {
        name: "wait",
        takers: TAKES_WAITING,
        given: |arguments| matches!(arguments.wait, Waiting::ForTheDownloads),
    },
    Taken {
        name: "interrupt",
        takers: TAKES_INTERRUPTING,
        given: |arguments| matches!(arguments.interrupt, Interrupting::TheDownloads),
    },
    Taken {
        name: "service",
        takers: TAKES_SERVICE,
        given: |arguments| arguments.service.is_some(),
    },
    Taken {
        name: "key",
        takers: TAKES_KEY,
        given: |arguments| arguments.key.is_some(),
    },
    Taken {
        name: "secret",
        takers: TAKES_SECRET,
        given: |arguments| arguments.secret.is_some(),
    },
    Taken {
        name: "value",
        takers: TAKES_VALUE,
        given: |arguments| arguments.value.is_some(),
    },
    Taken {
        name: "values",
        takers: TAKES_VALUES,
        given: |arguments| !arguments.values.is_empty(),
    },
    Taken {
        name: "settings",
        takers: TAKES_SETTINGS,
        given: |arguments| !arguments.settings.is_empty(),
    },
    Taken {
        name: "preset",
        takers: TAKES_PRESET,
        given: |arguments| arguments.preset.is_some(),
    },
    Taken {
        name: "media_type",
        takers: TAKES_MEDIA_TYPE,
        given: |arguments| arguments.media_type.is_some(),
    },
    Taken {
        name: "item_id",
        takers: TAKES_ITEM_ID,
        given: |arguments| arguments.item_id.is_some(),
    },
    Taken {
        name: "language",
        takers: TAKES_LANGUAGE,
        given: |arguments| arguments.language.is_some(),
    },
    Taken {
        name: "code",
        takers: TAKES_CODE,
        given: |arguments| arguments.code.is_some(),
    },
    Taken {
        name: "archive",
        takers: TAKES_ARCHIVE,
        given: |arguments| arguments.archive.is_some(),
    },
    Taken {
        name: "at",
        takers: TAKES_RUN,
        given: |arguments| arguments.at.is_some(),
    },
    Taken {
        name: "now",
        takers: TAKES_NOW,
        given: |arguments| arguments.now.at_once(),
    },
    Taken {
        name: "name",
        takers: TAKES_NAME,
        given: |arguments| arguments.name.is_some(),
    },
    Taken {
        name: "device",
        takers: TAKES_DEVICE,
        given: |arguments| arguments.device.is_some(),
    },
    Taken {
        name: "id",
        takers: TAKES_TITLE,
        given: |arguments| arguments.id.is_some(),
    },
    Taken {
        name: "kind",
        takers: TAKES_WISH,
        given: |arguments| arguments.kind.is_some(),
    },
    Taken {
        name: "seasons",
        takers: TAKES_WISH,
        given: |arguments| !arguments.seasons.is_empty(),
    },
    Taken {
        name: "backends",
        takers: TAKES_BACKENDS,
        given: |arguments| !arguments.backends.is_empty(),
    },
    Taken {
        name: "unit",
        takers: TAKES_WISH,
        given: |arguments| arguments.unit.is_some(),
    },
    Taken {
        name: "found",
        takers: TAKES_WISH,
        given: |arguments| arguments.found.is_some(),
    },
    Taken {
        name: "position",
        takers: TAKES_PROGRESS,
        given: |arguments| arguments.position.is_some(),
    },
    Taken {
        name: "ended",
        takers: TAKES_PROGRESS,
        given: |arguments| arguments.ended.is_some(),
    },
    Taken {
        name: "stream",
        takers: TAKES_STREAM,
        given: |arguments| arguments.stream.is_some(),
    },
    Taken {
        name: "stop",
        takers: TAKES_STREAM,
        given: |arguments| arguments.stop.is_some(),
    },
    Taken {
        name: "pass",
        takers: TAKES_PASS,
        given: |arguments| arguments.pass.is_some(),
    },
    Taken {
        name: "password",
        takers: TAKES_PASSWORD,
        given: |arguments| arguments.password.is_some(),
    },
    Taken {
        name: "names",
        takers: TAKES_LEAVING,
        given: |arguments| !arguments.names.is_empty(),
    },
    Taken {
        name: "forget",
        takers: TAKES_LEAVING,
        given: |arguments| arguments.forget.is_some(),
    },
    Taken {
        name: "address",
        takers: TAKES_ADDRESS,
        given: |arguments| arguments.address.is_some(),
    },
    Taken {
        name: "household_address",
        takers: TAKES_ADDRESS,
        given: |arguments| arguments.household_address.is_some(),
    },
    Taken {
        name: "certificate",
        takers: TAKES_ADDRESS,
        given: |arguments| arguments.certificate.is_some(),
    },
    Taken {
        name: "agree_start_over",
        takers: TAKES_START_OVER,
        given: |arguments| arguments.agree_start_over.is_some(),
    },
    Taken {
        name: "folder_there",
        takers: TAKES_FOLDER,
        given: |arguments| arguments.folder_there.is_some(),
    },
    Taken {
        name: "server_password",
        takers: TAKES_SERVER_PASSWORD,
        given: |arguments| arguments.server_password.is_some(),
    },
    Taken {
        name: "libraries",
        takers: TAKES_ALLOWANCE,
        given: |arguments| !arguments.libraries.is_empty(),
    },
    Taken {
        name: "age_limit",
        takers: TAKES_ALLOWANCE,
        given: |arguments| arguments.age_limit.is_some(),
    },
    Taken {
        name: "unrated",
        takers: TAKES_ALLOWANCE,
        given: |arguments| arguments.unrated.is_some(),
    },
    Taken {
        name: "with_code",
        takers: TAKES_WITH_CODE,
        given: |arguments| arguments.with_code.too(),
    },
    Taken {
        name: "lost",
        takers: TAKES_LOST,
        given: |arguments| arguments.lost.is_lost(),
    },
    Taken {
        name: "repoint",
        takers: TAKES_ARCHIVE,
        given: |arguments| arguments.repoint,
    },
    Taken {
        name: "write",
        takers: TAKES_BUNDLING,
        given: |arguments| arguments.write,
    },
    Taken {
        name: "logs",
        takers: TAKES_BUNDLING,
        given: |arguments| arguments.logs.is_some(),
    },
    Taken {
        name: "filenames",
        takers: TAKES_BUNDLING,
        given: |arguments| matches!(arguments.filenames, Filenames::Shown),
    },
    Taken {
        name: "reveal",
        takers: TAKES_BUNDLING,
        given: |arguments| !arguments.reveal.is_empty(),
    },
    Taken {
        name: "tail",
        takers: TAKES_SELECTING,
        given: |arguments| arguments.tail.is_some(),
    },
    Taken {
        name: "severity",
        takers: TAKES_SELECTING,
        given: |arguments| arguments.severity.is_some(),
    },
    Taken {
        name: "text",
        takers: TAKES_SELECTING,
        given: |arguments| arguments.text.is_some(),
    },
    Taken {
        name: "only",
        takers: TAKES_NARROWING,
        given: |arguments| arguments.only.is_some(),
    },
    Taken {
        name: "check",
        takers: TAKES_CHECK,
        given: |arguments| arguments.check.is_some(),
    },
    Taken {
        name: "disruptive",
        takers: TAKES_DISRUPTION,
        given: |arguments| arguments.disruptive.included(),
    },
    Taken {
        name: "offer",
        takers: TAKES_CONSENT,
        given: |arguments| arguments.offer.is_some(),
    },
    Taken {
        name: "agreed",
        takers: TAKES_AGREED,
        given: |arguments| !arguments.agreed.is_empty(),
    },
    Taken {
        name: "confirm",
        takers: TAKES_AGREEMENT,
        given: |arguments| arguments.confirm,
    },
    Taken {
        name: "item",
        takers: TAKES_ITEM,
        given: |arguments| arguments.item.is_some(),
    },
    Taken {
        name: "term",
        takers: TAKES_TERM,
        given: |arguments| arguments.term.is_some(),
    },
    Taken {
        name: "season",
        takers: TAKES_TERM,
        given: |arguments| arguments.season.is_some(),
    },
    Taken {
        name: "download",
        takers: TAKES_DOWNLOAD,
        given: |arguments| arguments.download.is_some(),
    },
    Taken {
        name: "policy",
        takers: TAKES_POLICY,
        given: |arguments| arguments.policy.is_some(),
    },
    Taken {
        name: "requests",
        takers: TAKES_POLICY,
        given: |arguments| arguments.requests.is_some(),
    },
    Taken {
        name: "days",
        takers: TAKES_POLICY,
        given: |arguments| arguments.days.is_some(),
    },
    Taken {
        name: "request",
        takers: TAKES_REQUEST,
        given: |arguments| arguments.request.is_some(),
    },
    Taken {
        name: "reason",
        takers: TAKES_REASON,
        given: |arguments| arguments.reason.is_some(),
    },
    Taken {
        name: "capability",
        takers: TAKES_CAPABILITY,
        given: |arguments| arguments.capability.is_some(),
    },
    Taken {
        name: "plugin",
        takers: TAKES_PLUGIN,
        given: |arguments| arguments.plugin.is_some(),
    },
    Taken {
        name: "credential",
        takers: TAKES_CREDENTIAL,
        given: |arguments| arguments.credential.is_some(),
    },
    Taken {
        name: "recipe",
        takers: TAKES_RECIPE,
        given: |arguments| arguments.recipe.is_some(),
    },
    Taken {
        name: "source",
        takers: TAKES_SOURCE,
        given: |arguments| arguments.source.is_some(),
    },
    Taken {
        name: "signers",
        takers: TAKES_SOURCE,
        given: |arguments| !arguments.signers.is_empty(),
    },
    Taken {
        name: "approved",
        takers: TAKES_APPROVALS,
        given: |arguments| !arguments.approved.is_empty(),
    },
    Taken {
        name: "declined",
        takers: TAKES_DECLINED,
        given: |arguments| !arguments.declined.is_empty(),
    },
    Taken {
        name: "inputs",
        takers: TAKES_APPROVED,
        given: |arguments| !arguments.inputs.is_empty(),
    },
    Taken {
        name: "tier",
        takers: TAKES_TIER,
        given: |arguments| arguments.tier.is_some(),
    },
    Taken {
        name: "unseen",
        takers: TAKES_UNSEEN,
        given: |arguments| arguments.unseen.is_some(),
    },
    Taken {
        name: "kept",
        takers: TAKES_KEPT,
        given: |arguments| arguments.kept.is_some(),
    },
    Taken {
        name: "down",
        takers: TAKES_SHARING,
        given: |arguments| arguments.down.is_some(),
    },
    Taken {
        name: "up",
        takers: TAKES_SHARING,
        given: |arguments| arguments.up.is_some(),
    },
    Taken {
        name: "active",
        takers: TAKES_SHARING,
        given: |arguments| arguments.active.is_some(),
    },
    Taken {
        name: "line",
        takers: TAKES_LINE,
        given: |arguments| arguments.line.is_some(),
    },
    Taken {
        name: "tracker",
        takers: TAKES_TRACKER,
        given: |arguments| arguments.tracker.is_some(),
    },
    Taken {
        name: "filter",
        takers: TAKES_FILTER,
        given: |arguments| arguments.filter.is_some(),
    },
    Taken {
        name: "hidden",
        takers: TAKES_HIDDEN,
        given: |arguments| arguments.hidden.is_some(),
    },
    Taken {
        name: "cap",
        takers: TAKES_SHARING,
        given: |arguments| arguments.cap.is_some(),
    },
    Taken {
        name: "exceeded",
        takers: TAKES_SHARING,
        given: |arguments| arguments.exceeded.is_some(),
    },
    Taken {
        name: "unrestricted_for",
        takers: TAKES_SHARING,
        given: |arguments| arguments.unrestricted_for.is_some(),
    },
];

/// The argument this action's command has nowhere to put, where one was given.
///
/// Only for a name this surface offers — a name it does not offer is absent before
/// it is anything else, and saying what its arguments should have been would be
/// answering about an action that does not exist.
pub(crate) fn unwanted(action: &str, given: &Arguments, offered: &[&str]) -> Option<Refused> {
    if !offered.contains(&action) {
        return None;
    }
    TAKEN
        .iter()
        .find(|taken| (taken.given)(given) && !taken.takers.contains(&action))
        .map(|taken| Refused::Unwanted {
            action: action.to_owned(),
            argument: taken.name.to_owned(),
        })
}
