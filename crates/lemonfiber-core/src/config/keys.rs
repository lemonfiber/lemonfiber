//! Every name lemonfiber writes into the environment file, and the list of them.
//!
//! Apart from the rest of `config` because they are a different kind of thing: the
//! module around them decides what a recorded value comes to, and these decide
//! nothing at all — they are the vocabulary that reading and writing both quote.
//! Holding them here is also what keeps that module inside one sitting as the stack
//! gains settings, which is the one thing about it certain to keep happening.
//!
//! The keys the reachability switches and the resend bounds own live beside them and
//! are imported here, because the list below has to name every setting lemonfiber
//! has — and a list that names all but a few is one nothing can be held to.

use super::healing::{
    QUEUE_EVERY_MINUTES_KEY, QUEUE_GRACE_MINUTES_KEY, QUEUE_SLOW_DAYS_KEY, QUEUE_STRIKES_KEY,
};
use super::polling::EVENTS_POLL_KEY;
use super::reaching::{
    OFFLINE_KEY, REACH_APPRISE_KEY, REACH_CATALOGUE_KEY, REACH_GOTIFY_KEY, REACH_GUIDES_KEY,
    REACH_HOUSEHOLD_KEY, REACH_INDEXER_KEY, REACH_NTFY_KEY, REACH_PLUGIN_SOURCE_KEY,
    REACH_POSTERS_KEY, REACH_REGISTRY_KEY, REACH_UPDATES_KEY, REACH_USENET_KEY, REACH_WAKING_KEY,
    REACH_WEBHOOK_KEY,
};
use super::resending::{IDEMPOTENCY_KEYS_KEY, IDEMPOTENCY_MINUTES_KEY};
use crate::wiring::{FILLS_KEY, FILLS_WHY_KEY};

/// The setting recording that a Usenet provider is configured.
///
/// lemonfiber's own answers live in the same file as the stack's settings,
/// under a prefix of its own. Compose is handed the file and will pass these to
/// containers that ask for them, which nothing does — the alternative, a second
/// configuration file, would mean an operator keeping two things in step.
pub const USENET_KEY: &str = "LEMONFIBER_USENET";

/// The setting recording that a VPN and torrent client are configured.
pub const TORRENT_KEY: &str = "LEMONFIBER_TORRENT";

/// The setting recording whether a VPN carries the torrent traffic: off where the
/// operator chose torrents without one.
pub const VPN_KEY: &str = "LEMONFIBER_VPN";

/// The IP-echo service the leak check asks each container for its public
/// address.
///
/// A plain endpoint that answers with the caller's address and nothing else, so
/// the check runs `wget` against it from inside the containers rather than
/// lemonfiber reaching the network on their behalf.
pub(crate) const DEFAULT_IP_ECHO: &str = "https://ifconfig.me";

/// A second, independent source asked alongside the first.
///
/// Two rather than one because the entire leak verdict is a comparison against
/// what these report: a single source that is misconfigured, cached behind a
/// proxy, or simply wrong returns a plausible address, and the check says `pass`
/// while traffic leaves in the clear. Two that disagree cannot both be trusted,
/// and saying so is the only honest answer available.
pub(crate) const SECOND_IP_ECHO: &str = "https://icanhazip.com";

/// The setting naming the IP-echo service, or switching leak detection off.
pub(crate) const IP_ECHO_KEY: &str = "LEMONFIBER_IP_ECHO";

/// The setting that switches the plain-language explanations off.
///
/// On unless it is explicitly turned off, which is the right way round: somebody
/// meeting this vocabulary for the first time does not know there is a setting to
/// look for, and somebody who finds the explanations patronising knows exactly what
/// they want to stop.
pub const EXPLANATIONS_KEY: &str = "LEMONFIBER_EXPLANATIONS";

/// The setting that lets a start at a login happen while this machine is on its
/// battery.
///
/// Off unless it is explicitly turned on, which is the opposite way round from the
/// explanations and for the opposite reason: a media stack started on a battery
/// empties one in an afternoon, and an operator who wants that has a reason for it
/// while an operator who gets it by default has an afternoon ruined. A desktop with
/// no battery to read is unaffected either way — nothing here holds back a machine
/// that could not say where its power comes from.
pub const AUTOSTART_ON_BATTERY_KEY: &str = "LEMONFIBER_AUTOSTART_ON_BATTERY";

/// The setting that lets a household member mint a key scoped to themselves.
///
/// Off unless the operator turns it on: a member's key carries that member's requests
/// and viewing to whatever program holds it, and that is the operator's to allow. Turning
/// it off stops new mints; keys members already minted stay until somebody revokes them.
pub const MEMBER_KEYS_KEY: &str = "LEMONFIBER_MEMBER_KEYS";

