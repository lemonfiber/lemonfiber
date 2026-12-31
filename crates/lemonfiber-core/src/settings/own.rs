use crate::device_keys::identity::{read_all, SETTING};

pub(crate) const DEVICE_KEY_APPS: &str = SETTING;

pub(crate) const DEVICE_KEY_AUTHENTICATORS: &str = crate::device_keys::authenticator::SETTING;

/// Where the dashboard's search box sends a search, the terms appended to it.
pub(crate) const DASHBOARD_SEARCH: &str = "LEMONFIBER_DASHBOARD_SEARCH";

/// Where the dashboard's search box sends a search where nothing is recorded.
pub(crate) const DEFAULT_SEARCH: &str = "https://duckduckgo.com/?q=";

/// How many hours from now the live TV guide answers each channel's programmes across.
pub(crate) const GUIDE_HOURS: &str = "LEMONFIBER_GUIDE_HOURS";

/// How many hours the live TV guide answers across where nothing is recorded.
pub(crate) const DEFAULT_GUIDE_HOURS: u32 = 12;

/// How many codes to sign a member in by one source may have waiting at once.
pub(crate) const CODES_WAITING: &str = "LEMONFIBER_SIGN_IN_CODES_WAITING";

/// How many codes to sign a member in by one source may ask for in each period.
pub(crate) const CODES_PER_PERIOD: &str = "LEMONFIBER_SIGN_IN_CODES_PER_PERIOD";

/// That period, in whole minutes.
pub(crate) const CODES_PERIOD: &str = "LEMONFIBER_SIGN_IN_CODES_PERIOD";

/// Whether finishing a sign-in by a code must come from the network address that asked.
pub(crate) const CODES_BY_ADDRESS: &str = "LEMONFIBER_SIGN_IN_CODES_BY_ADDRESS";

/// What each whole-number setting of sign-ins by a code holds, the range it takes, and
/// what it is where nothing is recorded.
pub(crate) const CODE_COUNTS: [(&str, &str, std::ops::RangeInclusive<u32>, u32); 3] = [
    (
        CODES_WAITING,
        "how many codes to sign a member in by one source may have waiting at once",
        1..=100,
        3,
    ),
    (
        CODES_PER_PERIOD,
        "how many codes to sign a member in by one source may ask for in each period",
        1..=1000,
        10,
    ),
    (
        CODES_PERIOD,
        "the period the codes to sign a member in by one source are counted over, in whole \
         minutes",
        1..=1440,
        15,
    ),
];

/// How fast a backup writes at most, in MiB a second, or `off`.
pub(crate) const BACKUP_LIMIT: &str = "LEMONFIBER_BACKUP_LIMIT";

/// The limits a backup may be held to, in MiB a second.
pub(crate) const BACKUP_LIMITS: std::ops::RangeInclusive<u32> = 1..=100_000;

/// What `LEMONFIBER_BACKUP_LIMIT` holds where it holds no limit.
pub(crate) const UNLIMITED: &str = "off";

/// How many minutes a running backup or restore may write nothing before it reads stalled.
pub(crate) const COPY_STALLED: (&str, &str, std::ops::RangeInclusive<u32>, u32) = (
    "LEMONFIBER_COPY_STALLED_MINUTES",
    "how many minutes a running backup or restore may write nothing before it reads stalled",
    1..=1440,
    5,
);

/// Whether a quality sync removes each custom format a curator holds that the preset does
/// not name.
pub(crate) const QUALITY_PRUNE: &str = "LEMONFIBER_QUALITY_PRUNE";

/// Whether a quality sync prunes where nothing is recorded.
pub(crate) const DEFAULT_QUALITY_PRUNE: bool = false;

/// Whether a browser may be woken through its vendor's push service.
pub const BROWSER_PUSH: &str = "LEMONFIBER_BROWSER_PUSH";

/// Whether a browser may be woken where nothing is recorded.
pub(crate) const DEFAULT_BROWSER_PUSH: bool = false;

