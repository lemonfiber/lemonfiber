//! What a change to a setting is refused with, and what of it asks a service first.

use std::collections::BTreeMap;

use futures_util::future::OptionFuture;

use crate::app::Ctx;
use crate::error::codes::setting::{ALREADY_HOLDS, OWNER_SET_UP, SETTINGS_MOVED};
use crate::error::{Problem, Remedy, State};
use crate::model::SettingChange;

/// Whether the request service says it is already set up; not where there is none or it
/// cannot be asked, since one that never answered was never set up by lemonfiber.
pub(super) async fn set_up(ctx: &Ctx, manifest: &lemonfiber_manifest::Manifest) -> bool {
    let fillers = crate::app::targets::fillers_here(ctx, manifest);
    let asked = crate::app::targets::request_service(&fillers)
        .map(|asked| crate::app::targets::requests_as_owner(ctx, asked));
    let requests = OptionFuture::from(asked).await.flatten();
    let initialized = OptionFuture::from(requests.as_ref().map(|one| one.initialized())).await;
    initialized.is_some_and(|answer| answer.unwrap_or(false))
}

/// The refusal of entering or leaving `owner` for a request service already set up.
pub(super) fn owner_set_up() -> Problem {
    Problem::new(
        OWNER_SET_UP,
        format!(
            "{} cannot enter or leave owner for a request service already set up",
            crate::plex_link::SETTING
        ),
        "The request service keeps the Plex account it was set up with as its owner, and \
         lemonfiber never sets it up again, so nothing was changed.",
        Remedy::new("Keep the mode, or move between managed and fronted, which share an owner"),
    )
    .in_state(State::Guided)
}

/// `asked` holds already what it asks for.
pub(super) fn already(asked: &BTreeMap<&str, Option<&str>>) -> Problem {
    let settings = asked.keys().copied().collect::<Vec<_>>().join(" and ");
    let holds = if asked.len() > 1 { "hold" } else { "holds" };
    let summary = if asked.values().any(Option::is_some) {
        format!("{settings} already {holds} that")
    } else {
        format!("{settings} {holds} no value of yours to take away")
    };
    Problem::new(
        ALREADY_HOLDS,
        summary,
        "Nothing was changed, and nothing needed to be.",
        Remedy::new("See what each setting holds").with_detail("lemonfiber settings"),
    )
    .in_state(State::Guided)
}

/// An answer to another offer than `standing`, `moved` naming each part that differs.
pub(super) fn offer_moved(moved: &[&str], standing: &SettingChange) -> Problem {
    let settings = standing.settings.iter().map(|one| one.setting.as_str());
    let setting = settings
        .chain(standing.secrets.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join(" and ");
    let refusal = Problem::new(
        SETTINGS_MOVED,
        format!("That change was agreed to against a different reading of {setting}"),
        format!(
            "Since it was read, {} changed, so nothing was changed. Agreeing to it now would \
             be agreeing to something nobody saw.",
            moved.join(" and ")
        ),
        Remedy::new("Read the change again, and answer the name it prints")
            .with_detail(format!("the offer standing now is {}", standing.agreement)),
    )
    .in_state(State::Guided);
    match &standing.unrestarted {
        Some(unread) => refusal.with_detail(unread),
        None => refusal,
    }
}