/// The setting that lets lemonfiber heal the queue: each item flagged for one reason on
/// enough consecutive passes is dropped from its client by its curator, its release
/// blocklisted, and its title searched for again.
///
/// Off unless the operator turns it on, because it removes a download nobody asked to
/// lose; the queue is only classified while it is off.
pub const STUCK_SEARCH_AGAIN_KEY: &str = "LEMONFIBER_STUCK_SEARCH_AGAIN";

/// The hours the operator does not want waking for, as `HH:MM-HH:MM`.
///
/// Read in the zone `TZ` names, which is the same zone the stack hands every container,
/// so the window lands on the household's own evening rather than on UTC's.
pub(crate) const QUIET_HOURS_KEY: &str = "LEMONFIBER_QUIET_HOURS";

/// The zone the stack runs in.
///
/// Not lemonfiber's own setting — it is the stack's, handed to every container by the
/// project, and read here so a window means the same hour inside and out.
pub(crate) const ZONE_KEY: &str = lemonfiber_manifest::container::ZONE;

/// The zone the project hands every container when nothing names one.
///
/// The one the quiet window is read in too: a window read in a different zone from the
/// containers it is about would be quiet at the wrong hour and agree with nothing.
pub(crate) const DEFAULT_ZONE: &str = "Europe/Amsterdam";

/// The retired setting that named a Compose file layered over the stack's own.
///
/// Not read: the operator's overlay is `overlay.yml` in lemonfiber's configuration
/// directory, and a path still recorded here is named by the doctor with where to move
/// it.
pub(crate) const OVERLAY_KEY: &str = "LEMONFIBER_OVERLAY";

/// Where standing lemonfiber beside a setup already here moved each service to listen,
/// as `service:from=to` for each, so a second copy can be evaluated without moving the
/// first out of the way.
pub(crate) const BESIDE_KEY: &str = "LEMONFIBER_BESIDE";

/// The Compose project lemonfiber manages.
///
/// Its own by default. Set only by adopting a setup that was already here, which is
/// what makes lemonfiber a control surface over somebody else's stack rather than a
/// second stack beside it.
pub(crate) const PROJECT_KEY: &str = "LEMONFIBER_PROJECT";

/// The admin services the operator has said out loud they meant to expose.
///
/// The diagnosis offers to stop reporting an exposed admin surface "if you meant
/// it", and until this existed there was nowhere to say so — a remedy offering an
/// action nobody could take. This is where it is taken.
///
/// A name and a reason, because a name on its own records that somebody clicked
/// past a warning and nothing about why. The reason is what a person reading this
/// file in a year, or reading a support bundle, is actually served by, and it is the
/// same standard the displayed-settings register is held to.
///
/// `sonarr=it is behind the reverse proxy I already run,radarr=the same`
pub const EXPOSED_KEY: &str = "LEMONFIBER_EXPOSED";

/// The areas the operator has told lemonfiber to leave alone.
///
/// Pairs of `area=reason`, comma-separated, the same shape the register of
/// deliberately exposed services takes: it is a decision, and a decision recorded
/// without why is a note that somebody once wanted something and nothing about what
/// they knew. Both halves have to be there; how good the reason is is not judged,
/// which is where the two registers part company and why.
///
/// What an area covers, and what a declaration does and does not stop, is written in
/// [`crate::unmanaged`].
///
/// `config/recyclarr=my own profiles live in here,sonarr=I tune this one by hand`
pub(crate) const UNMANAGED_KEY: &str = "LEMONFIBER_UNMANAGED";

/// The setting naming where downloads and the library are kept.
///
/// The one location the storage contract rests on: the compose driver mounts it
/// and the storage checks probe it. It is the stack's own setting rather than
/// one of lemonfiber's, so it carries no prefix. It holds a path on this machine, or an
/// NFS export written `nfs://<server>/<export>`.
pub const DATA_ROOT_KEY: &str = "DATA_ROOT";

/// The NFS server the retired NAS overlay mounted the data from.
pub(crate) const NAS_HOST_KEY: &str = "NAS_HOST";

/// The export on that server the retired NAS overlay mounted.
pub(crate) const NAS_EXPORT_KEY: &str = "NAS_EXPORT";

/// The user id the service containers run as.
pub(crate) const PUID_KEY: &str = lemonfiber_manifest::container::PUID;

/// The group id the service containers run as.
pub(crate) const PGID_KEY: &str = lemonfiber_manifest::container::PGID;

