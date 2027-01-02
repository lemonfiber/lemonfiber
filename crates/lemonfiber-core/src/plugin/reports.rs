//! What a run under the word `plugin` came to, as the report says it.
//!
//! Apart from the record beside it because they are two documents with two lifetimes.
//! [`super::installed`] is what this machine keeps and reads back on every later run;
//! this is what one run says about itself and is gone the moment it has been read.
//!
//! **An install and a removal are two accounts and never one.** A field holding
//! whichever of the two happened would make a reader ask which verb this was before
//! they could read it, and the answer to that is the one thing the document should
//! never have to be interrogated for.

use serde::Serialize;

use super::installed::Installed;

/// What an install came to, and what it took to get there.
///
/// **The three lists below are stated whether the run wrote anything or not, and that
/// is the whole of what makes a rehearsal worth running.** A rehearsal that reported
/// less than the real run would be a preview of a different operation; one that
/// reported it from code of its own would be a second derivation free to disagree
/// with the one that acts. So they are filled in one place, from the manifest and from
/// the very list of writes the install is carried out from, and the surface says them
/// in whichever tense `recorded` calls for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginInstall")]
pub struct Install {
    /// What the install settled, said whether or not it was written down.
    pub would: Installed,
    /// Whether it was written down. A rehearsal leaves this false.
    pub recorded: bool,
    /// Every change it makes to the machine, in the order it makes them.
    pub changes: Vec<super::Changing>,
    /// Every proof that has to hold before the plugin is installed, and on a run
    /// that asked them, what each came to.
    pub proofs: Vec<super::Proving>,
    /// What those verdicts were reached against, or nothing where none were reached.
    ///
    /// Carried rather than assumed, because the two kinds of evidence are not the
    /// same claim: an author's read asks the recordings a plugin ships, and an
    /// install asks the service running on this machine. The weaker must not be
    /// readable as the stronger, and a reader handed a verdict has nothing else in
    /// the document to tell them apart.
    pub against: Option<super::Evidence>,
    /// What the stack's own checks made of the install, or nothing on a run that
    /// asked them nothing.
    ///
    /// The other half of what an install has to establish, and the half a plugin
    /// cannot establish for itself: its proofs say the plugin works, and this says the
    /// stack still does. Absent on a rehearsal, which writes nothing and so has
    /// nothing to hold a reading against.
    pub verified: Option<super::Verification>,
    /// Every ask of the stack's the install leaves contested that is not contested
    /// now, as it would then stand.
    ///
    /// A plugin's service that claims what the stack asks for is a candidate like any
    /// other, so installing it leaves the ask refused until somebody chooses — which is
    /// a change to what the stack does, and stated with the rest before it happens.
    pub contests: Vec<crate::wiring::Contest>,
    /// Every capability its services provide that another service goes on filling until the
    /// operator chooses the plugin's.
    pub standing_by: Vec<crate::wiring::StandingBy>,
    /// Every ask its services would make, each with what it would reach and how that
    /// would be settled.
    pub asks: Vec<crate::wiring::Wired>,
    /// Every bundled thing the plugin declares it will change.
    ///
    /// The full extent rather than a sample of it: a manifest may change a bundled
    /// setting only through a recipe, and a recipe reaching one no `[[override]]`
    /// names is refused before anything is written.
    pub overrides: Vec<super::Overriding>,
    /// What putting the install back came to, where something failed and it was.
    ///
    /// The rollback layer's own report rather than a shape of this verb's: what went
    /// back, and what did not with the reason each is still standing. Absent on a run
    /// that had nothing to put back, which is both a rehearsal and an install that
    /// held.
    pub reversed: Option<crate::app::putting_back::Reversal>,
    /// Every install recipe the act ran, in order, with what each step came to; an
    /// empty list where none ran, which is every rehearsal and every plugin declaring no
    /// install recipe.
    ///
    /// A recipe that did not hold ends the act with a problem carrying the same account,
    /// so this is the account of recipes that held.
    pub recipes_ran: Vec<super::running::Ran>,
    /// Every service taking a privileged shape, with what it is given, each approved
    /// apart from the offer.
    pub taking: Vec<super::Taking>,
    /// Every credential of another service that would cross to the plugin, each approved
    /// apart from the offer as its `approval` names it.
    pub granting: Vec<super::Granting>,
    /// Every adapter that writes the files of the service it fronts.
    pub sharing: Vec<super::Sharing>,
    /// The services held back once the install is made, each with what it waits for.
    pub waiting: Vec<crate::model::Waiting>,
    /// Each running service that is not one of the plugin's own and that the act stops and
    /// starts again, by its id: part of the offer. What is downloading in one is read from
    /// the downloads in flight.
    pub restarts: Vec<String>,
    /// The forms it joins, where none of them was running once it was installed: its
    /// services were stopped then, and start with the first of these that is started.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub awaits: Vec<String>,
    /// Every grant the act ended, or would end: of an update, one for what the new version
    /// no longer asks or the operator declined; of either, one of any plugin whose service
    /// is gone or passed over once it is made. Each says the plugin may still hold the
    /// credential.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ended: Vec<crate::credential::Ended>,
    /// What asking the egress guard among its services to hold its control server to the
    /// credential its adapter was handed came to, where it was more than held at once:
    /// the guard restarted to take it up, or why it did not. Absent where none of its
    /// services is a guard speaking its contract, and on every rehearsal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secured: Option<String>,
}

