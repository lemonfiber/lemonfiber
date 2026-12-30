//! Talking to the services themselves, to wire them to each other.
//!
//! One implementation per API *shape*, selected by the API a service's `native` names
//! and never by service name, so a service that reuses an existing shape needs no Rust
//! at all.

use std::time::Duration;

use async_trait::async_trait;

use lemonfiber_error::{Diagnose, Problem, Remedy};

mod addressing;
mod aggregators;
mod announce_rules;
mod announcing;
mod applications;
mod applying;
mod arrivals;
mod asking;
mod carrying;
mod catalogue;
mod clearing;
mod clients;
mod collecting;
mod crossseeding;
mod curator_id;
mod declaring;
mod declining;
mod encrypting;
mod extracting;
mod failure;
mod fetching;
mod filing;
mod fronting;
mod fulfilling;
mod furnishing;
mod gating;
mod guarding;
mod household;
mod languages;
mod metering;
mod minor;
mod monitoring;
mod notices;
mod ownership;
mod peering;
mod providers;
mod proxying;
mod quality;
mod recorded;
mod recounting;
mod rendering;
mod reporting;
mod requests;
mod routing_out;
mod scoring;
mod screening;
mod searching;
mod showing;
mod solving;
mod sourcing;
pub mod stage;
mod subtitles;
mod syncing;
mod throttling;
mod trace;
mod tuning;
mod tunnelling;
mod upkeep;