/// The interface the household tier is published on.
pub const LAN_BIND_KEY: &str = "LAN_BIND";

/// The VPN provider the tunnel connects through.
///
/// Read by the port-forward check for one purpose: to name a provider's known
/// trap when port forwarding was asked for but no port arrived. It never decides
/// whether the tunnel itself works.
pub(crate) const VPN_PROVIDER_KEY: &str = "VPN_PROVIDER";

/// The setting recording whether server-side port forwarding was asked for.
///
/// Only some providers offer it, so a stack on one that does not leaves this off,
/// and the port-forward check reads that as "does not apply" rather than a fault.
pub(crate) const VPN_PORT_FORWARDING_KEY: &str = "VPN_PORT_FORWARDING";

/// The setting selecting how the media server is served: in a container or on the host.
///
/// A single switch is the whole of the difference between the two modes — the
/// compose stack drops one service and the URLs change, nothing more. Absent
/// where the operator runs no media server at all.
pub(crate) const MEDIA_SERVER_MODE_KEY: &str = "MEDIA_SERVER_MODE";

/// The `https` address the stack's services reach the core's web surface at to tell it
/// what happened, in place of `host.docker.internal` and the port kept for them.
pub const EVENTS_ADDRESS_KEY: &str = "LEMONFIBER_EVENTS_ADDRESS";

/// The address the household's own links are pointed at.
///
/// The stack's, and the one thing in it that says where this machine is reached
/// from another device in the house. It ships pointed at this machine and nowhere
/// else, which is the right default for a machine nobody has told where it is and
/// the wrong address to hand anybody.
pub const HOUSEHOLD_HOST_KEY: &str = "HOMEPAGE_VAR_LAN_HOST";

/// The setting the address the household reaches this machine at is recorded under.
pub const HOUSEHOLD_HOST_SETTING: &str = lemonfiber_manifest::container::LAN_HOST;

/// The domain the stack's proxy publishes the household's services under.
///
/// The stack's, and what its proxy writes every route a plugin's household service is
/// reached at in front of — so what the household is handed for one is that route, at
/// that domain.
pub(crate) const DOMAIN_KEY: &str = "DOMAIN";

/// The service the operator chose to send the household to, by the id the stack
/// declares it under.
///
/// lemonfiber's own answer rather than the stack's, so it carries lemonfiber's
/// prefix. What a name here may be is [`crate::door`]'s to decide and not this
/// module's: the question is which tier a service is published on, and the answer
/// belongs where the rest of that reasoning already lives.
pub(crate) const FRONT_DOOR_KEY: &str = "LEMONFIBER_FRONT_DOOR";

/// The base URL of the indexer the operator gave at setup.
pub(crate) const INDEXER_URL_KEY: &str = "INDEXER_URL";

/// The indexer's API key. A secret, held here the way the stack holds its others.
pub const INDEXER_APIKEY_KEY: &str = "INDEXER_APIKEY";

/// The protocol the operator's indexer serves, `torrent` or `usenet`: read only on a
/// stack downloading over both, where setup asks it, since a stack downloading over one
/// downloads over that one alone.
pub(crate) const INDEXER_PROTOCOL_KEY: &str = "INDEXER_PROTOCOL";

/// The three settings the operator's indexer is handed to the indexer search from.
pub(crate) const INDEXER_KEYS: [&str; 3] =
    [INDEXER_URL_KEY, INDEXER_APIKEY_KEY, INDEXER_PROTOCOL_KEY];

/// Whether the indexer credential was proven against the live service before it
/// was kept.
///
/// Off records a credential the operator chose to proceed with unverified, so a
/// later diagnosis can point at it rather than trusting it silently.
pub(crate) const INDEXER_VALIDATED_KEY: &str = "INDEXER_VALIDATED";

/// The Usenet provider's hostname.
pub(crate) const PROVIDER_HOST_KEY: &str = "USENET_HOST";

/// The port the Usenet provider answers NNTP on.
pub const PROVIDER_PORT_KEY: &str = "USENET_PORT";

/// The Usenet account username.
pub(crate) const PROVIDER_USER_KEY: &str = "USENET_USER";

/// The Usenet account password. A secret, held the way the stack holds its others.
pub const PROVIDER_PASS_KEY: &str = "USENET_PASS";

/// Whether the Usenet connection uses TLS.
pub(crate) const PROVIDER_TLS_KEY: &str = "USENET_TLS";

