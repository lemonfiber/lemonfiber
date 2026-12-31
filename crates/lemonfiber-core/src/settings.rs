pub(crate) mod answering;
pub(crate) mod before;
mod changing;
pub(crate) mod choosing;
mod entering;
pub(crate) mod fences;
pub(crate) mod files;
pub(crate) mod filing;
mod following;
mod forming;
pub(crate) mod kept;
pub(crate) mod legacy;
mod listing;
pub(crate) mod opening;
pub(crate) mod own;
pub(crate) mod readers;
mod recorded;
mod renaming;
mod resolved;
pub(crate) mod restarting;
pub(crate) mod run;
mod secrets;
pub(crate) mod store;
pub(crate) mod typed;
pub(crate) mod undoing;
mod view;
pub(crate) mod waiting;

pub(crate) use files::{text, written};
pub(crate) use resolved::{holding, Resolved, OPERATOR_KEYS};
pub(crate) use restarting::{
    beside, fallen, paused, restarted_where_running, resumed, running, starting, unknowing, unread,
    unrisen, unseen,
};
pub(crate) use secrets::keyed::UNMATCHED;
pub(crate) use secrets::{
    dropped, filed, kept, keyed_at, lapsing, refused, taken, waking_key, Keeping, Secrets, Source,
};
pub(crate) use store::Settings;
pub(crate) use view::Stores;
pub(crate) use waiting::held_back;

use crate::app::Ctx;
use crate::config::paths::{SECRETS, SETTINGS};
use crate::plugin::Installed;

pub(crate) const OPERATION: &str = "settings";

/// Every refusal a change to a setting, or a secret entered, answers with before it is
/// weighed.
pub const REFUSALS: [crate::error::Code; 12] = [
    crate::error::codes::setting::NO_SUCH_SETTING,
    crate::error::codes::setting::A_SECRET,
    crate::error::codes::setting::TAKEN_ELSEWHERE,
    crate::error::codes::setting::UNWRITABLE_VALUE,
    crate::error::codes::setting::ALREADY_HOLDS,
    crate::error::codes::setting::OUTSIDE_ITS_CHOICES,
    crate::error::codes::setting::OWNER_SET_UP,
    crate::error::codes::setting::NO_SUCH_SECRET,
    crate::error::codes::setting::NOT_ENTERED,
    crate::error::codes::setting::SECRET_HELD,
    crate::error::codes::setting::NOT_WAITED_FOR,
    crate::error::codes::setting::UNWRITABLE_SECRET,
];

pub(crate) fn named(namespace: &str, id: &str) -> String {
    format!(
        "{namespace}{}{id}",
        lemonfiber_manifest::container::NAMESPACED
    )
}

pub(crate) fn is_named(name: &str) -> bool {
    name.contains(lemonfiber_manifest::container::NAMESPACED)
}

pub(crate) fn is_stored(name: &str) -> bool {
    is_named(name)
        || crate::outbound::behalf::switched(name).is_some()
        || own::is_core(name)
        || (lemonfiber_manifest::container::PUBLISHED.contains(&name)
            && published_from(name).is_none())
}

/// The name a core-published setting is held under, where it is held under another.
pub(crate) fn published_from(name: &str) -> Option<&'static str> {
    own::PUBLISHED_FROM
        .iter()
        .find(|(published, _)| *published == name)
        .map(|(_, held)| *held)
}

/// What a setting the core publishes from another holds where nothing is recorded, which is
/// what a service reading it is given in place of the default its manifest declares.
pub(crate) fn published_unset(name: &str) -> Option<&'static str> {
    match name {
        lemonfiber_manifest::container::TIMEZONE => Some(crate::config::DEFAULT_ZONE),
        lemonfiber_manifest::container::LOCALE => Some(crate::locale::DEFAULT),
        _ => None,
    }
}

