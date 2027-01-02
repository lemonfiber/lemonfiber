//! What can be asked under the word `plugin`.
//!
//! Its own file rather than a line in the request list, because what tells these apart
//! is worth a sentence each, which is more than an index of requests should carry.
//!
//! Five of them are reads of documents this build publishes, answered from the binary
//! with no network, no catalogue and no stack. Two are about one operator's machine —
//! what is installed on it, and what putting something on it decides — so those two
//! are dispatched like every other verb and the five are not.

use std::path::PathBuf;

use clap::Subcommand;

/// A value given for a recipe's input, written `NAME=VALUE`, which is never in what is
/// debugged, since what follows the `=` may be a secret.
#[derive(Clone)]
pub struct Given(pub String);

impl std::str::FromStr for Given {
    type Err = std::convert::Infallible;

    fn from_str(written: &str) -> Result<Self, Self::Err> {
        Ok(Self(written.to_owned()))
    }
}

impl std::fmt::Debug for Given {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(lemonfiber_core::model::WITHHELD)
    }
}

/// What can be asked about a plugin, and what can be done with one.
///
/// Two words and a flattened five. The split is the point of the type rather than a
/// tidying of it: [`Authoring`] holds the documents, which are generated at build
/// time and answer the same on every machine, and the two here are about the machine
/// this is running on. Keeping them apart is what lets the reader that answers a
/// document be handed a value that cannot be a verb — so a word added to one half
/// cannot be quietly answered by the other.
#[derive(Debug, Subcommand)]
pub enum PluginCommand {
    /// What a plugin author reads, each a word of its own on the command line.
    #[command(flatten)]
    Authoring(Authoring),
    /// Install a plugin, recording what installing it decided.
    ///
    /// The manifest is held to everything `claims` holds it to before anything is
    /// written, and a plugin this build refuses is not installed — a refusal is
    /// total, so none of the manifest is acted on and the machine is left as it was.
    ///
    /// What is written is the record of what the install settled: the plugin, and
    /// for each of its services the image, the digest that pins what runs, the tier
    /// it is published on and where inside its container its own configuration
    /// directory is mounted. That record is the answer every later step reads —
    /// the author's file may be edited or deleted the moment this is done, and a run
    /// that went back to it would be answering a question about a document rather
    /// than about this machine.
    ///
    /// It then says what container lemonfiber writes from that record, which is the
    /// question worth asking before a stranger's service is on the machine: the image
    /// pinned to its digest, the profile it sits in, the interface its tier publishes
    /// it on, and every mount it can ever have. A plugin supplies none of that and
    /// there is no field in which it could ask for more of it.
    ///
    /// A git repository is installed at one commit: the branch, tag or commit named
    /// after its last `@`, or what it serves by default, resolved before anything is
    /// fetched. That commit is fetched as data, nothing of it is run, and the record
    /// keeps the repository and the commit.
    ///
    /// A plugin's name — a bare word such as `komga` — is resolved through the
    /// catalogue's newest index, and only once its signature verifies against the key
    /// this build carries. The plugin is installed from the origin that index names, at
    /// the commit it reviewed, and only if the manifest there is the one it reviewed;
    /// the record keeps it as reviewed, with the key that signed it. A directory whose
    /// name is a bare word is written `./komga`.
    ///
    /// Installing over an installation is refused naming it: that is an update,
    /// which puts one set of changes back before it applies another.
    ///
    /// Named on its own it settles everything the real run settles, says the same
    /// account of it, writes nothing, and prints a name for that offer; answering with
    /// that name is the yes. The source is read again first, and an answer given for a
    /// different reading is refused, naming what moved. Every value a recipe would send
    /// to another host, the egress guard's shape a service would take, and every
    /// credential of another service a third-party plugin's secrets or asks would carry,
    /// is listed, and each is approved as itself with `--approve`; each credential may be
    /// declined with `--decline` instead.
    /// `--dry-run` answers an offer the same way and writes nothing either.
    Install {
        /// The plugin's source: its name in the catalogue, its directory, the
        /// `plugin.toml` inside it, or a git repository, at a branch, tag or commit named
        /// after its last `@`.
        source: String,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
        /// A value a recipe would send elsewhere, the egress guard's shape a service would
        /// take, or another service's credential the plugin would be granted, approved as
        /// itself, as the reading lists it. Once for each.
        #[arg(long = "approve", value_name = "VALUE@DESTINATION")]
        approved: Vec<String>,
        /// Another service's credential the reading names, declined as itself, written
        /// `<setting>@<plugin>`: it does not cross, the act goes on without it, and it
        /// waits on `lemonfiber credentials` for a grant. Once for each.
        #[arg(long = "decline", value_name = "SETTING@PLUGIN")]
        declined: Vec<String>,
        /// A value a recipe asks for, written as its name, `=`, and the value. Once for
        /// each. At a terminal, a value a recipe asks for and was not given here is asked
        /// for, a secret without it showing as it is typed.
        #[arg(long = "input", value_name = "NAME=VALUE")]
        inputs: Vec<Given>,
        /// A PEM public key the plugin's images are signed with, checked for a source you
        /// name and never for a plugin named from the catalogue or the bundle. Once for
        /// each. Without one, every image of a source you name is installed unproven.
        #[arg(long = "key", value_name = "PEM")]
        keys: Vec<std::path::PathBuf>,
    },
    /// Say what is installed, and what each plugin is doing.
    ///
    /// The one place to look when something about the stack is surprising. For each
    /// plugin: where it was installed from and whether anybody reviewed it, when it
    /// was installed, where it is published and under what licence, what it claims and
    /// fills, what it added, what you chose it to stand in for, what it may change,
    /// where it may reach and what it holds — and, for each of its services, what runs
    /// and how it is reached.
    ///
    /// Read from the record rather than from the manifests, so it answers for a
    /// machine whose plugin sources are long gone. A machine with none answers with
    /// an empty list and says so.
    ///
    /// A record that is there and cannot be read is refused rather than answered as
    /// nothing installed: a stranger's service may be running, and *no plugins* is
    /// the one wrong answer that would be believed.
    Installed,
    /// List what the plugin catalogue offers to install: each plugin's name, what it
    /// does, what the household is without it, its version, and whether it is installed
    /// here with whether the catalogue holds a newer version.
    ///
    /// Read from the catalogue's index, fetched now and listed only where its signature
    /// verifies against the key this build carries. Where reaching the catalogue is
    /// switched off it is not asked, and the answer names the setting that turns it on;
    /// where the index cannot be fetched or verified the answer says why, and lists
    /// nothing rather than an empty catalogue. What a plugin would be granted is said
    /// by its install's rehearsal.
    Catalogue,
    /// Take a plugin off this machine, putting back everything installing it wrote.
    ///
    /// The id rather than a path: the plugin's own source may be long gone, and what
    /// is being removed is a record this machine holds rather than a document
    /// somebody still has a copy of.
    ///
    /// A removal is the rollback layer's work with a name on it, so it inherits every
    /// refusal that layer already makes. A setting edited by hand since the install is
    /// drift and is refused rather than overwritten; a change a later change depends on
    /// is refused until that one goes back; a change that re-points where data lives
    /// says plainly that the data does not move with it.
    ///
    /// There is no *disable*. A plugin is installed or it is not — a third state in
    /// which one is present but inert is a state nothing else in this product has and
    /// one an operator would have to keep in their head.
    ///
    /// Named on its own it says what it would stop, what it would put back and what the
    /// machine would be left without, touches nothing, and prints a name for that
    /// offer; answering with that name is the yes. The record is read again first, and
    /// an answer given for a different reading is refused, naming what moved.
    Remove {
        /// The plugin's id, as `lemonfiber plugin installed` lists it.
        plugin: String,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
        /// Leave what its services keep in Docker volumes without a name there, instead of
        /// copying it to a directory first. Only Docker lists those volumes afterwards.
        #[arg(long)]
        leave_volumes: bool,
    },
    /// Ask an installed plugin's adapters again whether they speak what they declare, and
    /// run each proof it declares that runs its image's own program again.
    ///
    /// A run proof runs with the starting files kept when the plugin was installed, and
    /// no image is pulled for it. Every answer an adapter gave outside its contract is kept against the plugin,
    /// and the plugin fills none of that capability until a proof it passes clears it.
    /// Named on its own it says what it would ask and what a pass would clear, asks
    /// nothing, and prints a name for that offer; answering with that name is the yes.
    Prove {
        /// The plugin's id, as `lemonfiber plugin installed` lists it.
        plugin: String,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
    },
    /// Run one of an installed plugin's recipes that runs only when asked for by name.
    ///
    /// Named on its own it says what the recipe would call, what it asks you for and
    /// every value it would send where, touches nothing, and prints a name for that
    /// offer; answering with that name, and approving each value with `--approve`, is the
    /// yes. What you approve is for this run alone: an approval given at install or to an
    /// earlier run is not one here. A recipe that does not hold changes nothing about what
    /// is installed and names every call that had already landed somewhere.
    /// `--dry-run` answers an offer the same way and calls nothing.
    Run {
        /// The plugin's id, as `lemonfiber plugin installed` lists it.
        plugin: String,
        /// The recipe's id, as the plugin's reading lists it.
        recipe: String,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
        /// A value the recipe would send elsewhere, approved as itself, as the reading
        /// lists it. Once for each.
        #[arg(long = "approve", value_name = "VALUE@DESTINATION")]
        approved: Vec<String>,
        /// A value the recipe asks for, written as its name, `=`, and the value. Once for
        /// each. At a terminal, one it asks for and was not given here is asked for, a
        /// secret without it showing as it is typed.
        #[arg(long = "input", value_name = "NAME=VALUE")]
        inputs: Vec<Given>,
    },
    /// Replace an installed plugin with another version of it, as one operation.
    ///
    /// The source of the new version is any an install takes, and has to hold the
    /// plugin named; it is held to everything an install is held to. The
    /// version installed comes off the way a removal takes it — every refusal the
    /// rollback layer makes, judged before anything moves — and the new one goes on the
    /// way an install puts it on: written, started, proved, and held against the stack's
    /// own checks as they read before the update began.
    ///
    /// The machine is on one version or the other at every moment, never between them.
    /// The record of what is installed is written last, once the new version has held;
    /// where it does not hold, it goes back and the version it replaced is put back on
    /// from its record, and the report says which version the machine is on.
    ///
    /// Named on its own it says what would go back, what the new version would write and
    /// prove, what would stop meanwhile and what a recipe of the new version would send
    /// where and what shape it would take, touches nothing, and prints a name for that
    /// offer; answering with that name, and approving each with `--approve`, is the yes.
    Update {
        /// The plugin's id, as `lemonfiber plugin installed` lists it.
        plugin: String,
        /// The new version's source: its name in the catalogue, its directory, the
        /// `plugin.toml` inside it, or a git repository at a revision. The plugin's own id
        /// in the catalogue where none is given.
        source: Option<String>,
        /// The offer being answered, as the run that made it printed it.
        #[arg(long, value_name = "NAME")]
        offer: Option<String>,
        /// A value a recipe would send elsewhere, the egress guard's shape a service would
        /// take, or another service's credential the plugin would be granted, approved as
        /// itself, as the reading lists it. Once for each.
        #[arg(long = "approve", value_name = "VALUE@DESTINATION")]
        approved: Vec<String>,
        /// Another service's credential the reading names, declined as itself, written
        /// `<setting>@<plugin>`: it does not cross, the act goes on without it, and it
        /// waits on `lemonfiber credentials` for a grant. Once for each.
        #[arg(long = "decline", value_name = "SETTING@PLUGIN")]
        declined: Vec<String>,
        /// A value a recipe asks for, written as its name, `=`, and the value. Once for
        /// each. At a terminal, a value a recipe asks for and was not given here is asked
        /// for, a secret without it showing as it is typed.
        #[arg(long = "input", value_name = "NAME=VALUE")]
        inputs: Vec<Given>,
        /// A PEM public key the plugin's images are signed with, checked for a source you
        /// name and never for a plugin named from the catalogue or the bundle. Once for
        /// each. Without one, every image of a source you name is installed unproven.
        #[arg(long = "key", value_name = "PEM")]
        keys: Vec<std::path::PathBuf>,
    },
}