/// The five settings the Usenet login is made of.
pub(crate) const PROVIDER_LOGIN_KEYS: [&str; 5] = [
    PROVIDER_HOST_KEY,
    PROVIDER_PORT_KEY,
    PROVIDER_TLS_KEY,
    PROVIDER_USER_KEY,
    PROVIDER_PASS_KEY,
];

/// Whether the Usenet login was proven before it was kept — off records one the
/// operator chose to proceed with unverified.
pub(crate) const PROVIDER_VALIDATED_KEY: &str = "USENET_VALIDATED";

/// The environment key holding the media server's administrator password.
///
/// The bundled media server generates no key on disk and asks for an account to be created,
/// so seeding mints this password, sets it by driving its own first-run setup, and records
/// it here — the same shape as the torrent client's, and the credential the request
/// service's identity wiring reads back. The account name is `MEDIA_SERVER_ADMIN_USER`.
pub const IDENTITY_SOURCE_ADMIN_PASSWORD_KEY: &str = "IDENTITY_SOURCE_ADMIN_PASSWORD";

/// The name of the stack's own Usenet indexer aggregator's administrator.
pub(crate) const USENET_AGGREGATOR_ADMIN_USER: &str = "admin";

/// The name of the stack's own listening server's first account.
pub(crate) const LISTENING_SERVER_USER: &str = "admin";

/// The name of the media server's administrator account lemonfiber creates at setup — the
/// household's own account, one source of truth for the name so the first-run driver
/// creates it, the request service's identity wiring signs in with it, and a trace's
/// library read authenticates as it, all under the same name.
pub(crate) const MEDIA_SERVER_ADMIN_USER: &str = "admin";

/// The device the administrator's password is proven on: one of its own, since a media server
/// ends the session an account has on a device when it signs in there again, and the media
/// server's adapter keeps its session on the device named [`crate::PRODUCT`].
pub(crate) const PROVING_DEVICE: &str = "lemonfiber-proving";

/// The name of the stack's own torrent client's web UI account.
///
/// Separate from the media server's although both spell it `admin`: they are two
/// services, and either may change without the other.
pub(crate) const TORRENT_USER: &str = "admin";

/// What a setting holding the password a service is reached with ends in, after the
/// service it is for.
///
/// One of the [`CREDENTIAL_SUFFIXES`], so no plugin's setting is spelled onto one.
pub(crate) const PASSWORD_SUFFIX: &str = "_PASSWORD";

/// What a setting holding the account a service is reached under ends in, after the
/// service it is for.
///
/// One of the [`CREDENTIAL_SUFFIXES`], so no plugin's setting is spelled onto one.
pub(crate) const USERNAME_SUFFIX: &str = "_USERNAME";

/// What the setting a service's own key is published under ends in.
pub(crate) const API_KEY_SUFFIX: &str = "_API_KEY";

/// What the setting holding the password lemonfiber minted for a media server's
/// administrator ends in.
///
/// The bundled media server's comes out as [`IDENTITY_SOURCE_ADMIN_PASSWORD_KEY`], and a
/// plugin's standing in for it as one in the plugin's own namespace, so the stack's
/// administrator password is never read for, or sent to, a plugin's server.
pub(crate) const ADMIN_PASSWORD_SUFFIX: &str = "_ADMIN_PASSWORD";

/// What a setting holding a value a plugin's recipe captured ends with, after the
/// plugin's id and the declared `[[secret]]`'s, spelled by [`for_plugin`].
///
/// Apart from [`CREDENTIAL_SUFFIXES`], which are what a service is reached with: a
/// captured value is the plugin's to hold, and no adapter of lemonfiber's reads one.
pub(crate) const CAPTURED_SUFFIX: &str = "_SECRET";

/// Every ending a setting holding one service's credential is given, so a name computed
/// for one service can be checked against every name another's would take.
pub(crate) const CREDENTIAL_SUFFIXES: [&str; 4] = [
    API_KEY_SUFFIX,
    PASSWORD_SUFFIX,
    USERNAME_SUFFIX,
    ADMIN_PASSWORD_SUFFIX,
];

/// What a setting holding a credential of an installed plugin's service starts with,
/// before the service's id.
///
/// A plugin's id is a stranger's choice. Without a namespace of its own, a service
/// called after a setting this build or the stack already keeps — the media server's
/// administrator, another service's password — would have that setting read and handed
/// to it as its own credential.
pub(crate) const PLUGIN_SETTING: &str = "PLUGIN_";

/// A setting named for one service: its id as an environment name spells it, and then
/// what the setting holds.
pub(crate) fn for_service(id: &str, holds: &str) -> String {
    format!("{}{holds}", lemonfiber_manifest::environment_name(id))
}

