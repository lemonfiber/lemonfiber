//! The lists three of this command line's words open.
//!
//! Apart from the requests themselves because they answer a different question: that
//! file says what may be asked for, and this says what the three words with verbs
//! under them accept. Each of these grows every time one of those words gains
//! something to do, which is what pushed the two apart.
//!
//! They are re-exported beside the requests, so `cli::QualityCommand` reads the same
//! as it always did.

use clap::{Subcommand, ValueEnum};
use lemonfiber_core::collected::Reference;

/// What can be decided about the household, and done for one person in it.
///
/// Choosing a policy settles what happens to everything asked for from now on; approving
/// and declining settle one thing somebody has already asked for, which is why each names
/// a request and the choice does not. Handing a device over is about one person, and
/// names them.
#[derive(Debug, Subcommand)]
pub enum HouseholdCommand {
    /// Choose what happens to what the household asks for, and how much it may ask.
    ///
    /// Naming only a limit leaves the policy alone, and naming only a policy leaves the
    /// limit alone — saying nothing about something is not choosing it.
    ///
    /// Television is counted a season at a time, because that is how the request service
    /// counts it: one ask for a six-season series spends six.
    Allow {
        /// Set it for one person instead of for the whole household.
        #[arg(long)]
        member: Option<String>,
        /// What happens to a request: trusted, within-a-limit, or everything-waits.
        #[arg(long)]
        policy: Option<String>,
        /// How many requests a period allows. Needs `--days` beside it.
        #[arg(long, requires = "days")]
        requests: Option<u32>,
        /// How long that period is, in days. Needs `--requests` beside it.
        #[arg(long, requires = "requests")]
        days: Option<u32>,
    },
    /// Let one waiting request through, by the number the household list gives it.
    ///
    /// Refused where there is no room left on the disk, and said as the disk rather
    /// than as anybody's limit — raising a limit would change nothing.
    Approve {
        /// The request, by the reference beside it: a number, `tv-<n>`,
        /// `movies-<n>`, `music-<n>` or `books-<n>`.
        request: Reference,
    },
    /// Turn one waiting request down, saying why.
    ///
    /// The reason is required and it does not travel: the request service tells whoever
    /// asked that it was declined and carries no reason with it, so what you write here
    /// is yours to pass on.
    Decline {
        /// The request, by the reference beside it: a number, `tv-<n>`,
        /// `movies-<n>`, `music-<n>` or `books-<n>`.
        request: Reference,
        /// Why, in a few words.
        #[arg(long, required = true)]
        reason: String,
    },
    /// Close the requests nobody has ruled on, once they have waited too long.
    ///
    /// Nothing is closed until you say how long is too long, and there is no period this
    /// chooses for you. Naming one records it and stops: the household is told about it,
    /// on the list you read and in the message each member is handed, before anything is
    /// closed.
    ///
    /// Run with nothing named, it does the closing — and it holds this terminal until you
    /// stop it or arrange something else, because lemonfiber starts nothing by itself.
    /// Whoever asked is told why, at the address they already gave the request service.
    Expiring {
        /// How many days a request may wait before it is closed. Records it and stops.
        #[arg(long, conflicts_with = "never")]
        after: Option<u32>,
        /// Stop closing anything for waiting, whatever was arranged before.
        #[arg(long)]
        never: bool,
    },
    /// Hand somebody's phone or television the way onto the stack, and see whether it
    /// arrived.
    ///
    /// The first run issues a code to scan, which carries the server's address and nothing
    /// that signs anybody in. Every run asks the media server which of their devices are
    /// signed in, so running it again says whether theirs has. Nobody is approved on their
    /// behalf, and no account is made: invite them first.
    Handoff {
        /// Who it is for, named the way they sign in.
        name: String,
    },
    /// Open a session on somebody's own account for one of their devices.
    ///
    /// What the device then plays is under their own limits, and nobody learns their
    /// password. The token it plays with is answered once, under `--json` alone, and
    /// nothing keeps it. The grant lasts thirty days from the last time their client
    /// spoke to lemonfiber.
    Grant {
        /// Who the device plays as, named the way they sign in.
        name: String,
        /// The id the player keeps for the device: eight to sixty-four letters, digits
        /// and dashes.
        device: String,
    },
    /// Record how far somebody got through a title, as their own progress.
    Watched {
        /// Whose progress, named the way they sign in.
        name: String,
        /// The title or episode, by the id the shelf lists it under.
        id: String,
        /// How far in, in whole seconds.
        #[arg(long)]
        at: u64,
        /// Record it as finished.
        #[arg(long)]
        ended: bool,
    },
    /// Flag the subtitle placed for a title in one language as wrong, for somebody, so
    /// another is looked for.
    SubtitleFlag {
        /// Whose shelf the title is on, named the way they sign in.
        name: String,
        /// The title or episode, by the id the shelf lists it under.
        id: String,
        /// The subtitle's language, as an ISO 639-1 code.
        language: String,
    },
    /// Which kinds somebody in the house may ask for now, each with what a title of it
    /// is asked for as.
    Kinds {
        /// Who is asking, named the way they sign in.
        name: String,
    },
    /// Search, as somebody in the house, for titles the house does not hold yet.
    ///
    /// Only what they may ask for is shown, under their own limits, among the kinds the
    /// house can fetch now. A page ends with where the next one begins.
    Search {
        /// Who is searching, named the way they sign in.
        name: String,
        /// The title, as they would say it.
        #[arg(required = true)]
        term: Vec<String>,
        /// Go on from where the previous page said the next one begins.
        #[arg(long)]
        after: Option<String>,
        /// Look for music or books instead of series and films.
        #[arg(long, value_enum)]
        kind: Option<Collected>,
        /// What to look for within music or books: an album (the default for music) or
        /// an artist, a book (the default for books), an author or a series.
        #[arg(long, value_enum)]
        unit: Option<Within>,
    },
    /// Ask for a title on somebody's behalf, as their own ask.
    ///
    /// With `--dry-run` it says what asking would leave of their allowance and whether
    /// it waits for approval, and asks for nothing.
    Ask {
        /// Who is asking, named the way they sign in.
        name: String,
        /// The title, by the id their search listed it under.
        id: String,
        /// Whether it is a series, a film, music or books.
        #[arg(long, value_enum)]
        kind: Wished,
        /// What is asked for within music or books, as their search listed it: an album
        /// (the default for music) or an artist, a book (the default for books), an
        /// author or a series.
        #[arg(long, value_enum)]
        unit: Option<Within>,
        /// A season to ask for, given once for each. None asks for every season not
        /// already here or on its way.
        #[arg(long = "season")]
        seasons: Vec<u32>,
        /// The token their search listed the title with, so a title it just found is looked
        /// up again before it is called unknown.
        #[arg(long)]
        found: Option<String>,
    },
}