/// What switching browser waking on costs, said beside the change and every registration
/// it lets through.
pub(crate) const BROWSER_PUSH_NOTE: &str = "A wake sent to a browser goes through its vendor's \
    push service, so it leaves the self-hosted posture through that vendor: the vendor learns \
    when this stack woke the browser, never what it said.";

/// The household's subtitle language profile: ISO 639-1 codes, comma-separated, in
/// preference order.
pub(crate) const SUBTITLE_LANGUAGES: &str = "LEMONFIBER_SUBTITLE_LANGUAGES";

/// The subtitle providers needing an account that the operator opts into, by name,
/// comma-separated.
pub(crate) const SUBTITLE_PROVIDERS: &str = "LEMONFIBER_SUBTITLE_PROVIDERS";

/// The indexers kept out of cross-seeding, by the name the indexer manager gives each,
/// comma-separated.
pub(crate) const CROSS_SEED_EXCLUDED: &str = "LEMONFIBER_CROSS_SEED_EXCLUDED";

/// How many minutes apart the libraries a subtitle finder watches are read, and how long an
/// item stays missing before its subtitles are removed.
pub(crate) const SUBTITLE_SETTLE: (&str, &str, std::ops::RangeInclusive<u32>, u32) = (
    "LEMONFIBER_SUBTITLE_SETTLE_MINUTES",
    "how many minutes apart the libraries a subtitle finder watches are read, and how long an \
     item stays missing before its subtitles are removed",
    15..=10_080,
    60,
);

/// How many days an enabled announce filter may match nothing before it reads silent.
pub(crate) const ANNOUNCE_SILENCE: (&str, &str, std::ops::RangeInclusive<u32>, u32) = (
    "LEMONFIBER_ANNOUNCE_SILENCE_DAYS",
    "how many days an enabled announce filter may match nothing before it reads silent",
    1..=90,
    7,
);

/// How many days playback statistics are kept.
pub(crate) const PLAYBACK_KEEP: (&str, &str, std::ops::RangeInclusive<u32>, u32) = (
    "LEMONFIBER_PLAYBACK_KEEP_DAYS",
    "how many days playback statistics are kept",
    1..=3650,
    365,
);

/// How many days without a play keep an item from being a cleanup candidate.
pub(crate) const CLEANUP_IDLE: (&str, &str, std::ops::RangeInclusive<u32>, u32) = (
    "LEMONFIBER_CLEANUP_IDLE_DAYS",
    "how many days without a play keep an item from being a cleanup candidate",
    30..=3650,
    180,
);

/// Whether library cleanup applies plans, or is held.
pub(crate) const CLEANUP: &str = "LEMONFIBER_CLEANUP";

/// What [`CLEANUP`] holds where cleanup applies plans, and where nothing is recorded.
pub(crate) const CLEANUP_ON: &str = "on";

/// What [`CLEANUP`] holds where the operator holds cleanup.
pub(crate) const CLEANUP_HELD: &str = "held";

/// How many days metrics are kept.
pub(crate) const METRICS_KEEP: (&str, &str, std::ops::RangeInclusive<u32>, u32) = (
    "LEMONFIBER_METRICS_KEEP_DAYS",
    "how many days metrics are kept",
    1..=365,
    30,
);

/// How many connections a Usenet account lemonfiber adds to a download client opens.
pub(crate) const USENET_CONNECTIONS: (&str, &str, std::ops::RangeInclusive<u32>, u32) = (
    "LEMONFIBER_USENET_CONNECTIONS",
    "how many connections a Usenet account lemonfiber adds to a download client opens",
    crate::ports::service::PROVIDER_CONNECTIONS,
    8,
);

/// Whether each member's viewing history is kept.
pub(crate) const MEMBER_HISTORY: &str = "LEMONFIBER_MEMBER_HISTORY";

/// What turning members' history off costs library cleanup, said beside the change.
pub(crate) const MEMBER_HISTORY_NOTE: &str = "While members' history is off, library cleanup \
    draws no plan. Once it is on again, it still draws none until every play counted without \
    its title is older than LEMONFIBER_CLEANUP_IDLE_DAYS.";