pub use addressing::{Address, Addressing};
pub use aggregators::{Aggregator, AggregatorAt, Aggregators, KnownAggregator, PullsIndexers};
pub use announce_rules::{
    AnnounceChoices, AnnounceFilterSet, AnnounceOriginal, AnnounceRule, AnnounceWants, CapPer,
    ChoiceDestination, FilterSettled, HandedFilter, HandedFilters, OriginalStanding,
    OriginalSwitch, RuleCap, SettledFilter,
};
pub use announcing::{
    AnnounceChannel, AnnounceChannelState, AnnounceDecision, AnnounceDestination,
    AnnounceDestinations, AnnounceFilter, AnnounceReplay, AnnounceTarget, AnnounceTested,
    AnnounceUncaught, AnnounceUnparsed, Announcing, GrabCap, HeldBecause, HeldMatch, TEST_FILTER,
};
pub use applications::{AppSync, Application, ApplicationKind, RegisteredApplication};
pub use applying::{may_restart, on_restart, Applied, Handed, Restart};
pub use arrivals::{Arrivals, LeftOff};
pub use asking::{Approving, Asking, Headroom, Holding, Left, Quota};
pub use carrying::{Carried, Carrying, Record};
pub use catalogue::{AddPlan, Added, Catalogue, CatalogueEntry};
pub use clearing::{Clearing, CuratedFile, DeletedFile, Deletion};
pub use clients::{
    Category, ClientProbe, Credential, Download, DownloadClient, Endpoint, FulfilmentTarget,
    Protocol, QualityProfile, Queue, QueueDepth, Queued, Queues, RegisteredClient,
    RegisteredFolder, RegisteredTarget, RootFolder, Seeded, Seeding, TargetFiling, TransferState,
    Transfers, COMPLETED_FROM,
};
pub use collecting::{
    AskedWith, BookAsk, BookCurating, BookUnit, Candidate, CandidateState, Candidates, CuratedUnit,
    MusicAsk, MusicCurating, MusicUnit, Profile,
};
pub use crossseeding::{
    CredentialTaken, CrossSeedAsked, CrossSeedClient, CrossSeedCredentials, CrossSeedFileTested,
    CrossSeedIndexer, CrossSeedIndexers, CrossSeedLink, CrossSeedMatch, CrossSeedPass,
    CrossSeedPaths, CrossSeedStarted, CrossSeedTestFile, CrossSeedTested, CrossSeeding,
    IndexerAnswered, IndexerCredential, MatchDecision, MatchedItem, TestFileMatch, TorznabFeed,
    CROSS_SEED_TEST_FILE,
};
pub use curator_id::{CuratorId, TextFrom, SUBTITLE_TEXT_IDS, TEXT_IDS};
pub use declaring::{
    joined, spelled_as_a_space, Addressee, Answered, Answers, Bound, BytePath, Declared, Declaring,
    Held, InQuery, LivePath, Locations, Naming, Ports, Presentation, Question, Statuses, Token,
    TokenField, Undeclarable, BASE, ITEM, MAY, PLAY, SPACE, SPACE_MOST, STREAM_NAME, TOKEN,
};
pub use declining::{
    ActedOn, ClaimMade, Claimed, ClaimedAt, Claiming, Claims, CodeUsed, Declinable, Declined,
    Declining, HoldAside, Invitations, KeyHeld, Lapsed, LeftBecause, LockStanding, LockUntold,
    LockedOut, LockedOuts, LocksOf, TakenBack, UnreadLock,
};
pub use encrypting::Encrypting;
pub use extracting::{Curated, Extracting, Extraction};
pub use failure::{not_yet, told, updating, Failure, ASK_FOR_REPAIRS};
pub use fetching::{Fetching, Pulling};
pub use filing::{Filed, Filing};
pub use fronting::{Allowing, AppKeys, Astray, Dated, Fronted, OutsideAccount, OutsideServer};
pub use fulfilling::{
    CuratedSeason, CuratedTitle, DownloadState, DownloadedEpisode, Downloading, Fulfilling,
    Grabbed, TitleRequest,
};
pub use furnishing::{FiledAt, Furnished, Furnishing};
pub use gating::{
    Admitted, GateEntry, GateOutcome, GateRecord, Gated, Gating, PlexLink, PlexMember, Target,
    PLEX_PORT,
};
pub use guarding::{Guarded, Guarding, Presented, Tried};
pub use household::{
    Access, Allowed, Certificate, Household, Locks, Member, NamedLibrary, Opening, Playback,
    Session, SignInCode, Signed, TakenOut, Unrated, Untried,
};
pub use languages::{is_language, language_code, language_name, ISO_639_1};
pub use metering::{Metering, Moved};
pub use minor::{optional_since, since, since_in, OPTIONAL_SINCE, SINCE};
pub use monitoring::{
    Beat, Covers, Instead, Monitor, MonitorKind, MonitorState, Monitoring, Provision, Provisioned,
    Reach, Settling, ToldMonitor, TAG_PREFIX,
};
pub use notices::Noticing;
pub use ownership::{Claim, Owner, Ownership, Unheld};
pub use peering::Peering;
pub use providers::{
    Feeding, IndexerUse, Indexers, Limits, ProviderAt, ProviderLogin, Recorded, Standing,
    UsenetAccount, UsenetAccounts, PROVIDER_CONNECTIONS,
};
pub use proxying::{Proxying, Route, Routing, Tls};
pub use quality::{MusicQuality, QualityReleases, ReleaseProbe};
pub use recorded::{Invited, PasswordChanged, PasswordsChanged};
pub use recounting::{Event, Happened, Heard, Hearing, Recounting, EVERY, EVERY_DEFAULT};
pub use rendering::{Dashboard, Datasource, Panel, Provisioning, Rendering};
pub use reporting::{LastPlay, Played, PlayedItem, Reporting, Streaming, TitleAsked, TitlePlays};
pub use requests::{
    HouseholdRequest, IdentitySource, MediaServerLink, MediaStatus, Occasion, RequestStatus,
    Requesting, Requests, Telling,
};
pub use routing_out::{RouteOut, RoutingOut};
pub use scoring::{CustomFormat, CustomFormats, FormatScore, Matched, Scored, ScoredProfile};
pub use screening::{
    EpisodeDetail, EpisodeNumbers, Holds, HowFar, Image, Item, ItemDetail, ItemProgress, Medium,
    Picture, Screening, SeasonDetail, PICTURE_MOST, PLAYER,
};
pub use searching::{Asked, Detail, Found, Page, Searching, Season, Wish};
pub use showing::{Entry, EntryWidget, Group, PageWidget, Panels, Showing};
pub use solving::{Cookie, KnownSolver, Solved, SolverAt, Solvers, Solving};
pub use sourcing::{
    AddsIndexers, IndexerAdded, IndexerProtocol, IndexerRemoval, IndexerRemoved, RemovesIndexers,
    Sourcing, TorznabApi, TorznabIndexer, PROTOCOL_AND_REMOVAL_FROM, REKEYED_FROM,
};
pub use subtitles::{
    ChosenProviders, Finding, MissingSubtitles, SubtitleFlag, SubtitleFlagged, SubtitleLanguages,
    SubtitlePlacement, SubtitleProvider, SubtitleProviderState, SubtitledItem, Subtitles,
    SubtitlesFetched, UnfoundSubtitle, Watched, Watching,
};
pub use syncing::{Catalogued, Edited, Intended, IntendedProfile, Profiled, Reapplied, Syncing};
pub use throttling::{Hours, Rates, Throttled, Throttling, Wanted, Window};
pub use trace::{FoundItem, ItemPart, Library, Pipeline, QueueItem, StuckItem, TraceEvent};
pub use tuning::{Airing, Channel, Listing, Programme, Tuned, Tuning, GUIDE_HOURS};
pub use tunnelling::Tunnelling;
pub use upkeep::{SeriesHeld, Upkeep, SERIES_MOST};

