//! What an adapter shows its upstream of itself while an operation runs, and the words that repeat
//! any of it.
//!
//! Every call carries the adapter's own key, password or session, and an upstream may repeat it in
//! a refusal of an operation no secret is asked or answered in. So what is read from the
//! credential lemonfiber wrote ([`upstream_in`](crate::upstream_in)), and what a request sent
//! through an [`Endpoint`](crate::endpoint::Endpoint) presents, is kept while the operation runs,
//! and the words of a refusal are left out where they hold [`TELLING`] characters of it in a row:
//! as it is, escaped, percent-encoded, as hexadecimal or as base64, one within another too.

use std::collections::BTreeSet;
use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};

use lemonfiber_contract::Refusal;
use lemonfiber_contract::adapter::{UPSTREAM_USERNAME, minted_email};
use lemonfiber_contract::wire::Answer;
use lemonfiber_error::withheld::path_keys;
use lemonfiber_ports::http::Request;

mod reading;

/// How many characters in a row of a secret are taken to repeat it.
const TELLING: usize = 6;

/// The shortest secret looked for. One shorter than [`TELLING`] is found only where it stands by
/// itself.
const SHORTEST: usize = 4;

/// The most bytes of words read. Longer ones are taken to repeat what was presented.
const MOST: usize = 4096;

/// Each header that presents nothing secret, in lower case.
const PLAIN_HEADERS: &[&str] = &[
    "accept",
    "accept-encoding",
    "accept-language",
    "cache-control",
    "content-length",
    "content-type",
    "host",
    "if-modified-since",
    "if-none-match",
    "origin",
    "range",
    "referer",
    "user-agent",
    "x-api-user",
    "x-plex-client-identifier",
    "x-plex-container-size",
    "x-plex-container-start",
    "x-plex-device",
    "x-plex-device-name",
    "x-plex-platform",
    "x-plex-platform-version",
    "x-plex-product",
    "x-plex-provides",
    "x-plex-version",
    "x-requested-with",
];

/// Each part of a header that names who asks beside what it presents, in lower case.
const PLAIN_PARTS: &[&str] = &["client", "device", "deviceid", "userid", "version"];

/// Each parameter of a query that presents nothing secret, in lower case.
const PLAIN_PARAMETERS: &[&str] = &[
    "cmd",
    "date",
    "dir",
    "downloadid",
    "episodeid",
    "eventtype",
    "fields",
    "filter",
    "group",
    "id",
    "ids",
    "includeitemtypes",
    "indexerid",
    "item_type",
    "itemid",
    "keyword",
    "kind",
    "language",
    "length",
    "limit",
    "mode",
    "movieid",
    "name",
    "offset",
    "order",
    "output",
    "page",
    "page_size",
    "pagesize",
    "path",
    "per_page",
    "period",
    "q",
    "query",
    "savepath",
    "search",
    "section",
    "seriesid",
    "size",
    "skip",
    "sort",
    "sort_by",
    "sort_dir",
    "sortby",
    "sortdirection",
    "sortkey",
    "sortorder",
    "space",
    "start",
    "startdate",
    "startindex",
    "state",
    "status",
    "take",
    "term",
    "title",
    "tmdbid",
    "tvdbid",
    "type",
    "userid",
    "username",
    "x-plex-container-size",
    "x-plex-container-start",
    "x-plex-platform",
];

/// Each value of a parameter that presents nothing, whatever its name.
const PLAIN_VALUES: &[&str] = &["true", "false"];

tokio::task_local! {
    /// What the adapter presented since the operation began.
    static PRESENTED: Arc<Mutex<BTreeSet<String>>>;
}

/// `answering`, for `operation`: a refusal of it that repeats what the adapter presented says that
/// its reason is left out.
pub(crate) async fn unrepeated(
    operation: &str,
    answering: impl Future<Output = Result<Answer, Refusal>>,
) -> Result<Answer, Refusal> {
    PRESENTED
        .scope(Arc::default(), async {
            answering.await.map_err(|refusal| {
                if is_repeated(&refusal.detail) {
                    refusal.without_its_words(operation)
                } else {
                    refusal
                }
            })
        })
        .await
}

/// `work`, which keeps what it presents with the operation under way.
pub(crate) fn continued<F: Future>(work: F) -> impl Future<Output = F::Output> {
    let held = PRESENTED.try_with(Arc::clone).ok();
    async move {
        match held {
            Some(held) => PRESENTED.scope(held, work).await,
            None => work.await,
        }
    }
}