/// Whether each member's viewing history is kept where nothing is recorded.
pub(crate) const DEFAULT_MEMBER_HISTORY: bool = true;

/// What separates the entries of a setting holding a list.
const LISTED: char = ',';

/// What stands around an entry that holds what parts two of them.
const QUOTE: char = '"';

/// The domain the household's names are under where nothing is recorded.
pub(crate) const DEFAULT_DOMAIN: &str = "home.local";

/// The domain the household's names are under.
pub(crate) const DOMAIN: &str = lemonfiber_manifest::container::DOMAIN;

/// The house's language and region.
pub(crate) const LOCALE: &str = crate::locale::SETTING;

/// Each core-published setting held under another name, with that name.
pub(crate) const PUBLISHED_FROM: [(&str, &str); 2] = [
    (
        lemonfiber_manifest::container::TIMEZONE,
        crate::config::ZONE_KEY,
    ),
    (lemonfiber_manifest::container::LOCALE, LOCALE),
];

/// Whether finishing a sign-in by a code must come from the address that asked, where
/// nothing is recorded.
pub(crate) const DEFAULT_BY_ADDRESS: bool = false;

/// What one of the core's own settings holds where nothing is recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unset {
    /// This text.
    Text(&'static str),
    /// This whole number.
    Number(u32),
    /// This switch.
    Switch(bool),
    /// None of the entries a list of them holds.
    Nothing,
}

impl Unset {
    /// The value it is written as, where it is one.
    pub(crate) fn written(self) -> Option<String> {
        match self {
            Self::Text(text) => Some(text.to_owned()),
            Self::Number(number) => Some(number.to_string()),
            Self::Switch(true) => Some(crate::config::reaching::SWITCHED_ON.to_owned()),
            Self::Switch(false) => Some(crate::config::reaching::SWITCHED_OFF.to_owned()),
            Self::Nothing => None,
        }
    }
}

mod listed;
pub(crate) use listed::{described, unset, CORE};

const OWN_PREFIX: &str = "LEMONFIBER_";

pub(crate) fn is_core(name: &str) -> bool {
    unset(name).is_some()
}

pub(crate) fn is_configs(name: &str) -> bool {
    name.starts_with(OWN_PREFIX) && !is_core(name)
}

pub(crate) fn refusal(name: &str, value: &str) -> Option<String> {
    if name == crate::plex_link::SETTING {
        return crate::plex_link::refusal(value);
    }
    if name == DOMAIN {
        if !is_domain(value) {
            return Some(format!(
                "{name} is the domain the household's names are under, labels of letters, \
                 digits and hyphens joined by dots, and {value} is not one"
            ));
        }
        return crate::door::named_domain(Some(value)).is_none().then(|| {
            format!(
                "no network resolves a name under {value}: example, test, invalid and \
                 localhost are kept for examples, tests and this machine alone"
            )
        });
    }
    if name == DASHBOARD_SEARCH {
        return (!is_web_address(value)).then(|| {
            format!(
                "{name} is where the dashboard's search box sends a search, an absolute https \
                 or http address the terms are appended to, and {value} is not one"
            )
        });
    }
    if name == LOCALE {
        return crate::locale::Locale::read(value).err();
    }
    if name == GUIDE_HOURS {
        return guide_hours(value).err();
    }
    if name == CLEANUP {
        return (![CLEANUP_ON, CLEANUP_HELD].contains(&value))
            .then(|| format!("{name} is {CLEANUP_ON} or {CLEANUP_HELD}, and {value} is neither"));
    }
    if let Some(counted) = CODE_COUNTS.iter().find(|(counted, ..)| *counted == name) {
        return code_count(counted, value).err();
    }
    if [
        CODES_BY_ADDRESS,
        QUALITY_PRUNE,
        BROWSER_PUSH,
        MEMBER_HISTORY,
    ]
    .contains(&name)
    {
        return switched(name, value).err();
    }
    if name == BACKUP_LIMIT {
        return backup_limit(value).err();
    }
    if name == SUBTITLE_LANGUAGES {
        return subtitle_languages(value).err();
    }
    if name == SUBTITLE_PROVIDERS {
        return subtitle_providers(value).err();
    }
    if name == CROSS_SEED_EXCLUDED {
        return cross_seed_excluded(value).err();
    }
    if let Some(counted) = [
        COPY_STALLED,
        SUBTITLE_SETTLE,
        ANNOUNCE_SILENCE,
        PLAYBACK_KEEP,
        CLEANUP_IDLE,
        METRICS_KEEP,
        USENET_CONNECTIONS,
    ]
    .iter()
    .find(|(counted, ..)| *counted == name)
    {
        return code_count(counted, value).err();
    }
    if name == DEVICE_KEY_AUTHENTICATORS {
        let (_, wrong) = crate::device_keys::authenticator::read_all(value);
        return (!wrong.is_empty()).then(|| {
            format!(
                "{name} is a comma-separated list of authenticator models, each its AAGUID: 32 \
                 hexadecimal digits in groups of 8, 4, 4, 4 and 12 joined by hyphens, and {} is \
                 not one",
                entries(&wrong)
            )
        });
    }
    if name != DEVICE_KEY_APPS {
        return None;
    }
    let (_, wrong) = read_all(value);
    (!wrong.is_empty()).then(|| {
        format!(
            "{name} is a comma-separated list of android:<package>@<the signing certificate's \
             fingerprint, 64 hexadecimal digits> and ios:<team>.<bundle>, and {} is in neither \
             form",
            entries(&wrong)
        )
    })
}