/// Who a service says it is, once it answers.
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    /// The service's own name for itself.
    pub name: String,
    /// The version it reports.
    pub version: String,
}

/// One API shape lemonfiber knows how to speak.
///
/// Every write is journalled and checked against the operator's own changes
/// first, so seeding a stack that has been tuned by hand preserves the tuning
/// rather than reverting it.
#[async_trait]
pub trait Client: Send + Sync {
    /// Ask the service who it is, confirming it is up and the credential works.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unavailable`] when it is not answering, and
    /// [`Failure::Unauthorised`] when the credential is refused.
    async fn identity(&self) -> Result<Identity, Failure>;

    /// Tell the service about a download client.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable or refuses.
    async fn register_download_client(&self, client: &DownloadClient) -> Result<(), Failure>;

    /// Rewrite a download client the service already holds to lemonfiber's settings,
    /// named by the id the service assigned it — the update a reset makes to revert a
    /// drifted category to the one lemonfiber files under, in place rather than as a
    /// second client.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable or refuses.
    async fn update_download_client(
        &self,
        id: &str,
        client: &DownloadClient,
    ) -> Result<(), Failure>;

    /// Put one field of a download client back to a value, leaving everything else about
    /// it exactly as it is.
    ///
    /// Narrower than [`Self::update_download_client`] deliberately, and for one reason: a
    /// reversal knows the field it changed and what that field held, and nothing else. It
    /// does not know the client's credential — and it must not, because what a reversal
    /// reads from is a journal on disk, and a credential written there to make a reversal
    /// possible is a credential that did not need to exist.
    ///
    /// `None` where the field held nothing before, which removes it.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable, does not hold the client, or
    /// refuses the change.
    async fn set_client_field(
        &self,
        id: &str,
        field: &str,
        value: Option<&str>,
    ) -> Result<(), Failure>;

    /// Remove a download client the service holds, named by the id the service assigned
    /// it, answering as removed where it holds none by that id already.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] where the service cannot remove one, and
    /// [`Failure`] when it is unreachable or refuses.
    async fn forget_download_client(&self, id: &str) -> Result<(), Failure>;

    /// Ask the service to test every download client it holds, reporting whether
    /// each answered — the service's own verdict, one entry per client keyed by id.
    ///
    /// The service is the authority on whether its download client is reachable: it
    /// is the one that connects to the client, not lemonfiber, which sits on the host
    /// and cannot reach the client's in-network address. Tested all at once because
    /// the service tests them together, and read only where a drift is found, to
    /// escalate a drifted client to a warning solely when the drift left it
    /// unreachable.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service itself is unreachable or refuses the
    /// request — distinct from a client that answered the test as unreachable, which
    /// is a per-client [`ClientProbe`] with `reachable` false, not an error.
    async fn test_download_clients(&self) -> Result<Vec<ClientProbe>, Failure>;

    /// Tell the service where to file what it imports.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable or refuses.
    async fn register_root_folder(&self, folder: &RootFolder) -> Result<(), Failure>;