/// Which kind of title is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Wished {
    /// A series.
    Tv,
    /// A film.
    Movies,
    /// An album or an artist.
    Music,
    /// A book, an author or a series of books.
    Books,
}

/// Which of music and books a search looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Collected {
    /// Albums or artists.
    Music,
    /// Books, authors or series of books.
    Books,
}

/// What is looked for or asked for within music or books.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Within {
    /// One album.
    Album,
    /// A whole artist.
    Artist,
    /// One book.
    Book,
    /// A whole author.
    Author,
    /// A series of books.
    Series,
}

/// What to do about a setup already on this machine.
#[derive(Debug, Subcommand)]
pub enum MigrateCommand {
    /// Take over the setup already here, so lemonfiber manages it.
    ///
    /// Without `--confirm` it says what adopting would come to and writes nothing —
    /// which databases a newer version would upgrade, and where their data sits so it
    /// can be backed up first.
    Adopt {
        /// Go ahead, having backed up the data named.
        #[arg(long)]
        confirm: bool,
    },
    /// Run alongside the setup already here, on ports nothing else is using.
    ///
    /// Without `--confirm` it says where each service would listen and writes nothing.
    /// Nothing of the existing setup is touched either way.
    Beside {
        /// Go ahead, having seen where each service would listen.
        #[arg(long)]
        confirm: bool,
    },
    /// Copy what the setup already here holds into lemonfiber's own services.
    ///
    /// Without `--confirm` it names what it would carry and carries nothing. Nothing of
    /// the existing setup is written to either way.
    Import {
        /// Go ahead, having seen what would be carried.
        #[arg(long)]
        confirm: bool,
    },
    /// Stand in place of the setup already here, stopping it and deleting none of it.
    ///
    /// Named on its own it says what it would stop, stops nothing, and prints a name
    /// for that offer; answering with that name is the yes. What is running is read
    /// again first, and an answer given for a different reading is refused. Nothing is
    /// deleted either way, so the old stack can be started again.
    Replace {
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
    },
}

