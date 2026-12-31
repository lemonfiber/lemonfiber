//! What an envelope calls itself.
//!
//! A `kind` is named here and nowhere else. Naming it at the emit site and again
//! in the contract is two literals that can drift, and the drift is a contract
//! describing a kind nobody emits.
//!
//! Nowhere else is enforced by the type rather than by a reader: a kind cannot be
//! built outside this module, so a call site cannot spell one out. Each kind is
//! declared once, in the list below, and [`ALL`] is generated from that list, so a
//! kind cannot exist without the contract reading it.

/// What an envelope calls itself, so a consumer can branch before parsing `data`.
///
/// Every value is a constant below. The field is private and there is no public
/// constructor, so the only kinds that exist are the ones [`ALL`] holds and the
/// contract describes.
///
/// It writes itself as the bare string it wraps, so the wrapper is a rule about
/// the source and changes nothing a caller reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(transparent)]
pub struct Kind(&'static str);

impl Kind {
    /// The kind as it is written on the wire.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(self.0)
    }
}
/// Declares each kind and [`ALL`] from one list.
macro_rules! kinds {
    ($($(#[doc = $doc:literal])* $name:ident = $wire:literal,)*) => {
        $($(#[doc = $doc])* pub const $name: Kind = Kind($wire);)*

        /// Every kind there is, in the order the list declares them.
        pub const ALL: &[Kind] = &[$($name,)*];
    };
}

kinds! {
    /// A session opened by proving the operator's password.
    ADMISSION = "admission",
    /// Another administrator of the media server given a new password, shown this once.
    ADMINISTRATOR_RESET = "administrator-reset",
    /// What adopting a setup already on this machine came to.
    ADOPTION = "adoption",
    /// One alert, at its onset or its resolution, as the stream says it happening.
    ALERT = "alert",
    /// What the operator will be told about, and what changing it came to.
    ALERTS = "alerts",
    /// The backup archives this machine has kept.
    ARCHIVES = "archives",
    /// Where a backup archive was written, and what it covers.
    BACKUP = "backup",
    /// How the line is shared, what that costs, and whether the clients keep to it.
    BANDWIDTH = "bandwidth",
    /// What standing lemonfiber beside an existing setup came to.
    BESIDE = "beside",
    /// When this machine last started, and what the run after it came to.
    BOOT = "boot",
    /// What a support bundle would hold, or where one went.
    BUNDLE = "bundle",
    /// Who the session or key a web API request carried proves it to be.
    CALLER = "caller",
    /// What this stack can do, as the credential that asked may do it.
    CAPABILITIES = "capabilities",
    /// What each service in the stack is for, and what became of the ones that went.
    CATALOGUE = "catalogue",
    /// The settings asked about, and what a change did to them.
    CONFIG = "config",
    /// What replacing the certificate a paired phone pins came to, or would cost.
    CERTIFICATE = "certificate",
    /// Every credential this stack holds, and what became of acting on one.
    CREDENTIALS = "credentials",
    /// One moment of what the stack is doing, as the dashboard assembles it.
    DASHBOARD = "dashboard",
    /// A challenge a phone signs to prove the operator for one mint.
    DEVICE_CHALLENGE = "device-challenge",
    /// A device key registered, to prove the operator from a phone.
    DEVICE_KEY = "device-key",
    /// Every device key this machine has registered, and what became of a revoke.
    DEVICE_KEYS = "device-keys",
    /// Authenticator metadata imported, and the device keys it revoked.
    DEVICE_KEY_METADATA = "device-key-metadata",
    /// A push endpoint registered, to wake a phone.
    PUSH_ENDPOINT = "push-endpoint",
    /// Every push endpoint, and what became of a removal.
    PUSH_ENDPOINTS = "push-endpoints",
    /// The public half of the key every wake is signed with, for a browser to subscribe
    /// with.
    PUSH_KEY = "push-key",
    /// What one wake was sent to say.
    WAKE = "wake",
    /// What the diagnostic checks found.
    DOCTOR = "doctor",
    /// Work that ended before it finished, and why.
    ENDED = "ended",
    /// A command could not do what was asked.
    ERROR = "error",
    /// Every form the stack declares.
    FORMS = "forms",
    /// The one address to hand somebody who lives here.
    FRONT_DOOR = "front-door",
    /// Every word this product explains.
    GLOSSARY = "glossary",
    /// Which app to use on which device.
    CLIENTS = "clients",
    /// What this machine keeps running for lemonfiber.
    HOSTING = "hosting",
    /// Everything lemonfiber changed, and how far each could be put back.
    HISTORY = "history",
    /// What the household asked for, member by member.
    HOUSEHOLD = "household",
    /// What one member can watch, as the media server answers it for them.
    HELD = "held",
    /// What the media server is playing now, for everybody or for one member.
    PLAYING = "playing",
    /// One title, as a member may see it, with where it is served.
    TITLE = "title",
    /// What a member was part-way through, and how far.
    PART_WAY = "part-way",
    /// A device granted to play on a member's own account.
    GRANT = "grant",
    /// How far a member got, as the media server now holds it.
    WATCHED = "watched",
    /// The live TV channels a member may watch, each with the programme on it now.
    CHANNELS = "channels",
    /// The live TV guide a member may watch: each channel's programmes from now.
    GUIDE = "guide",
    /// A channel's live stream opened for a member, on passes.
    TUNED = "tuned",
    /// Where a title plays from in a member's browser, on a pass.
    PLAY = "play",
    /// What a member's flag of a subtitle came to.
    SUBTITLE_FLAG = "subtitle-flag",
    /// What a member's approval of the code another device shows came to.
    APPROVAL = "approval",
    /// One page of what a member's search for a title found, under their limits.
    ASKABLE = "askable",
    /// Which kinds a member may ask for now, each with the units it is asked for in.
    ASKABLE_KINDS = "askable-kinds",
    /// What asking for a title on a member's behalf came to.
    ASKED = "asked",
    /// Where handing somebody's device the way onto the stack stands.
    HANDOFF = "handoff",
    /// What copying an operator's own records across came to.
    IMPORT = "import",
    /// What is still coming down inside the forms a teardown would stop.
    IN_FLIGHT = "in-flight",
    /// How the operator's own media server stands, or what connecting it would make there.
    CONNECTION = "connection",
    /// An account offered to somebody in the house.
    INVITATION = "invitation",
    /// Somebody taken out of the household, or what taking them would cost.
    REMOVAL = "removal",
    /// The name given to work that outlives the request that started it.
    JOB = "job",
    /// A key minted as a claim: the link that collects it, shown this once.
    KEY_CLAIM = "key-claim",
    /// Every key this machine has minted, and what became of a revoke.
    KEYS = "keys",
    /// What a lifecycle command did, or would have done.
    LIFECYCLE = "lifecycle",
    /// One line of a service's log.
    LOG = "log",
    /// What reading the services' logs came to.
    LOGS = "logs",
    /// Where what the log viewer showed was written, redacted.
    LOGS_EXPORTED = "logs-exported",
    /// What is already on this machine, before anything is proposed.
    MIGRATION = "migration",
    /// A key minted, with its secret, shown this once.
    MINTED_KEY = "minted-key",
    /// The music format chosen, and what became of applying it.
    MUSIC = "music",
    /// The newest few of each kind a surface can mark as new, by what names them.
    NEWS = "news",
    /// Every item a surface can mark as new, newest first within each kind.
    NEWS_ITEMS = "news-items",
    /// Everything that leaves this machine, and what the stack's own services reach.
    OUTBOUND = "outbound",
    /// What a phone is handed to pair with this stack.
    PAIRING = "pairing",
    /// What setting the web interface's password came to.
    PASSWORD = "password",
    /// What pausing or resuming every download client came to, client by client.
    PAUSING = "pausing",
    /// What the plugin catalogue offers to install, or why it was not read.
    PLUGIN_CATALOGUE = "plugin-catalogue",
    /// What a plugin's source claims, held to what this build publishes.
    PLUGIN_CLAIMS = "plugin-claims",
    /// What a plugin's conformance recordings come to against the contracts it speaks.
    PLUGIN_CONFORMANCE = "plugin-conformance",
    /// What anybody has said about the images a plugin pins.
    PLUGIN_PROVENANCE = "plugin-provenance",
    /// Each run proof of a plugin, run and recorded.
    PLUGIN_RECORDING = "plugin-recording",
    /// Every plugin installed on this machine, and what installing one came to.
    PLUGINS = "plugins",
    /// What starting or stopping would do, before it is done.
    PREVIEW = "preview",
    /// Where each service in the stack comes from, and under what licence.
    PROVENANCE = "provenance",
    /// One line the container engine wrote while pulling images.
    PULL = "pull",
    /// The quality choice, what it means, and what a command did with it.
    QUALITY = "quality",
    /// What could be put right, and what became of the ones agreed to.
    REPAIR = "repair",
    /// What standing in place of a setup already here came to.
    REPLACEMENT = "replacement",
    /// Whether what a stream opened again hands back holds every alert raised since.
    REPLAY = "replay",
    /// What a full reset did, or would do.
    RESET = "reset",
    /// What a restore would overwrite, or what it put back.
    RESTORE = "restore",
    /// What seeding wired, and what it left for a re-run.
    SEED = "seed",
    /// Where this copy of lemonfiber stands, and what moving it would come to.
    SELF_UPDATE = "self-update",
    /// How the web surface is served: the certificate it presents and the name it answers to.
    SERVED = "served",
    /// What setup settled on.
    SETUP = "setup",
    /// A code a member signs in by, or the sign-in by a code still waiting.
    SIGN_IN_CODE = "sign-in-code",
    /// What signing out came to: whether a session this run held was ended.
    SIGNED_OUT = "signed-out",
    /// Where the disk stands, where the room went, and what could be got back.
    SPACE = "space",
    /// One line said while services are starting: what the container engine wrote, or
    /// what the wait after it is still waiting for.
    START = "start",
    /// How the stack runs without lemonfiber.
    STACK = "stack",
    /// What the web API composes its routes and its answers from.
    STANDING = "standing",
    /// The grant to play of a member whose client spoke, and until when it holds.
    RENEWED = "renewed",
    /// How many live streams whose passes lapsed unrenewed were closed.
    UNTUNED = "untuned",
    /// Where a message goes: every back-end alerts are delivered to.
    NOTIFY = "notify",
    /// The ways a member may be told that something they asked for is ready.
    NOTIFY_MINE = "notify-mine",
    /// Which service told of an event it posted, handed on.
    NOTIFY_HEARD = "notify-heard",
    /// What each service is doing.
    STATUS = "status",
    /// One step of a walkthrough, said the moment it is true.
    STEP = "step",
    /// What letting one completed download go costs, and what became of letting it.
    STOP_SEEDING = "stop-seeding",
    /// Everything lemonfiber keeps on this machine, and what became of it.
    STORED = "stored",
    /// The items whose downloads are stuck.
    STUCK = "stuck",
    /// The subtitle finder, and what a subtitles command did with it.
    SUBTITLES = "subtitles",
    /// The household's subtitle languages, by name alone.
    SUBTITLE_LANGUAGES = "subtitle-languages",
    /// Cross-seeding, and what a cross-seed command did with it.
    CROSS_SEED = "cross-seed",
    /// Announce-driven grabbing, and what an announce command did with it.
    ANNOUNCE = "announce",
    /// Whether the record of viewing works, and what a playback-stats command did with it.
    PLAYBACK_STATS = "playback-stats",
    /// Where library cleanup stands, and what a cleanup command did.
    CLEANUP = "cleanup",
    /// Where the metrics pipeline stands, and what a metrics command did with it.
    METRICS = "metrics",
    /// One dashboard of the metrics pipeline, its panels drawn over a range.
    METRICS_DASHBOARD = "metrics-dashboard",
    /// A member's own viewing history, and what hiding or showing it did.
    VIEWING_HISTORY = "viewing-history",
    /// Each automation the stack runs, with whether it works.
    AUTOMATIONS = "automations",
    /// Where one item is in the pipeline.
    TRACE = "trace",
    /// What putting back the last repair came to.
    UNDO = "undo",
    /// What taking lemonfiber off this machine would come to, or came to.
    UNINSTALL = "uninstall",
    /// What moving the stack onto this build's pinned versions would change, or came to.
    UPDATE = "update",
    /// What upgrading existing content did, or would do.
    UPGRADE = "upgrade",
    /// What one hourly wake learned of the line and of the newest lemonfiber.
    UPKEEP = "upkeep",
    /// The versions in play: the binary, and the stack it operates.
    VERSION = "version",
    /// A walkthrough's outcome.
    WALKTHROUGH = "walkthrough",
    /// Whether a walkthrough is worth offering this stack, and which one.
    WALKTHROUGH_OFFER = "walkthrough-offer",
    /// A supervision run's findings.
    WATCH = "watch",
    /// What the outside watcher sees, beside what each of its monitors covers.
    WATCHER = "watcher",
    /// The backup or restore running on this machine now, or none.
    COPYING = "copying",
    /// What the download queue holds that is wedged, and what the newest runs did to it.
    QUEUE = "queue",
    /// Where a setup run stands, and what it is still asking for.
    WIZARD = "wizard",
    /// One glossary term.
    WORD = "word",
    /// What this stack wires to what, and how each link was settled.
    WIRING = "wiring",
    /// A change of which service fills a capability, and what it costs.
    SUBSTITUTION = "substitution",
    /// Every setting and secret the services read, and what changing a setting came to.
    SETTINGS = "settings",
    /// What setup settled, and whether this stack is set up.
    SETTLED = "settled",
    /// What one minute's look at a run-and-exit service came to.
    RAN = "ran",
}

/// Raw bytes and their media type: a picture, a support bundle, a published document.
///
/// Declared apart from [`ALL`], because the contract publishes no envelope for it: a
/// surface hands the bytes over as they are.
pub const OCTETS: Kind = Kind("octets");