/// A capability that would have nothing filling it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginUnfilled")]
pub struct Unfilled {
    /// The core name nothing would fill.
    pub capability: String,
    /// The plugin that is filling it now, which is the one going.
    ///
    /// Named rather than left to the reader, because the sentence an operator has to
    /// act on is *this is the only thing filling it* and a capability on its own does
    /// not say that.
    pub filled_by: String,
}

/// What taking a plugin off the machine came to, or would come to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginRemoval")]
pub struct Removal {
    /// The plugin this is about.
    pub plugin: String,
    /// Every service that stops when it goes, named before any of them does.
    ///
    /// By service rather than by plugin, because a service is what an operator notices
    /// stopping: a plugin that brought two containers takes two things away, and the
    /// plugin's name alone would not say which of the addresses they use goes quiet.
    /// None of them comes back — a removal is not a restart — which is why this is
    /// stated before the run rather than discovered after it.
    pub interrupts: Vec<String>,
    /// Every capability that would have nothing filling it afterwards.
    ///
    /// Stated before it happens rather than reported after, which is the requirement
    /// and also the only useful order: an operator told afterwards that their requests
    /// no longer reach anything has been informed rather than asked.
    pub leaves: Vec<Unfilled>,
    /// Whether the record of what is installed was written without it.
    ///
    /// False on a rehearsal and on a run that got as far as putting the files back and
    /// no further, which are two different machines and are told apart by what the
    /// reversal says rather than by a second flag here.
    pub removed: bool,
    /// What putting its changes back came to, or would come to.
    ///
    /// The rollback layer's own report rather than a shape of this verb's: a removal is
    /// a reversal with a name on it, and an account of its own would be a second
    /// description of the same work.
    pub went_back: crate::app::putting_back::Reversal,
    /// Every grant the removal ends, or would end: the plugin's own, and each another
    /// plugin holds of a credential of one of its services; each says the plugin may still
    /// hold the credential.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ended: Vec<crate::credential::Ended>,
    /// What was done with the files its services kept in volumes nobody named, before their
    /// containers were taken off. Absent where there were none, and on a reading.
    #[serde(default, skip_serializing_if = "crate::model::CarriedOver::is_empty")]
    pub carried_over: crate::model::CarriedOver,
    /// Each directory of its services people put things in, which stays.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spared: Vec<crate::model::Spared>,
}

/// Where an update did not hold: what putting the version it replaced back came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginRestored")]
pub struct Restored {
    /// The version put back, which is the one the record still names, with what it runs
    /// where the version that did not hold carries the same number.
    pub version: String,
    /// Whether everything its record says it placed is on the machine again.
    pub placed: bool,
    /// Whether its containers are running again.
    ///
    /// Apart from `placed`, because the two fail differently: a document that would not
    /// land is a disk, and a container that would not start is the engine — and an
    /// operator fixes them in different places.
    pub running: bool,
}

