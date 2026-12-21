//! Which settings are shown with their values, and why each one is.
//!
//! An allow-list, for the reason [`crate::bundle::allowed`] is one: the alternative is a
//! rule that guesses from a name, and a guess is wrong in whichever direction nobody
//! chose. Reading `KEY`, `PASS`, `TOKEN` out of a name catches `INDEXER_APIKEY` and
//! misses `OPENVPN_USER`, where a provider's account number *is* the credential — and it
//! misses every setting nobody has thought of yet, which is the case that matters,
//! because the setting that leaks is by definition the one nobody thought about.
//!
//! So the question is turned around. A value is shown because somebody named it and
//! wrote down what makes showing it safe; everything else is withheld, including
//! settings that do not exist yet. A stack that gains a field tomorrow withholds it
//! tomorrow, with nobody having to notice.
//!
//! What this costs is real and worth saying: an operator who adds a setting of their own
//! sees `(set, not shown)` for it in `config show` and at `/api/config`, and has to open
//! the file to read their own value. That is the trade — the surface is one a browser
//! renders, a screenshot captures and a screen-share broadcasts, and losing a lookup
//! there is cheaper than publishing a key from it.
//!
//! An account name is the case worth stating. `USENET_USER` is not shown: a Usenet
//! provider issues it, several of them issue an account number as the username, and it
//! is half of a paid login. Nothing diagnosable needs it — the host, the port and
//! whether the login was proven are all shown beside it.
//!
//! The counterpart rule is in [`crate::error::withheld`], which handles text that has
//! no field names for a list to work from. Two surfaces, two rules, balanced opposite
//! ways on purpose: here a name is read against a list and anything unvouched-for is
//! withheld; there every rule is a guess about somebody else's sentence, so only the
//! narrow ones fire.