/// What to do with what you are told about.
#[derive(Debug, Subcommand)]
pub enum AlertCommand {
    /// Show what you are told about, and what else you could be.
    Show,
    /// Choose how much to be told.
    Set {
        /// How much to hear: problems-only, with-completions, or everything.
        preset: String,
    },
}

/// What to do with settings.
#[derive(Debug, Subcommand)]
pub enum QualityCommand {
    /// Show the quality choice in force, and what each preset means and costs.
    Show,
    /// Choose a preset — for everything, or for one media type.
    Set {
        /// The preset: space-saving, balanced, high-quality, or maximum.
        preset: String,
        /// Apply it to one media type (tv or movies) rather than everything.
        #[arg(long = "for", value_name = "MEDIA_TYPE")]
        media_type: Option<String>,
        /// Confirm a choice this machine would have to transcode in software.
        #[arg(long)]
        confirm: bool,
    },
    /// Re-assert the recorded preset over a quality sync config you have hand-edited.
    ///
    /// An ordinary run keeps your edits; this is the explicit consent to let the
    /// preset win instead.
    Reapply,
    /// Reconcile each curator's custom formats and scores to what the community catalogue
    /// gives its preset, recording the diff in the journal first.
    ///
    /// With `--dry-run` it lists each curator's diff and writes nothing. Custom formats the
    /// preset does not name are removed only while `LEMONFIBER_QUALITY_PRUNE` is on, each
    /// listed in the diff.
    Sync,
    /// Explain a release's score: each custom format it matches, what the profile gives
    /// it, and how the total stands against the profile's minimum and cutoff.
    Explain {
        /// The release, by its title.
        release: String,
        /// The media type whose curator scores it: tv or movies.
        #[arg(long = "for", value_name = "MEDIA_TYPE")]
        media_type: String,
    },
    /// Upgrade existing content to the chosen quality — re-download what is already
    /// here at the higher quality.
    ///
    /// A large, bandwidth-expensive operation, separate from a preset change (which
    /// only affects future acquisitions). States the cost and does nothing until
    /// `--confirm`.
    Upgrade {
        /// Go ahead and trigger the re-search, having seen the cost.
        #[arg(long)]
        confirm: bool,
    },
}

/// What to do with the subtitle finder.
#[derive(Debug, Subcommand)]
pub enum SubtitlesCommand {
    /// Show where the subtitle finder stands, the language profile, each provider, each item
    /// missing a wanted language, and the proof of its wiring.
    Show,
    /// Fetch subtitles now: for one item, or for every item missing a wanted language.
    Fetch {
        /// The media type of the one item to fetch for: tv or movies.
        #[arg(long = "for", value_name = "MEDIA_TYPE", requires = "item_id")]
        media_type: Option<String>,
        /// The curator's own id of the one item to fetch for.
        #[arg(long, requires = "media_type")]
        item_id: Option<String>,
    },
    /// Prove the wiring: each provider's state, every curator watched, the language profile,
    /// and a test fetch for an item lemonfiber picks from the library.
    Prove,
    /// Show the household's subtitle languages, each by its name, most wanted first.
    Languages,
}

