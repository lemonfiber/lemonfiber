//! The closed list of the core's own settings: what each holds where nothing is recorded,
//! and what each is for.

use super::{
    Unset, ANNOUNCE_SILENCE, BACKUP_LIMIT, BROWSER_PUSH, CLEANUP, CLEANUP_IDLE, CLEANUP_ON,
    CODES_BY_ADDRESS, CODE_COUNTS, COPY_STALLED, DASHBOARD_SEARCH, DEFAULT_BROWSER_PUSH,
    DEFAULT_BY_ADDRESS, DEFAULT_DOMAIN, DEFAULT_GUIDE_HOURS, DEFAULT_MEMBER_HISTORY,
    DEFAULT_QUALITY_PRUNE, DEFAULT_SEARCH, DEVICE_KEY_APPS, DEVICE_KEY_AUTHENTICATORS, DOMAIN,
    GUIDE_HOURS, LOCALE, MEMBER_HISTORY, METRICS_KEEP, PLAYBACK_KEEP, PLUGIN_UNDO,
    PLUGIN_UNDO_HISTORY, PUBLISHED_FROM, QUALITY_PRUNE, SUBTITLE_LANGUAGES, SUBTITLE_PROVIDERS,
    SUBTITLE_SETTLE, UNLIMITED, USENET_CONNECTIONS,
};

/// The core's own settings, each with what it holds where nothing is recorded and what
/// it is for, as a phrase [`described`] makes a sentence of.
pub(crate) const CORE: [(&str, Unset, &str); 26] = [
    (
        DEVICE_KEY_APPS,
        Unset::Nothing,
        "your own builds of the companion app, by identity, which may register a device key \
         beside the official ones",
    ),
    (
        DEVICE_KEY_AUTHENTICATORS,
        Unset::Nothing,
        "the authenticator models, by the AAGUID each carries, a browser's device key may come \
         from; none is trusted until it is named here",
    ),
    (
        DASHBOARD_SEARCH,
        Unset::Text(DEFAULT_SEARCH),
        "where the dashboard's search box sends a search: an address the words searched for \
         are added to the end of",
    ),
    (
        GUIDE_HOURS,
        Unset::Number(DEFAULT_GUIDE_HOURS),
        "how many hours ahead the live TV guide shows each channel's programmes",
    ),
    (
        CODE_COUNTS[0].0,
        Unset::Number(CODE_COUNTS[0].3),
        CODE_COUNTS[0].1,
    ),
    (
        CODE_COUNTS[1].0,
        Unset::Number(CODE_COUNTS[1].3),
        CODE_COUNTS[1].1,
    ),
    (
        CODE_COUNTS[2].0,
        Unset::Number(CODE_COUNTS[2].3),
        CODE_COUNTS[2].1,
    ),
    (
        CODES_BY_ADDRESS,
        Unset::Switch(DEFAULT_BY_ADDRESS),
        "whether a sign-in by a code has to be finished from the same network address that \
         asked for the code",
    ),
    (
        QUALITY_PRUNE,
        Unset::Switch(DEFAULT_QUALITY_PRUNE),
        "whether syncing a quality preset removes each custom format a curator holds that the \
         preset does not name",
    ),
    (
        BROWSER_PUSH,
        Unset::Switch(DEFAULT_BROWSER_PUSH),
        "whether a browser may be woken through its vendor's push service, which then learns \
         when this stack woke it, never what it said",
    ),
    (
        SUBTITLE_LANGUAGES,
        Unset::Nothing,
        "the languages subtitles are found in, as two-letter codes separated by commas, the \
         one wanted most first",
    ),
    (
        SUBTITLE_PROVIDERS,
        Unset::Nothing,
        "the subtitle providers needing an account that you choose to use, by name, separated \
         by commas",
    ),
    (
        SUBTITLE_SETTLE.0,
        Unset::Number(SUBTITLE_SETTLE.3),
        SUBTITLE_SETTLE.1,
    ),
    (
        ANNOUNCE_SILENCE.0,
        Unset::Number(ANNOUNCE_SILENCE.3),
        ANNOUNCE_SILENCE.1,
    ),
    (
        PLAYBACK_KEEP.0,
        Unset::Number(PLAYBACK_KEEP.3),
        PLAYBACK_KEEP.1,
    ),
    (
        METRICS_KEEP.0,
        Unset::Number(METRICS_KEEP.3),
        METRICS_KEEP.1,
    ),
    (
        USENET_CONNECTIONS.0,
        Unset::Number(USENET_CONNECTIONS.3),
        USENET_CONNECTIONS.1,
    ),
    (
        MEMBER_HISTORY,
        Unset::Switch(DEFAULT_MEMBER_HISTORY),
        "whether each member's viewing history is kept",
    ),
    (
        CLEANUP_IDLE.0,
        Unset::Number(CLEANUP_IDLE.3),
        CLEANUP_IDLE.1,
    ),
    (
        CLEANUP,
        Unset::Text(CLEANUP_ON),
        "whether library cleanup carries out its plans (on) or holds them (held)",
    ),
    (
        BACKUP_LIMIT,
        Unset::Text(UNLIMITED),
        "how fast a backup writes at most, in MiB a second, or off for no limit",
    ),
    (
        PLUGIN_UNDO,
        Unset::Text(PLUGIN_UNDO_HISTORY),
        "how many days the version of a plugin an update replaced is kept, with its data, so the \
         update can be undone: history for as long as the change record holds the update, or 0 \
         for not at all",
    ),
    (
        COPY_STALLED.0,
        Unset::Number(COPY_STALLED.3),
        COPY_STALLED.1,
    ),
    (
        DOMAIN,
        Unset::Text(DEFAULT_DOMAIN),
        "the domain the household's names for the services are under",
    ),
    (
        LOCALE,
        Unset::Text(crate::locale::DEFAULT),
        "the house's language and region",
    ),
    (
        crate::plex_link::SETTING,
        Unset::Text(crate::plex_link::Mode::UNSET.word()),
        "which Plex account owns the request service: its own managed one (managed), yours \
         (owner), or its own with its calls to plex.tv going to the request gate (fronted)",
    ),
];

/// What each setting the core publishes to the services, held under no setting of its
/// own, is for, as a phrase.
const PUBLISHED_DESCRIBED: [(&str, &str); 2] = [
    (
        lemonfiber_manifest::container::LAN_HOST,
        "the address the household reaches this machine at",
    ),
    (
        lemonfiber_manifest::container::TIMEZONE,
        "the time zone the stack runs in",
    ),
];

/// What the core's own setting `name`, or one it publishes, is for, where it is one: a
/// published one held under one of the core's own says what that one says.
pub(crate) fn described(name: &str) -> Option<String> {
    let held = PUBLISHED_FROM
        .iter()
        .find(|(published, _)| *published == name)
        .map_or(name, |(_, held)| *held);
    CORE.iter()
        .find(|(core, ..)| *core == held)
        .map(|(.., phrase)| *phrase)
        .or_else(|| {
            PUBLISHED_DESCRIBED
                .iter()
                .find(|(published, _)| *published == name)
                .map(|(_, phrase)| *phrase)
        })
        .map(sentence)
        .or_else(|| crate::outbound::behalf::described(name))
}

/// `phrase` as a sentence: its first letter a capital, ending in a full stop.
fn sentence(phrase: &str) -> String {
    let mut letters = phrase.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}

/// What the core's own setting `name` holds where nothing is recorded, where it is one.
pub(crate) fn unset(name: &str) -> Option<Unset> {
    CORE.iter()
        .find(|(core, ..)| *core == name)
        .map(|(_, unset, _)| *unset)
}