/// The settings displayed with their values, and why each one is.
///
/// A setting that arrives displayed and is not written down here is a bug, and the second
/// half of the entry is where somebody has to say what makes displaying it safe. The list
/// is the decision; this is where it is reviewable.
///
/// lemonfiber's own settings come first, then the stack's. The two halves are one list
/// because they reach an operator through one surface: `/api/config` serves whatever is
/// in the file, and a file holds both.
pub const SHOWN: &[(&str, &str)] = &[
    // lemonfiber's own settings — the answers setup records, under its own prefix and
    // in the stack's namespace both.
    (
        super::USENET_KEY,
        "whether this stack downloads over Usenet at all, which decides what runs",
    ),
    (
        super::TORRENT_KEY,
        "whether this stack torrents at all, which decides whether a torrent client runs",
    ),
    (
        super::VPN_KEY,
        "whether a VPN carries the torrents, which decides whether a tunnel runs and the \
         torrent client sits inside it",
    ),
    (
        super::IP_ECHO_KEY,
        "the address the leak check asks each container for its public address",
    ),
    (
        super::AUTOSTART_ON_BATTERY_KEY,
        "whether a start at a login is allowed while this machine is on its battery, which \
         is off unless you turned it on",
    ),
    (
        super::MEMBER_KEYS_KEY,
        "whether household members may mint keys for themselves, which is off unless you \
         turned it on",
    ),
    (
        super::STUCK_SEARCH_AGAIN_KEY,
        "whether a download flagged on enough passes in a row is dropped, its release \
         blocklisted and its title searched for again, which is off unless you turned it on",
    ),
    (
        super::QUEUE_STRIKES_KEY,
        "how many passes in a row flag a download for one reason before it is acted on",
    ),
    (
        super::QUEUE_GRACE_MINUTES_KEY,
        "how many minutes a newly added download is left alone",
    ),
    (
        super::QUEUE_EVERY_MINUTES_KEY,
        "how many minutes apart the queue is looked at",
    ),
    (
        super::QUEUE_SLOW_DAYS_KEY,
        "how many days a download's estimate may run before it is slow",
    ),
    (
        super::IDEMPOTENCY_MINUTES_KEY,
        "how long an action sent under a key is remembered, so the same action sent again \
         is answered rather than run twice",
    ),
    (
        super::IDEMPOTENCY_KEYS_KEY,
        "how many actions sent under a key are remembered for each caller at once",
    ),
    (
        super::QUIET_HOURS_KEY,
        "the hours you would rather not be woken for, which hold everything but the \
         alerts that cannot wait",
    ),
    (
        super::BESIDE_KEY,
        "the ports standing beside an existing setup moved each service to, so the two do \
         not want the same ports",
    ),
    (
        super::PROJECT_KEY,
        "the Compose project lemonfiber manages, which is its own unless a setup that \
         was already here was adopted",
    ),
    (
        super::EXPLANATIONS_KEY,
        "whether the plain-language explanations are on, which is a display choice",
    ),
    (
        super::OFFLINE_KEY,
        "whether anything at all may leave this machine, which an operator who set it \
         has every reason to be able to confirm from here",
    ),
    (
        super::REACH_REGISTRY_KEY,
        "whether service images may be fetched, which explains a start that will not pull",
    ),
    (
        super::REACH_GUIDES_KEY,
        "whether the quality-guide source may be probed, which explains a check that reports \
         it did not look",
    ),
    (
        super::REACH_INDEXER_KEY,
        "whether an indexer key may be proven against the indexer, which explains a \
         credential recorded unverified",
    ),
    (
        super::REACH_USENET_KEY,
        "whether a Usenet login may be proven against the provider, for the same reason",
    ),
    (
        super::REACH_HOUSEHOLD_KEY,
        "whether the reason a request was turned down may be carried to the person who \
         asked, which decides whether passing it on is yours to do by hand",
    ),
    (
        super::REACH_UPDATES_KEY,
        "whether the list of releases may be asked which version is newest, which explains \
         a report that says it could not tell",
    ),
    (
        super::REACH_PLUGIN_SOURCE_KEY,
        "whether a plugin may be fetched from a git source you name, which explains an \
         install from one that was refused before anything was fetched",
    ),
    (
        super::REACH_CATALOGUE_KEY,
        "whether the catalogue may be asked for its index to resolve a plugin you install \
         by name, which explains an install by name that was refused before anything was \
         fetched",
    ),
    (
        super::REACH_POSTERS_KEY,
        "whether the poster of a title a member's search found may be fetched, which \
         explains a search whose titles show no picture",
    ),
    (
        super::REACH_WAKING_KEY,
        "whether the phones that asked to be woken may be, which explains a phone that hears \
         nothing until it is opened",
    ),
    (
        super::REACH_NTFY_KEY,
        "whether alerts may be delivered to an ntfy topic, which explains a topic that stays \
         quiet",
    ),
    (
        super::REACH_GOTIFY_KEY,
        "whether alerts may be delivered to a gotify server, which explains a server that \
         stays quiet",
    ),
    (
        super::REACH_WEBHOOK_KEY,
        "whether alerts may be posted to a webhook, which explains a webhook that is never \
         called",
    ),
    (
        super::REACH_APPRISE_KEY,
        "whether alerts may be delivered to an Apprise API, which explains one that stays \
         quiet",
    ),
    (
        super::EVENTS_ADDRESS_KEY,
        "the https address the stack's services tell the core what happened at, in place of \
         host.docker.internal and the port the web interface was served on, which explains \
         services that were never asked to tell it",
    ),
    (
        super::EVENTS_POLL_KEY,
        "how many seconds apart a service that cannot tell the core what happened as it \
         happens is looked at for it",
    ),
    (
        super::EXPOSED_KEY,
        "which admin services the operator wrote down as deliberately reachable, and why — \
         a record whose whole worth is that somebody can read it back",
    ),
    (
        super::UNMANAGED_KEY,
        "which parts of the stack the operator told lemonfiber to leave alone, and why — \
         a record whose whole worth is that somebody can read it back, and the one setting \
         whose effect is that lemonfiber stops doing something",
    ),
    (
        super::MEDIA_SERVER_MODE_KEY,
        "whether the media server runs in a container or on the host machine",
    ),
    (
        super::FRONT_DOOR_KEY,
        "which service the household is sent to — and, because it is named rather than \
         worked out, the one thing lemonfiber stops keeping right: a stack that later gains \
         a request surface still sends them to what this names",
    ),
    (
        crate::wiring::FILLS_KEY,
        "which service the operator chose to fill each capability, which is service names \
         and capability names and no credential — and the one setting whose value has to be \
         readable from the surface, because a substitution nobody can see is a wiring change \
         nobody can find",
    ),
    (
        crate::wiring::FILLS_WHY_KEY,
        "what the operator said about each of those choices, in their own words and with no \
         credential in it — the reason a substitution was made, which is worth as little as \
         the choice it explains if nobody can read it",
    ),
    (
        super::INDEXER_URL_KEY,
        "where searches are sent, and the first thing to check when none come back",
    ),
    (
        super::INDEXER_PROTOCOL_KEY,
        "whether the indexer serves Usenet or torrents, which decides what the indexer \
         aggregator holds it as",
    ),
    (
        super::INDEXER_VALIDATED_KEY,
        "whether the indexer key was proven before it was kept, never the key itself",
    ),
    (
        super::PROVIDER_HOST_KEY,
        "the Usenet server downloads are fetched from, which a diagnosis has to name",
    ),
    (
        super::PROVIDER_PORT_KEY,
        "the port that server is reached on, which is the other half of reaching it",
    ),
    (
        super::PROVIDER_TLS_KEY,
        "whether that connection is encrypted, which is a setting and not a secret",
    ),
    (
        super::PROVIDER_VALIDATED_KEY,
        "whether the provider login was proven before it was kept, never the login",
    ),
    // The settings something the stack runs reads.
    (
        super::DATA_ROOT_KEY,
        "the one path an operator has to get right, and the one they check first",
    ),
    (
        super::PUID_KEY,
        "the user id everything under the data root is owned by",
    ),
    (
        super::PGID_KEY,
        "the group id everything under the data root is owned by",
    ),
    (
        super::ZONE_KEY,
        "schedules and log timestamps are read in this zone",
    ),
    (
        crate::locale::SETTING,
        "the language and region a service presenting the house to the outside says it has",
    ),
    (
        super::LAN_BIND_KEY,
        "the address the household tier is published on, which an operator narrows by hand",
    ),
    (
        super::VPN_PROVIDER_KEY,
        "which provider's servers the tunnel dials, and not the account on them",
    ),
    (
        "VPN_COUNTRIES",
        "where the tunnel comes out, which is changed often and checked after",
    ),
    (
        super::VPN_PORT_FORWARDING_KEY,
        "whether a forwarded port is asked for at all",
    ),
    (
        "UMASK",
        "the file mode extracted downloads land on disk with",
    ),
    (
        "FLARESOLVERR_LOG_LEVEL",
        "how much the challenge solver writes to its own log",
    ),
    (
        "SEERR_LOG_LEVEL",
        "how much the request service writes to its own log",
    ),
    (
        "RECYCLARR_CRON",
        "when the quality sync runs, which explains a profile that has not moved",
    ),
    (
        "HOMEPAGE_ALLOWED_HOSTS",
        "the addresses the dashboard answers for, and a wrong one is why it refuses",
    ),
    (
        super::HOUSEHOLD_HOST_KEY,
        "the address the household's own links point at, which is where the front door is",
    ),
    (
        "DOMAIN",
        "the hostname real certificates are obtained for, which is public in the certificate",
    ),
];