/// The hours `value` holds, where it is a whole number of hours a guide may be asked
/// across.
///
/// # Errors
///
/// Why `value` is not one, naming the setting.
pub(crate) fn guide_hours(value: &str) -> Result<u32, String> {
    let hours = crate::ports::service::GUIDE_HOURS;
    value
        .parse::<u32>()
        .ok()
        .filter(|held| hours.contains(held))
        .ok_or_else(|| {
            format!(
                "{GUIDE_HOURS} is how many hours from now the live TV guide answers across, a \
                 whole number from {} to {}, and {value} is not one",
                hours.start(),
                hours.end()
            )
        })
}

/// The number `value` holds for the setting of sign-ins by a code `counted` describes,
/// where it is a whole number within its range.
///
/// # Errors
///
/// Why `value` is not one, naming the setting.
/// The language codes `value` holds, in its order, where each entry is an ISO 639-1 code
/// named once.
///
/// # Errors
///
/// Why `value` is not one, naming the setting and each entry that is not.
pub(crate) fn subtitle_languages(value: &str) -> Result<Vec<String>, String> {
    let mut codes: Vec<String> = Vec::new();
    let mut wrong = Vec::new();
    for entry in value.split(LISTED).map(str::trim) {
        if crate::ports::service::is_language(entry) && !codes.iter().any(|held| held == entry) {
            codes.push(entry.to_owned());
        } else {
            wrong.push(entry);
        }
    }
    if wrong.is_empty() {
        return Ok(codes);
    }
    Err(format!(
        "{SUBTITLE_LANGUAGES} is the household's subtitle languages, ISO 639-1 codes such as \
         en or nl, comma-separated in preference order and each named once, and {} is not one",
        entries(&wrong)
    ))
}

/// The provider names `value` holds, in its order, where none is empty or named twice.
///
/// # Errors
///
/// Why `value` is not one, naming the setting.
pub(crate) fn subtitle_providers(value: &str) -> Result<Vec<String>, String> {
    named_once(
        value.split(LISTED).map(str::trim).collect(),
        |held, entry| held == entry,
    )
    .map_err(|wrong| {
        format!(
            "{SUBTITLE_PROVIDERS} is the subtitle providers needing an account that the household \
         uses, by name, comma-separated and each named once, and {} is not one",
            entries(&wrong)
        )
    })
}