/// What to do with one setting, or with all of them.
#[derive(Debug, Subcommand)]
pub enum ConfigAction {
    /// Read one setting.
    Get {
        /// The setting to read.
        key: String,
    },
    /// Change one setting.
    ///
    /// Shows the difference between what the setting holds and what it would hold,
    /// and what changing it affects. A change setup catalogued as consequential —
    /// the data location, the download protocols, the user the services run as —
    /// is staged rather than applied until `--confirm`. A replacement credential is
    /// proven against its live service before the one it replaces is discarded.
    ///
    /// Each running service that reads a credential stops while it is written and starts
    /// again on it. Where one was not reached, it is named with what starts it and the
    /// command exits as a failure, though the credential is written.
    ///
    /// Leave the value out for a password or a key: it is then asked for without being
    /// shown, or read from standard input where no terminal is there to ask, and stands
    /// neither in the shell's history nor in the list of running programs.
    Set {
        /// The setting to change.
        key: String,
        /// What to change it to, asked for where it is left out.
        value: Option<String>,
        /// Go ahead, having read what the change affects.
        ///
        /// Also stores a replacement credential that nothing could be reached to
        /// prove — for a machine that is offline, or a provider it cannot see, and
        /// writes over an edit made outside lemonfiber, or stops a download that is
        /// still coming down.
        #[arg(long)]
        confirm: bool,
        /// Let anything still coming down finish before the change is made.
        #[arg(long)]
        wait: bool,
    },
    /// Show every setting, with credentials withheld.
    Show,
}

/// Which of the commands that outlive the request that started them.
///
/// A closed list rather than a name typed, because a word that names none of them
/// is a mistake worth catching where it was typed rather than three layers in.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Kept {
    /// The guard on the data location.
    Watch,
    /// The clock that closes requests nobody has ruled on.
    Expiring,
    /// The hourly wake that learns the line and looks for a newer lemonfiber.
    Upkeep,
    /// The start that brings the stack back after this machine restarts.
    Boot,
    /// The recorder of what the media server plays.
    Playback,
    /// The scraper of each exporter the stack declares.
    Metrics,
}

/// What can be done about what this machine keeps running.
///
/// Two, and they are the same errand in both directions. Neither is reachable from
/// anywhere else: something that starts at every login is asked for, never arrived
/// at as a side effect of the afternoon's work.
#[derive(Debug, Subcommand)]
pub enum HostingCommand {
    /// Have this machine keep one of them running, now and after a restart.
    ///
    /// Installs it into your own account — no administrator rights, and nothing
    /// another account on this machine inherits. It starts it as well as installing
    /// it, and says so, along with where a command with no terminal writes what it
    /// would have said in one.
    Install {
        /// Which one: the guard on the data location, the clock on requests, the
        /// hourly upkeep, the start that brings the stack back after a restart, the
        /// recorder of what is played, or the scraper of what the services measure.
        what: Kept,
        /// The forms the guard stops if the data location is lost. The guard alone
        /// takes them. It is not installed a first time without them, and installed
        /// again with none named it goes on guarding the ones it has.
        forms: Vec<String>,
    },
    /// Take one back off this machine, leaving nothing behind.
    ///
    /// The service definition, its registration, and its place in your login items.
    /// Asked about one that is not installed, it says so rather than failing.
    Remove {
        /// Which one, by the same names, or `run-` and the service for the job of a service
        /// that runs on its schedule.
        #[arg(value_parser = taken)]
        what: Taken,
    },
}

/// What is taken back: one of the commands this machine keeps running, or the job of a
/// service that runs on its schedule.
#[derive(Debug, Clone)]
pub enum Taken {
    /// One of the commands.
    Kept(Kept),
    /// The job of this service.
    Run(String),
}