    /// The root folders the service already has.
    ///
    /// Read so a connection already made is left alone rather than duplicated,
    /// and so a write can be confirmed by reading it back.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable or refuses.
    async fn root_folders(&self) -> Result<Vec<RegisteredFolder>, Failure>;

    /// The download clients the service already has, each by the endpoint it
    /// reaches rather than its label.
    ///
    /// Read so a client already registered is left alone rather than duplicated,
    /// and so a registration can be confirmed by reading it back.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable or refuses.
    async fn download_clients(&self) -> Result<Vec<RegisteredClient>, Failure>;

    /// The quality profiles the service holds.
    ///
    /// Read rather than assumed, because the request service must name one when it
    /// hands over a request and the operator may have renamed or replaced the
    /// defaults. A service with none is not an error here — it is a service nothing
    /// can be fetched at, which the caller decides what to do about.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable or refuses.
    async fn quality_profiles(&self) -> Result<Vec<QualityProfile>, Failure>;
}

/// A media server's first-run setup: a service lemonfiber creates an account on
/// rather than reading a key from, so the credential is one lemonfiber mints and
/// sets here.
#[async_trait]
pub trait MediaServer: Send + Sync {
    /// Whether the first-run setup is already done — the gate that keeps a
    /// completed wizard, and the household's own account, untouched.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the server is unreachable or refuses.
    async fn startup_completed(&self) -> Result<bool, Failure>;

    /// Create the administrator account and finish setup, in one step because the
    /// setup endpoints answer only until it is complete.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the server is unreachable or refuses.
    async fn create_admin(&self, name: &str, password: &str) -> Result<(), Failure>;

    /// Change the administrator's password to `replacement`, signed in with the one in
    /// force, and prove the replacement by signing in with it.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the server is unreachable, refuses the password in force
    /// or the change, or will not take the replacement at a sign-in.
    async fn replace_admin_password(&self, replacement: &str) -> Result<(), Failure>;
}

/// Asking a curator to start the operator-triggered maintenance a stack sometimes
/// needs, such as re-searching existing content for a better release when the
/// quality bar is raised.
#[async_trait]
pub trait Maintenance: Send + Sync {
    /// Ask the curator to re-search what it already holds of `kind` for a release
    /// that meets its current quality bar. Returns once it has accepted the request;
    /// the work then runs in the background there, so this is the request to start
    /// it, not a wait for it to finish.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] for a kind it does not file, and [`Failure`] when
    /// the curator is unreachable or refuses.
    async fn search_upgrades(&self, kind: crate::media::TitleKind) -> Result<(), Failure>;

    /// Whether anything is on its wanted list, which a release search is spent on: read
    /// from the list alone, so it searches nothing.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the curator is unreachable or refuses.
    async fn wanting(&self) -> Result<bool, Failure>;

    /// How many items of `kind` it holds a file for below the cutoff of the quality
    /// profile each is held under, and their runtime summed.
    ///
    /// # Errors
    ///
    /// Returns [`Failure::Unsupported`] for a kind it does not file, and [`Failure`] when
    /// the curator is unreachable or refuses.
    async fn cutoff_unmet(&self, kind: crate::media::TitleKind) -> Result<CutoffUnmet, Failure>;
}

/// What a curator holds of one kind below the cutoff of its quality profiles.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
pub struct CutoffUnmet {
    /// How many items: episodes, films or albums.
    pub items: u64,
    /// Their runtime summed, in whole seconds.
    pub seconds: u64,
}

/// Telling a service how to move files from the download directory into the
/// library.
///
/// Its own port because it is neither provisioning nor a read: it is a correction
/// made once the filesystem has been observed, and only where the observation says
/// it is needed.
#[async_trait]
pub trait Importing: Send + Sync {
    /// Whether the service is currently set to hardlink rather than copy.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable or answers unusably.
    async fn hardlinks(&self) -> Result<bool, Failure>;

    /// Set whether it should hardlink. `false` makes every import a copy, which
    /// is correct — and the only thing that works — where the volume cannot link.
    ///
    /// # Errors
    ///
    /// Returns [`Failure`] when the service is unreachable or refuses.
    async fn set_hardlinks(&self, hardlink: bool) -> Result<(), Failure>;
}

#[cfg(test)]
mod tests;