/// The indexer names `value` holds, in its order, where none is empty or named twice in any
/// case. One that holds a comma stands in double quotes.
///
/// # Errors
///
/// Why `value` is not one, naming the setting.
pub(crate) fn cross_seed_excluded(value: &str) -> Result<Vec<String>, String> {
    named_once(listed(value), |held, entry| {
        held.to_lowercase() == entry.to_lowercase()
    })
    .map_err(|wrong| {
        format!(
            "{CROSS_SEED_EXCLUDED} is the indexers kept out of cross-seeding, by name, \
             comma-separated, one holding a comma in double quotes, and each named once, and {} \
             is not one",
            entries(&wrong)
        )
    })
}

/// Each entry of `value`, a comma between two double quotes part of the entry they stand
/// around.
fn listed(value: &str) -> Vec<&str> {
    let mut quoted = false;
    value
        .split(|one: char| {
            quoted ^= one == QUOTE;
            one == LISTED && !quoted
        })
        .map(|entry| {
            let entry = entry.trim();
            entry
                .strip_prefix(QUOTE)
                .and_then(|entry| entry.strip_suffix(QUOTE))
                .map_or(entry, str::trim)
        })
        .collect()
}

/// The names of `entries`, in their order, or each that is empty or that `same` finds among
/// those before it.
fn named_once<'v>(
    entries: Vec<&'v str>,
    same: fn(&str, &str) -> bool,
) -> Result<Vec<String>, Vec<&'v str>> {
    let mut names: Vec<String> = Vec::new();
    let mut wrong = Vec::new();
    for entry in entries {
        if entry.is_empty() || names.iter().any(|held| same(held, entry)) {
            wrong.push(entry);
        } else {
            names.push(entry.to_owned());
        }
    }
    if wrong.is_empty() {
        Ok(names)
    } else {
        Err(wrong)
    }
}

/// The entries `wrong` names, an empty one named as such.
fn entries<S: AsRef<str>>(wrong: &[S]) -> String {
    wrong
        .iter()
        .map(|one| match one.as_ref() {
            "" => "an empty entry",
            named => named,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The limit `value` holds for a backup in MiB a second, none for `off`, or why it holds neither.
pub(crate) fn backup_limit(value: &str) -> Result<Option<u32>, String> {
    if value == UNLIMITED {
        return Ok(None);
    }
    value
        .parse::<u32>()
        .ok()
        .filter(|held| BACKUP_LIMITS.contains(held))
        .map(Some)
        .ok_or_else(|| {
            format!(
                "{BACKUP_LIMIT} is how fast a backup writes at most, a whole number of MiB a \
                 second from {} to {} or {UNLIMITED}, and {value} is neither",
                BACKUP_LIMITS.start(),
                BACKUP_LIMITS.end()
            )
        })
}

pub(crate) fn code_count(
    (name, holds, range, _): &(&str, &str, std::ops::RangeInclusive<u32>, u32),
    value: &str,
) -> Result<u32, String> {
    value
        .parse::<u32>()
        .ok()
        .filter(|held| range.contains(held))
        .ok_or_else(|| {
            format!(
                "{name} is {holds}, a whole number from {} to {}, and {value} is not one",
                range.start(),
                range.end()
            )
        })
}

/// Whether `value` switches the setting `name` on, where it reads as on or as off.
///
/// # Errors
///
/// Why `value` is neither, naming the setting.
pub(crate) fn switched(name: &str, value: &str) -> Result<bool, String> {
    if crate::config::reads_as_on(value) {
        Ok(true)
    } else if crate::config::reads_as_off(value) {
        Ok(false)
    } else {
        Err(format!("{name} is on or off, and {value} is neither"))
    }
}

/// Whether `value` is a domain a name can be put in front of: labels of ASCII letters,
/// digits and hyphens, none empty, none longer than 63, none opening or closing with a
/// hyphen, joined by dots.
pub(crate) fn is_domain(value: &str) -> bool {
    value.len() <= 253
        && value.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
        })
}

/// Whether `value` is an absolute `https` or `http` address with a host.
pub(crate) fn is_web_address(value: &str) -> bool {
    url::Url::parse(value).is_ok_and(|url| {
        matches!(url.scheme(), "https" | "http")
            && url.host_str().is_some_and(|host| !host.is_empty())
    }) && !value
        .chars()
        .any(|letter| letter.is_whitespace() || letter.is_control())
}