pub(crate) fn in_namespace(name: &str, namespace: &str) -> bool {
    name.split_once(lemonfiber_manifest::container::NAMESPACED)
        .is_some_and(|(space, _)| space == namespace)
}

pub(crate) fn secrets_at(ctx: &Ctx) -> Option<std::path::PathBuf> {
    ctx.settings
        .env_file
        .as_deref()
        .map(|env| env.with_file_name(SECRETS))
}

/// Where the dashboard's search box sends a search: the address recorded, or the default
/// where none is.
///
/// # Errors
///
/// Why the address recorded is not one, naming the setting.
pub(crate) fn dashboard_search(ctx: &Ctx) -> Result<String, String> {
    let recorded = recorded::Recorded::of(ctx);
    let Some(value) = recorded.value(own::DASHBOARD_SEARCH) else {
        return Ok(own::DEFAULT_SEARCH.to_owned());
    };
    own::refusal(own::DASHBOARD_SEARCH, value).map_or_else(|| Ok(value.to_owned()), Err)
}

/// How many hours from now the live TV guide answers across: the number recorded, or the
/// default where none is or what is recorded is not one.
pub(crate) fn guide_hours(ctx: &Ctx) -> u32 {
    recorded::Recorded::of(ctx)
        .value(own::GUIDE_HOURS)
        .and_then(|value| own::guide_hours(value).ok())
        .unwrap_or(own::DEFAULT_GUIDE_HOURS)
}

/// Whether a quality sync removes each custom format a curator holds that the preset does not
/// name: as recorded, or off where nothing is or what is recorded is neither on nor off.
pub(crate) fn quality_prune(ctx: &Ctx) -> bool {
    recorded::Recorded::of(ctx)
        .value(own::QUALITY_PRUNE)
        .and_then(|value| own::switched(own::QUALITY_PRUNE, value).ok())
        .unwrap_or(own::DEFAULT_QUALITY_PRUNE)
}

/// Whether a browser may be woken through its vendor's push service: as recorded, or off
/// where nothing is or what is recorded is neither on nor off.
pub(crate) fn browser_push(ctx: &Ctx) -> bool {
    recorded::Recorded::of(ctx)
        .value(own::BROWSER_PUSH)
        .and_then(|value| own::switched(own::BROWSER_PUSH, value).ok())
        .unwrap_or(own::DEFAULT_BROWSER_PUSH)
}

/// The household's subtitle language profile: the codes recorded, in their order, or none
/// where nothing is or what is recorded is not one.
pub(crate) fn subtitle_languages(ctx: &Ctx) -> crate::ports::service::SubtitleLanguages {
    crate::ports::service::SubtitleLanguages {
        codes: recorded::Recorded::of(ctx)
            .value(own::SUBTITLE_LANGUAGES)
            .and_then(|value| own::subtitle_languages(value).ok())
            .unwrap_or_default(),
    }
}

/// The subtitle providers needing an account that the operator opted into: the names
/// recorded, or none where nothing is or what is recorded is not a list of them.
pub(crate) fn subtitle_providers(ctx: &Ctx) -> Vec<String> {
    recorded::Recorded::of(ctx)
        .value(own::SUBTITLE_PROVIDERS)
        .and_then(|value| own::subtitle_providers(value).ok())
        .unwrap_or_default()
}

/// What is recorded under `name`, or none where nothing is.
///
/// # Errors
///
/// Why it is not known: the settings are there and cannot be read.
fn known(ctx: &Ctx, name: &str) -> Result<Option<String>, String> {
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return Ok(None);
    };
    let settings = store::Settings::at(&env.with_file_name(SETTINGS));
    let settings = settings.map_err(|failure| crate::error::Diagnose::problem(&failure).summary)?;
    let planned = || ctx.dry_run.then(|| recorded_value(ctx, name)).flatten();
    Ok(settings.value(name).map(str::to_owned).or_else(planned))
}