/// What a plugin author can be told, with nothing running.
///
/// Three are the documents lemonfiber publishes about what a plugin may claim, where it
/// may contribute and what shape its manifest takes. The others read a plugin's own
/// source: what it claims, what its recordings say about the contracts it speaks, what
/// each image's registry holds beside that image, and each run proof run and recorded.
/// None of them needs a stack.
#[derive(Debug, Subcommand)]
pub enum Authoring {
    /// List the capabilities a service can claim, and what claiming one undertakes.
    ///
    /// A capability is a named, contracted thing a service can do, so that wiring can
    /// ask for one rather than name a service. Each carries the prose a claimant is
    /// held to, which bundled services already declare it, and the probes a claim has
    /// to bind — the vocabulary says what must be shown, and the claimant says where to
    /// ask.
    ///
    /// A name here is the only kind a plugin may claim without namespacing it. A
    /// plugin's own capability is written `<plugin-id>:<name>` and is inert until
    /// something asks for it.
    Capabilities,
    /// List the places a plugin may extend lemonfiber itself.
    ///
    /// A point is a register lemonfiber already runs, and the point names where a
    /// plugin may put another row in it — never a hook and never code. Each says what
    /// a row carries, what is already standing in that register, and the capability a
    /// manifest has to ask for in order to contribute there.
    ExtensionPoints,
    /// Print the schema an editor validates `plugin.toml` against.
    ///
    /// Generated from the types lemonfiber reads a manifest with, so it describes the
    /// reader rather than claiming something about it. Always machine-readable: it is
    /// a document for an editor rather than a listing for a person.
    Schema,
    /// Read a plugin's source and say what its claims come to.
    ///
    /// The three documents above say what may be written; this says what one manifest
    /// wrote. Everything it declares is held to the published schema, to the published
    /// vocabulary and to the published points in one pass — the fields, the kinds, the
    /// digest that fixes what runs, the paths, and the capabilities it asks of this
    /// build — every probe a claim binds is run against the recording it names, and each
    /// capability is reported as demonstrated, unproven or refuted rather than as
    /// claimed.
    ///
    /// It then says what asking for each capability would come to on the stack this
    /// build pins: filled by one service, contested between several — which lemonfiber
    /// refuses to settle by install order — or inert, which is what a capability of the
    /// plugin's own is until something asks for it.
    ///
    /// A refusal, or a claim its own recordings refute, exits non-zero. Nothing is
    /// installed, nothing is written, and no service is asked anything.
    Claims {
        /// The plugin's source: its directory, or the `plugin.toml` inside it.
        path: PathBuf,
    },
    /// Judge a plugin's conformance recordings against the contracts its adapters speak.
    ///
    /// Each case of each contract has one recording beside the manifest, at
    /// `conformance/<capability>@<major>/<case>.json`, taken against the service the
    /// adapter `fronts` at the digest the manifest pins it by. A recorded answer is read
    /// as lemonfiber reads a running adapter's. A refusal, or a case a recording fails or
    /// cannot prove, exits non-zero. Nothing is installed and nothing is asked.
    Conform {
        /// The plugin's source: its directory, or the `plugin.toml` inside it.
        path: PathBuf,
    },
    /// Ask each image's registry whether anybody has said it is theirs.
    ///
    /// The one read here that reaches the network, and the only one: it asks the
    /// registry the manifest pins an image in whether it offers a signature for that
    /// exact digest, and says what this build makes of the answer.
    ///
    /// A service saying its image is built on an upstream's, in `built_on`, is held to
    /// the build provenance beside that image: the build of every platform's image has
    /// to be recorded as starting from that upstream image at that release, or it is
    /// **refused**, naming the service and what the provenance records. Provenance
    /// nobody could ask for leaves it **unproven**.
    ///
    /// Three answers and never two. An image whose signature verifies against a key
    /// you hold is **signed**. One nobody signed is **unproven** — a publisher who
    /// signed nothing has made no claim, which is a different fact from a claim that
    /// did not check out, and it does not stop an install. One carrying a signature
    /// that does not hold is **refused**, and it does.
    ///
    /// Without `--key` nothing can be verified, so an image a registry does offer a
    /// signature for is reported unproven rather than signed. Nothing is ever
    /// reported as signed on the strength of an answer that did not arrive.
    Provenance {
        /// The plugin's source: its directory, or the `plugin.toml` inside it.
        path: PathBuf,
        /// A PEM public key to check signatures against. Repeatable.
        #[arg(long = "key", value_name = "PEM")]
        keys: Vec<PathBuf>,
    },
    /// Take every recording the manifest names again, from its pins, and write each.
    ///
    /// A run is run as an install runs it: a new container from the pinned image, with no
    /// network, under the service's posture, user and memory limit, with a throwaway copy
    /// of its starting files, bounded in time and in what is read. A request is asked of
    /// one fresh container of its service after its first run, and each conformance case
    /// of an adapter of the plugin asked of that adapter in front of it. Every container
    /// served for a recording runs inside a fence that lets nothing out of the recording
    /// but what the run answers itself, and a service whose fence refused a name or an
    /// address is recorded not at all, naming the request and each host. A host outside the
    /// stack a service names in `stand_ins` is answered by its stand-in on this machine,
    /// over TLS under an authority made for the run alone where it says. Each recording
    /// keeps the note already written in it, and a conformance recording no case asks is
    /// removed. A run's recording that the run does not reproduce byte for byte is refused
    /// and left as it was, and exits non-zero. No image is pulled but the fence the bundle
    /// pins, where this machine may reach a registry.
    Record {
        /// The plugin's source: its directory, or the `plugin.toml` inside it.
        path: PathBuf,
        /// Hold every recording to what is taken again, and write and remove nothing.
        ///
        /// Exits non-zero naming each recording that differs and each conformance
        /// recording no case asks. An identifier or a moment the service makes afresh on
        /// each run is held to its shape alone.
        ///
        /// An adapter listing a release of its upstream that an install would refuse is
        /// refused here too, naming what departs from the manifest.
        #[arg(long)]
        check: bool,
        /// Start each adapter from this image the engine holds, in place of its pin.
        ///
        /// The image the plugin's CI built from its own `Dockerfile`. A pull request that
        /// changes what its adapter answers writes its recordings this way, and the pull
        /// request moving the adapter's pin to the published image holds them to that pin.
        #[arg(long, value_name = "IMAGE")]
        adapter: Option<String>,
        /// Start the service whose id is the plugin's, and perform its runs, from this
        /// image the engine holds, in place of its pin.
        ///
        /// The image the plugin's CI built from its own `Dockerfile`, where that service is
        /// no adapter and none fronts it. A pull request that changes what the image does
        /// writes its recordings this way, and the pull request moving the service's pin to
        /// the published image holds them to that pin.
        #[arg(long, value_name = "IMAGE")]
        built: Option<String>,
    },
}