/// A setting named for one installed plugin's service: [`PLUGIN_SETTING`], the plugin's
/// id and then the service's, each as an environment name spells it with every `_`
/// written twice and one `_` between them, and then what it holds.
///
/// The plugin is in it because a service's id is the plugin's choice, and a later
/// plugin with a service of the same id is somebody else: keyed by the service alone,
/// a password one plugin's service was given would be handed to the next.
///
/// Written twice so no two of these meet. A service's id is a DNS label, so it begins
/// and ends with a letter or a digit, and every ending in [`CREDENTIAL_SUFFIXES`] is one
/// `_` and then a letter. So read from the left, the first run of `_` of odd length ends
/// where the plugin's id does, and the next one is where the service's id stops: the
/// name gives back both ids and the ending it was made of.
pub(crate) fn for_plugin(plugin: &str, id: &str, holds: &str) -> String {
    let doubled = |named: &str| lemonfiber_manifest::environment_name(named).replace('_', "__");
    format!("{PLUGIN_SETTING}{}_{}{holds}", doubled(plugin), doubled(id))
}

/// Every setting lemonfiber names.
///
/// Declared rather than discovered. The guard that checks nothing is displayed with its
/// value without a reason written down needs to know which settings exist, and until this
/// list it knew only the ones the embedded stack declares — which is every namespace
/// except lemonfiber's own, the one where setup collects a Usenet password and an indexer
/// key. A guard that cannot see the settings that matter most is a guard that reports on
/// somebody else's file.
///
/// Reading them back out of this module's source would answer the same question and go
/// stale the first time somebody writes a name inline, so the list is the declaration and
/// a test holds the writer to it: what [`crate::wizard::Wizard::plan`] produces may only
/// be named here.
///
/// Seeding is not held to this list. What it records is partly computed — a key is
/// published under the id of the service it was read from — so the names cannot be
/// declared ahead of knowing the stack.
pub const SETTINGS: &[&str] = &[
    USENET_KEY,
    TORRENT_KEY,
    VPN_KEY,
    IP_ECHO_KEY,
    OFFLINE_KEY,
    REACH_REGISTRY_KEY,
    REACH_GUIDES_KEY,
    REACH_INDEXER_KEY,
    REACH_USENET_KEY,
    REACH_HOUSEHOLD_KEY,
    REACH_UPDATES_KEY,
    REACH_PLUGIN_SOURCE_KEY,
    REACH_CATALOGUE_KEY,
    REACH_POSTERS_KEY,
    REACH_WAKING_KEY,
    REACH_NTFY_KEY,
    REACH_GOTIFY_KEY,
    REACH_WEBHOOK_KEY,
    REACH_APPRISE_KEY,
    EVENTS_ADDRESS_KEY,
    EVENTS_POLL_KEY,
    EXPLANATIONS_KEY,
    AUTOSTART_ON_BATTERY_KEY,
    MEMBER_KEYS_KEY,
    STUCK_SEARCH_AGAIN_KEY,
    QUEUE_STRIKES_KEY,
    QUEUE_GRACE_MINUTES_KEY,
    QUEUE_EVERY_MINUTES_KEY,
    QUEUE_SLOW_DAYS_KEY,
    IDEMPOTENCY_MINUTES_KEY,
    IDEMPOTENCY_KEYS_KEY,
    PROJECT_KEY,
    BESIDE_KEY,
    QUIET_HOURS_KEY,
    EXPOSED_KEY,
    UNMANAGED_KEY,
    DATA_ROOT_KEY,
    PUID_KEY,
    PGID_KEY,
    VPN_PROVIDER_KEY,
    VPN_PORT_FORWARDING_KEY,
    MEDIA_SERVER_MODE_KEY,
    INDEXER_URL_KEY,
    INDEXER_APIKEY_KEY,
    INDEXER_PROTOCOL_KEY,
    INDEXER_VALIDATED_KEY,
    PROVIDER_HOST_KEY,
    PROVIDER_PORT_KEY,
    PROVIDER_USER_KEY,
    PROVIDER_PASS_KEY,
    PROVIDER_TLS_KEY,
    PROVIDER_VALIDATED_KEY,
    IDENTITY_SOURCE_ADMIN_PASSWORD_KEY,
    super::credentials::ORDINALS_KEY,
    FRONT_DOOR_KEY,
    FILLS_KEY,
    FILLS_WHY_KEY,
    ZONE_KEY,
    crate::locale::SETTING,
];

/// What a minted replacement's name ends in, after the name of the credential it
/// replaces, while the service has not taken it yet.
pub const PENDING_SUFFIX: &str = "_PENDING";