/// The indexers the operator keeps out of cross-seeding: the names recorded, or none where
/// nothing is.
///
/// # Errors
///
/// Why they are not known: what is recorded cannot be read, or is not a list of them.
pub(crate) fn cross_seed_excluded(ctx: &Ctx) -> Result<Vec<String>, String> {
    known(ctx, own::CROSS_SEED_EXCLUDED)?
        .map_or_else(|| Ok(Vec::new()), |value| own::cross_seed_excluded(&value))
}

/// How many codes to sign a member in by each source may ask for and have waiting, over
/// what period, and whether finishing must come from the address that asked: each as
/// recorded, or its default where none is or what is recorded is not one.
pub(crate) fn sign_in_codes(ctx: &Ctx) -> crate::sign_in_codes::Limits {
    let recorded = recorded::Recorded::of(ctx);
    let [waiting, per_period, period] = own::CODE_COUNTS.map(|setting| counted(ctx, &setting));
    crate::sign_in_codes::Limits {
        waiting: usize::try_from(waiting).unwrap_or(usize::MAX),
        per_period: usize::try_from(per_period).unwrap_or(usize::MAX),
        period: std::time::Duration::from_secs(u64::from(period) * 60),
        by_address: recorded
            .value(own::CODES_BY_ADDRESS)
            .and_then(|value| own::switched(own::CODES_BY_ADDRESS, value).ok())
            .unwrap_or(own::DEFAULT_BY_ADDRESS),
    }
}

/// How fast a backup writes at most, in bytes a second: none where none is recorded, `off`
/// is, or what is recorded is not a limit.
pub(crate) fn backup_limit(ctx: &Ctx) -> Option<u64> {
    recorded::Recorded::of(ctx)
        .value(own::BACKUP_LIMIT)
        .and_then(|value| own::backup_limit(value).ok().flatten())
        .map(|mebibytes| u64::from(mebibytes) * crate::plugin::program::MEBIBYTE.unsigned_abs())
}

/// How many seconds a running copy may write nothing before it reads stalled: the minutes
/// recorded, or the default where none is or what is recorded is not one.
pub(crate) fn copy_stalled(ctx: &Ctx) -> u64 {
    u64::from(counted(ctx, &own::COPY_STALLED)) * crate::instant::MINUTE
}

/// How many seconds apart the libraries a subtitle finder watches are read, and how long an
/// item stays missing before its subtitles are removed: the minutes recorded, or the default
/// where none is or what is recorded is not one.
pub(crate) fn subtitle_settle(ctx: &Ctx) -> u64 {
    u64::from(counted(ctx, &own::SUBTITLE_SETTLE)) * crate::instant::MINUTE
}

/// How many seconds an enabled announce filter may match nothing before it reads silent:
/// the days recorded, or the default where none is or what is recorded is not one.
pub(crate) fn announce_silence(ctx: &Ctx) -> u64 {
    u64::from(counted(ctx, &own::ANNOUNCE_SILENCE)) * crate::instant::DAY
}

/// How many days playback statistics are kept: the days recorded, or the default where none
/// is or what is recorded is not one.
pub(crate) fn playback_keep_days(ctx: &Ctx) -> u32 {
    counted(ctx, &own::PLAYBACK_KEEP)
}

/// How many days without a play keep an item from being a cleanup candidate: the days
/// recorded, or the default where none is or what is recorded is not one.
pub(crate) fn cleanup_idle_days(ctx: &Ctx) -> u32 {
    counted(ctx, &own::CLEANUP_IDLE)
}

/// Whether the operator holds library cleanup: what is recorded, or not where nothing is
/// or what is recorded is neither on nor held.
pub(crate) fn cleanup_held(ctx: &Ctx) -> bool {
    recorded::Recorded::of(ctx).value(own::CLEANUP) == Some(own::CLEANUP_HELD)
}