/// The one `word` names.
///
/// # Errors
///
/// What it may be, where it names none.
fn taken(word: &str) -> Result<Taken, String> {
    let named = |service: &&str| {
        let plain = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
        !service.is_empty() && service.chars().all(plain)
    };
    if let Some(service) = word.strip_prefix("run-").filter(named) {
        return Ok(Taken::Run(service.to_owned()));
    }
    <Kept as ValueEnum>::from_str(word, false)
        .map(Taken::Kept)
        .map_err(|_| format!("it is one of {}, or run- and a service", kept_names()))
}

/// The name of each command this machine can keep running, in the order they are listed.
fn kept_names() -> String {
    let names = lemonfiber_core::app::HOSTABLE.map(lemonfiber_core::app::Hostable::name);
    names.join(", ")
}

/// Which of the two things this can move onto a newer version.
///
/// One verb with the object beside it, rather than two verbs. Moving something
/// forward is one word an operator reaches for, and which of the two they meant is
/// the object — the same shape `migrate` has, and for the same reason.
#[derive(Debug, Subcommand)]
pub enum UpdateCommand {
    /// Move the stack onto the image versions this build of lemonfiber pins.
    ///
    /// It first says which services would move, from which version to which, how large
    /// each step is, and which of them migrate state and so cannot be walked back. At a
    /// terminal it then asks whether to take the steps, and asks each approval a move in
    /// place lists on its own, apart from that yes; anywhere else a bare run changes
    /// nothing, and `--confirm` takes the steps. Either way a backup is taken first, and
    /// the services move one at a time with each proven to be answering before the next
    /// is touched.
    Stack {
        /// Move one service instead of every one that has an update.
        #[arg(long, value_name = "SERVICE")]
        service: Option<String>,
        /// Go ahead and move them, having seen what each step costs.
        #[arg(long)]
        confirm: bool,
        /// Let anything still downloading finish before the services are stopped.
        #[arg(long)]
        wait: bool,
        /// Interrupt anything still downloading, rather than being refused over it.
        #[arg(long, conflicts_with = "wait")]
        interrupt: bool,
        /// The offer being answered, as the rehearsal printed it. An update carrying one
        /// is refused where the steps it would take are no longer those.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
        /// A privileged shape a move in place would have a service take, or anything else
        /// its install's reading lists to approve, approved as itself apart from the
        /// offer, as `SHAPE@SERVICE`. Once for each.
        #[arg(long = "approve", value_name = "VALUE@DESTINATION")]
        approved: Vec<String>,
    },
    /// Say where this copy of lemonfiber stands, and what moving it would come to.
    ///
    /// Replaces nothing. It works out how this copy got onto the machine — Homebrew,
    /// Scoop, winget, cargo, the shell installer, or by hand — and prints the exact
    /// command for whichever tool owns it, because a binary that overwrote itself
    /// underneath a package manager leaves that manager holding a record of something
    /// that is no longer there.
    ///
    /// The stack is untouched either way: containers run on their own, and this
    /// program only starts them. Nothing waits on the check, and a machine that cannot
    /// reach the release list is told so rather than stopped.
    ///
    /// `--to` asks about one particular version instead of whatever is newest, which
    /// is how going back is asked for — along with whether that version reads the
    /// configuration already on this machine.
    #[command(name = "self")]
    Itself {
        /// The version to move to, instead of whatever is newest.
        #[arg(long, value_name = "VERSION")]
        to: Option<String>,
    },
}

/// What can be done about the download queue.
#[derive(Debug, Clone, Copy, Subcommand)]
pub enum QueueCommand {
    /// Look at the queue now, and act on every download that has struck out where healing
    /// is on: its curator drops it, blocklists its release and searches for it again.
    ///
    /// With `--dry-run`, says what it would do to each and keeps that run for `lemonfiber
    /// queue` to show, touching nothing else.
    Heal,
}