/// Keep `secret`, which the adapter holds beside the credential lemonfiber wrote, out of every
/// refusal of the operation under way.
pub fn presented(secret: &str) {
    let secret = if minted_email(secret) {
        secret.split('@').next().unwrap_or_default()
    } else {
        secret
    };
    if secret.chars().count() < SHORTEST {
        return;
    }
    let _ = PRESENTED.try_with(|held| {
        held.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(secret.to_ascii_lowercase())
    });
}

/// Keep each part of an upstream's credential, by its name, but the name of the account.
pub(crate) fn credential<'p>(parts: impl IntoIterator<Item = (&'p String, &'p String)>) {
    for (name, value) in parts {
        if name != UPSTREAM_USERNAME {
            presented(value);
        }
    }
}

/// Keep what `request` presents in its headers and in its address: the password or the token
/// before its host, each key in its path and each value of its query.
pub(crate) fn request(request: &Request) {
    for (name, value) in &request.headers {
        if !PLAIN_HEADERS.contains(&name.to_ascii_lowercase().as_str()) {
            header(value);
        }
    }
    let Ok(address) = reqwest::Url::parse(&request.url) else {
        return;
    };
    encoded(address.password().unwrap_or_else(|| address.username()));
    path_keys(address.path()).for_each(encoded);
    for pair in address.query().unwrap_or_default().split('&') {
        let (_, written) = pair.split_once('=').unwrap_or_default();
        for (name, value) in form_urlencoded::parse(pair.as_bytes()) {
            if !PLAIN_PARAMETERS.contains(&name.to_ascii_lowercase().as_str())
                && !PLAIN_VALUES.contains(&value.as_ref())
            {
                presented(&value);
                presented(written);
            }
        }
    }
}

/// Keep `written`, a part of an address or of a header, as it is and with its percent-encoding
/// undone.
fn encoded(written: &str) {
    presented(written);
    presented(&String::from_utf8_lossy(&reading::decoded(
        written.as_bytes(),
    )));
}

/// Keep what a header of `value` presents: without its scheme, each of its parts by itself.
fn header(value: &str) {
    let (scheme, held) = value
        .split_once(' ')
        .filter(|(scheme, _)| scheme.bytes().all(|byte| byte.is_ascii_alphabetic()))
        .unwrap_or(("", value));
    if scheme.eq_ignore_ascii_case("basic") {
        let account =
            String::from_utf8_lossy(&reading::from_base64(held.as_bytes(), 0)).into_owned();
        presented(
            account
                .trim_end_matches('\0')
                .split_once(':')
                .map_or("", |(_, password)| password),
        );
    }
    for part in held.split([',', ';']) {
        let part = part.trim();
        match part.split_once('=') {
            Some((name, value)) if !value.trim_matches('=').is_empty() => {
                if !PLAIN_PARTS.contains(&name.to_ascii_lowercase().as_str()) {
                    encoded(value.trim_matches('"'));
                }
            }
            _ => encoded(part),
        }
    }
}

/// Whether `words` repeat what the adapter presented since the operation began.
fn is_repeated(words: &str) -> bool {
    PRESENTED
        .try_with(|held| repeats_any(words, &held.lock().unwrap_or_else(PoisonError::into_inner)))
        .unwrap_or(false)
}

/// Whether `words` repeat any of `secrets`, each in lower case.
pub(crate) fn repeats_any(words: &str, secrets: &BTreeSet<String>) -> bool {
    !secrets.is_empty()
        && (words.len() > MOST
            || reading::each_way(words.as_bytes()).iter().any(|text| {
                secrets
                    .iter()
                    .any(|secret| repeats(text, secret.as_bytes()))
            }))
}

/// Whether `text` holds [`TELLING`] characters of `secret` in a row, or a shorter one by itself,
/// both in lower case.
fn repeats(text: &[u8], secret: &[u8]) -> bool {
    if secret.len() < TELLING {
        return text
            .split(|byte| !byte.is_ascii_alphanumeric() && !secret.contains(byte))
            .any(|word| word == secret);
    }
    let told: BTreeSet<&[u8]> = secret.windows(TELLING).collect();
    text.windows(TELLING).any(|part| told.contains(part))
}

#[cfg(test)]
mod tests;