/// How many days metrics are kept: the days recorded, or the default where none is or what
/// is recorded is not one.
pub(crate) fn metrics_keep_days(ctx: &Ctx) -> u32 {
    counted(ctx, &own::METRICS_KEEP)
}

/// Whether each member's viewing history is kept: what is recorded, or on where nothing is.
///
/// # Errors
///
/// Why it is not known, where it counts as off: what is recorded cannot be read, or is neither
/// on nor off.
pub(crate) fn members_history(ctx: &Ctx) -> Result<bool, String> {
    known(ctx, own::MEMBER_HISTORY)?.map_or(Ok(own::DEFAULT_MEMBER_HISTORY), |value| {
        own::switched(own::MEMBER_HISTORY, &value)
    })
}

/// The same, off where it is not known.
pub(crate) fn member_history(ctx: &Ctx) -> bool {
    members_history(ctx).unwrap_or(false)
}

/// How many connections a Usenet account lemonfiber adds to a download client opens.
pub(crate) fn usenet_connections(ctx: &Ctx) -> u32 {
    counted(ctx, &own::USENET_CONNECTIONS)
}

/// The whole number `setting` records, or its default where none is or what is recorded is
/// not one.
fn counted(ctx: &Ctx, setting: &(&str, &str, std::ops::RangeInclusive<u32>, u32)) -> u32 {
    recorded::Recorded::of(ctx)
        .value(setting.0)
        .and_then(|value| own::code_count(setting, value).ok())
        .unwrap_or(setting.3)
}

pub(crate) fn recorded_value(ctx: &Ctx, name: &str) -> Option<String> {
    recorded::Recorded::of(ctx).value(name).map(str::to_owned)
}

/// Whether the operator recorded a domain a network resolves, under which the stack's proxy
/// publishes its own ports.
pub(crate) fn names_a_domain(ctx: &Ctx) -> bool {
    crate::door::named_domain(
        recorded_value(ctx, lemonfiber_manifest::container::DOMAIN).as_deref(),
    )
    .is_some()
}

/// The domain the household's names are under: the one recorded, or the default where
/// none is.
pub(crate) fn household_domain(ctx: &Ctx) -> String {
    recorded::Recorded::of(ctx)
        .value(own::DOMAIN)
        .map(str::trim)
        .filter(|domain| own::is_domain(domain))
        .unwrap_or(own::DEFAULT_DOMAIN)
        .to_owned()
}

/// The address the operator recorded for the household's links and the domain the
/// household's names are under, each as recorded now and as this run started where
/// nothing is recorded: what a change made in this run reads as at once.
pub(crate) fn household_place(ctx: &Ctx) -> (Option<String>, Option<String>) {
    let recorded = recorded::Recorded::of(ctx);
    let now = |name: &str, started: Option<&String>| {
        recorded
            .value(name)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .or_else(|| started.cloned())
    };
    (
        now(
            crate::config::HOUSEHOLD_HOST_SETTING,
            ctx.settings.household_host.as_ref(),
        ),
        now(own::DOMAIN, ctx.settings.household_domain.as_ref()),
    )
}

pub(crate) fn forgotten(ctx: &Ctx, plugin: &Installed) {
    files::forgotten(ctx, plugin);
    let Some(env) = ctx.settings.env_file.as_deref() else {
        return;
    };
    let (secrets, settings) = (env.with_file_name(SECRETS), env.with_file_name(SETTINGS));
    if secrets.is_file() {
        let _ = secrets::forgotten(&secrets, &plugin.plugin);
    }
    if settings.is_file() {
        let _ = store::forgotten(&settings, &plugin.plugin);
    }
}

#[cfg(test)]
mod tests;

/// Every name of the operator's environment file something reads: each the project is
/// written with, and each filed into the settings and secret stores under the name a
/// service reads.
pub fn read_by_the_stack() -> impl Iterator<Item = &'static str> {
    OPERATOR_KEYS
        .into_iter()
        .chain(legacy::TABLE.iter().map(|row| row.key))
}