/// What updating a plugin came to, or would come to, as one account.
///
/// **One account, because it is one operation.** An update is the version installed
/// going back and another coming on, and a report that gave those as a removal and an
/// install side by side would invite reading them as two things that might each have
/// happened. What an operator has to be able to read off this is which version the
/// machine is on, and there are exactly two answers: the new one, where
/// `install.recorded` is true, or the one it replaced, which `restored` says the state
/// of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginUpdate")]
pub struct Update {
    /// The plugin this is about.
    pub plugin: String,
    /// The version the record named before this run, with what it runs where `to` carries
    /// the same number.
    pub from: String,
    /// The version this run installs, or would, with what it runs where `from` carries the
    /// same number.
    pub to: String,
    /// Every service of the installed version that stops, named before any of them
    /// does.
    pub interrupts: Vec<String>,
    /// What putting the installed version's changes back came to, or would come to.
    ///
    /// Where the plugin's own configuration directory holds what its service wrote, it
    /// is named here as still standing, which on an update is the point: the new
    /// version is started against the same directory, and an update that took it would
    /// be a reinstall that lost everything the old one knew.
    pub went_back: crate::app::putting_back::Reversal,
    /// The new version's own account: what it writes, what it has to prove, what it
    /// proved and what the stack's checks made of it — the same one an install gives,
    /// because it is the same work. `recorded` is whether the update holds.
    pub install: Install,
    /// Each service whose data the new version may migrate, with whether the update can be
    /// undone, until when and what that sets aside, or what leads back instead.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<crate::update::Change>,
    /// What was done with the files its services kept in volumes nobody named, before their
    /// containers were taken off. Absent where there were none, and on a reading.
    #[serde(default, skip_serializing_if = "crate::model::CarriedOver::is_empty")]
    pub carried_over: crate::model::CarriedOver,
    /// Each starting file whose placeholders the new version changes, as the installed
    /// version shipped it and as the new one ships it. The file on the machine is left as
    /// it is, so this is what it was seeded from set against what the new version would
    /// seed it from.
    pub reshipped: Vec<super::Reshipping>,
    /// What stopped the new version before its proofs could be asked, where something
    /// did: a write that would not land, a container that would not start, or a record
    /// that could not be written. A proof or a check that did not hold is in `install`.
    pub stopped: Option<String>,
    /// Where the update did not hold, what putting the version it replaced back came
    /// to. Absent on a rehearsal and on an update that held.
    pub restored: Option<Restored>,
}

/// A capability the operator chose one of a plugin's services to fill.
///
/// The only way anything a plugin brought comes to fill what the stack asks for in
/// place of the stack's own: a plugin cannot choose, and wiring by name is not
/// something a plugin can introduce. So what a plugin substituted is what the operator
/// substituted with it, and it is read off the recorded choices rather than off the
/// plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginSubstituted")]
pub struct Substituted {
    /// The plugin whose service it is.
    pub plugin: String,
    /// The capability it fills.
    pub capability: String,
    /// The service chosen.
    pub service: String,
}

/// What is installed, and what installing one came to.
///
/// One answer for the reading and for the verb, because they are one question: an
/// operator who has just installed something wants to see it among what they had, and
/// a rehearsal that showed only the new entry would not say what it is joining.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginInstalls")]
pub struct Installs {
    /// Every plugin the record holds.
    ///
    /// What it holds, rather than what it would hold: a rehearsal wrote nothing, so
    /// what it settled is in `install` and not here. A listing that counted it
    /// would report an install that did not happen.
    pub installed: Vec<Installed>,
    /// What this run's install came to, or nothing where it only read.
    ///
    /// Boxed for the reason the update is: it carries a whole account, and every other
    /// run's report would otherwise be as large as the one run that installs.
    pub install: Option<Box<Install>>,
    /// What this run's removal came to, or nothing where it removed nothing.
    ///
    /// Beside the install rather than in place of it, and never both at once: an
    /// install and a removal are two verbs with two accounts, and a field that held
    /// whichever happened would make a reader ask which one this was before they could
    /// read it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removal: Option<Box<Removal>>,
    /// What this run's update came to, or nothing where it updated nothing.
    ///
    /// A third field rather than an install and a removal filled in together, for the
    /// reason those two are apart: an update is one operation with one account.
    ///
    /// Boxed because it carries a whole install's account beside the reversal, and
    /// every other run's report would otherwise be as large as the one run that updates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update: Option<Box<Update>>,
    /// Every capability the operator chose an installed plugin's service to fill.
    ///
    /// Filled on the reading of what is installed, which is the one read of what each
    /// plugin is doing; a run that installs, updates or removes one leaves it empty,
    /// because none of them changes a choice.
    #[serde(default)]
    pub substituted: Vec<Substituted>,
    /// Whether each installed plugin's source can still be fetched, asked now.
    ///
    /// Filled on the reading of what is installed and nowhere else, for the reason
    /// `substituted` is: it is the one read an operator makes of what each plugin is
    /// doing, and the one moment this machine asks anybody where a plugin came from. A
    /// run that installs, updates or removes one leaves it empty.
    #[serde(default)]
    pub sources: Vec<Sourced>,
    /// Every answer an installed plugin's adapter gave outside its contract, kept until a
    /// proof it passes clears it: the plugin fills none of those capabilities meanwhile.
    ///
    /// Filled on the reading of what is installed, as `substituted` is.
    #[serde(default)]
    pub nonconforming: Vec<Nonconforming>,
    /// What asking for one of a plugin's demand recipes came to, or nothing where none
    /// was asked for.
    ///
    /// Boxed for the reason the install is: it carries a whole recipe, and every other
    /// run's report would otherwise be as large as the one run that asks for one.
    pub demand: Option<Box<Demand>>,
    /// What proving a plugin again came to, or nothing where nothing was proved.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<Reproof>,
    /// What this run's reading names itself, so an answer to it can say which reading
    /// it answered; nothing on the reading of what is installed, which offers nothing.
    ///
    /// Named part by part, so an answer refused because something moved is told which
    /// part did.
    pub agreement: Option<String>,
    /// Whether this was a rehearsal: what would have happened, with none of it done.
    ///
    /// Said in a field of its own so that a rehearsal is never told from the real run by
    /// its wording alone.
    pub rehearsed: bool,
    /// The operator's overlay and every service it changes, where there is one: merged
    /// over the project this run would start, and held to nothing lemonfiber vets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unvetted: Option<crate::model::Unvetted>,
    /// Each step after the act that did not come through, with why and what to do about it. The
    /// act held and is not undone for it. Absent where every such step came through, where the
    /// act owed none, and on a rehearsal.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsettled: Vec<crate::model::Unsettled>,
    /// What is said of each monitor the outside watcher lost to the act, its history with it,
    /// or would lose on a reading, or why it kept one back. Absent where it lost none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub watched: Option<String>,
    /// Each of lemonfiber's own guards this run moved onto its plugin after its own
    /// change, or on a reading would move, for good and with no yes of its own; one it
    /// could not move stays on offer and says why.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guards: Vec<crate::update::run::Moved>,
    /// Whether the stack runs no proxy, so a proxied service is reached on this machine
    /// alone.
    #[serde(default)]
    pub unproxied: bool,
    /// What was done with the files that services running in the network of the plugin's kept in
    /// volumes nobody named, and each service the act left as it was or did not start for that.
    /// Neither undoes the act. Absent where there were none.
    #[serde(default, skip_serializing_if = "crate::model::CarriedOver::is_empty")]
    pub carried_over: crate::model::CarriedOver,
}