/// Whether a setting's value is displayed as it was written.
///
/// Trimmed, because the name arrives from a file a person edits by hand and a leading
/// space is not a different setting — and a comparison that thought it was would withhold
/// on a name that is on the list, or worse, show on one that is not.
#[must_use]
pub fn in_full(name: &str) -> bool {
    let name = name.trim();
    SHOWN.iter().any(|(shown, _)| *shown == name)
}

/// A displayed value with anything after its question mark withheld.
///
/// The shape that catches people out, and the one the allow-list cannot see: an indexer's
/// address is worth showing and the key riding in its query string is not, and the two
/// arrive as one value. `INDEXER_URL` is the setting an operator pastes from an indexer's
/// own site, and some of those sites hand out the address with the key already in it.
///
/// A value that is allowed through therefore keeps its address and loses its parameters
/// wholesale. A query nobody reads is a smaller loss than a key everybody can.
///
/// [`crate::bundle::allowed`] does the same to the same value for the same reason, and
/// differs in one thing: it marks the query rather than dropping it, so a reader can see
/// where one key turns up twice. That is the whole of the difference, and it is why the
/// two are not one call.
///
/// A password written in front of the host goes the same way, for a reason the query's
/// is not: there the parameter's name belongs to whoever wrote the service, and here the
/// URI syntax itself says what a password is.
///
/// Kept with the rest of the withholding rather than here, because the same address
/// reaches an operator three ways — displayed, kept on a transport failure, and quoted
/// inside a sentence somebody else wrote — and a second copy of the rule is a second
/// place for it to be right in.
pub use crate::error::withheld::without_credentials;

/// Whether a line of a settings file may be shown with its value.
///
/// The door a file's line goes through, so that a value withheld at `/api/config` is
/// withheld in a drift diff of the same file too. Which is not what happened: the diff
/// read names against the marker list, so `OPENVPN_USER` — a provider's account number,
/// carrying no word any keyword rule knows — was printed in one field of a run that
/// withheld it in another.
///
/// Two languages meet in these files, and the shape of a name says which one it is
/// written in. An environment setting shouts: every name in a `.env` file and in a
/// Compose `environment:` block is upper case, and those are the names the allow-list is
/// about, so the allow-list answers for them. Compose's own schema is lower case
/// throughout — `image`, `network_mode`, `depends_on` — and those are structure rather
/// than settings, with no list that could vouch for them; the marker rule answers there,
/// as it did before, so a diff of the lines an operator actually edits still reads as a
/// diff.
///
/// What this costs is the allow-list's usual cost, in the place it is least felt: a
/// Compose environment line naming a setting nobody has argued for shows `(set, not
/// shown)` on both sides. What it buys is that the credential nobody thought of is
/// withheld there before anybody thinks of it.
#[must_use]
pub(crate) fn shown_in_a_file(name: &str) -> bool {
    let name = name.trim();
    if shouts(name) {
        return in_full(name);
    }
    !super::store::is_secret(name)
}

/// Whether a name is written the way an environment setting is written.
///
/// Upper case, and holding a letter to be upper case about — `PUID`, `OPENVPN_USER`,
/// `UN_SONARR_0_URL`. A name with a lower-case letter in it is Compose's own vocabulary
/// and not a setting this list has an opinion about.
fn shouts(name: &str) -> bool {
    name.chars().any(char::is_alphabetic) && !name.chars().any(char::is_lowercase)
}

#[cfg(test)]
mod tests;