/// What asking for one of an installed plugin's demand recipes came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginDemand")]
pub struct Demand {
    /// The plugin whose recipe it is.
    pub plugin: String,
    /// The recipe as the operator agrees to it: its calls, what it asks for, and every
    /// value it would carry where.
    pub recipe: super::Recipe,
    /// What running it came to, or nothing where it was only read.
    pub ran: Option<super::running::Ran>,
}

/// What asking an installed plugin's adapters again came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginReproof")]
pub struct Reproof {
    /// The plugin proved.
    pub plugin: String,
    /// Each proof asked, or that would be asked, with what it came to.
    pub proofs: Vec<super::Proving>,
    /// Every answer kept against the plugin when it was proved, which a pass clears.
    pub kept: Vec<Nonconforming>,
    /// Whether its adapters were asked, rather than only said to be.
    pub asked: bool,
    /// Whether every answer kept against the plugin was cleared, which a proof that did
    /// not hold never does.
    pub cleared: bool,
}

/// One answer a plugin's adapter gave outside a contract it speaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "PluginNonconforming")]
pub struct Nonconforming {
    /// The plugin whose adapter answered.
    pub plugin: String,
    /// The capability it was asked as.
    pub capability: String,
    /// The operation it was asked.
    pub operation: String,
    /// What was outside the contract.
    pub why: String,
    /// When it answered so.
    #[serde(deserialize_with = "crate::instant::kept")]
    pub at: crate::instant::Instant,
}

impl Nonconforming {
    /// What the plugin is asked nothing of, why and since when, and what lets it answer again.
    #[must_use]
    pub fn said(&self) -> String {
        format!(
            "{} is asked nothing over {}: on {} it answered {} outside that contract ({}). {} \
             asks it again, and clears this where it answers as it should.",
            self.plugin,
            self.capability,
            self.at.said(),
            self.operation,
            self.why,
            prove_command(&self.plugin)
        )
    }
}

/// The command that proves `plugin` again.
#[must_use]
pub fn prove_command(plugin: &str) -> String {
    format!("lemonfiber plugin prove {plugin}")
}

/// Whether one installed plugin's source can still be fetched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PluginSource")]
pub struct Sourced {
    /// The plugin, by its id.
    pub plugin: String,
    /// The source the record says it came from.
    pub from: String,
    /// What asking it came to.
    pub standing: Fetchable,
}

/// What asking a plugin's source came to.
///
/// **Unreachable is not untrusted.** A plugin whose source has gone keeps running as it
/// was installed; what it loses is the way to a newer version, and that is said now
/// rather than found out at the next update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(tag = "standing", rename_all = "kebab-case")]
#[schemars(rename = "PluginSourceStanding")]
pub enum Fetchable {
    /// It answered, so the plugin can be updated from it.
    Reachable,
    /// It did not answer, or is no longer there, so the plugin cannot be updated from it.
    Unreachable {
        /// What asking it said.
        why: String,
    },
    /// Nothing was asked, so nothing is known either way.
    Unasked {
        /// Why nothing was asked.
        why: String,
    },
}
