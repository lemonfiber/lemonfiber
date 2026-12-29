pub mod authoring;
pub mod catalogue;
pub mod conforming;
pub mod forming;
pub mod granting;
pub mod pinned;

pub use authoring::*;
pub use catalogue::*;
pub use conforming::*;
pub use forming::*;
pub use granting::*;
pub use pinned::*;

codes! {
    /// A check a plugin contributed did not hold.
    ///
    /// One code for all of them rather than one per plugin, because a code is a stable
    /// thing an operator searches for and a plugin's own name is not this build's to mint
    /// one from. Which check and which plugin is on the finding, where it can be read.
    CONTRIBUTED_FAILED = "PLUGIN-1" {
        severity: Error,
        status: 409,
        since: "0.16.0",
        meaning: "A check a plugin contributed to the doctor did not hold. The meaning is the \
            one the plugin declared with its first remedy; the message names the check, the \
            plugin, and each fault found.",
        remedy: "Follow the remedies the plugin declared, in order. Where it declared none, the \
            message says to ask the plugin's author.",
        household: fault,
    }
    /// The source names no plugin this build can read.
    UNREADABLE = "PLUGIN-2" {
        severity: Error,
        status: 404,
        since: "0.16.0",
        meaning: "What was named is not a plugin lemonfiber can read. Nothing was installed or \
            written.",
        remedy: "Point at the plugin's directory, or at the plugin.toml inside it.",
        household: fault,
    }
    /// The manifest is read and this build refuses what it declares.
    REFUSED = "PLUGIN-3" {
        severity: Error,
        status: 400,
        since: "0.16.0",
        meaning: "The plugin declares things lemonfiber will not install. The manifest is \
            refused whole — nothing was written — and the message lists every violation at once.",
        remedy: "Read what each one says, and take it up with whoever published the plugin.",
        household: fault,
    }
    /// The record of what is installed cannot be read.
    UNRECORDED = "PLUGIN-4" {
        severity: Error,
        status: 500,
        since: "0.16.0",
        meaning: "The record of what is installed could not be read, so lemonfiber will not say \
            that nothing is installed. The message names the file.",
        remedy: "Restore the file from a backup, or move it aside if nothing is installed.",
        household: fault,
    }
    /// The plugin is installed already.
    ALREADY = "PLUGIN-5" {
        severity: Error,
        status: 400,
        since: "0.16.0",
        meaning: "The plugin is already installed. Installing over it would be an update, and an \
            install is not one. Nothing was changed; the message names the version installed.",
        remedy: "Update it with lemonfiber plugin update on the new source, or remove it \
            first.",
        household: fault,
    }
    /// There is no stack on this machine to put a plugin's container in.
    NOWHERE = "PLUGIN-6" {
        severity: Error,
        status: 500,
        since: "0.16.0",
        meaning: "There is nowhere to install the plugin to: no stack directory has been set up.",
        remedy: "Run lemonfiber setup first, then install the plugin.",
        household: fault,
    }
    /// A directory or a document the install decided on would not land.
    UNWRITABLE = "PLUGIN-7" {
        severity: Error,
        status: 500,
        since: "0.16.0",
        meaning: "A file the install needed could not be written. The install stopped where it \
            was, and what it had written is on the change record.",
        remedy: "Check the permissions on the stack directory, then install it again. \
            lemonfiber history shows what was written.",
        household: fault,
    }
    /// The wiring went down and the record of what is installed did not.
    UNRECORDABLE = "PLUGIN-8" {
        severity: Error,
        status: 500,
        since: "0.16.0",
        meaning: "The plugin held every proof and could not be recorded as installed, so the \
            install was put back.",
        remedy: "Check the permissions on the configuration directory, then install it again.",
        household: fault,
    }
    /// The plugin's own service would not start, so nothing about it could be proved.
    UNPROVED = "PLUGIN-9" {
        severity: Error,
        status: 500,
        since: "0.16.0",
        meaning: "The plugin's service would not start, so nothing about it could be proved, and \
            the install was put back.",
        remedy: "Check that the stack is set up and the container engine is running, then \
            install it again.",
        household: fault,
    }
    /// Nothing by that name is installed on this machine.
    NOTHING_TO_REMOVE = "PLUGIN-10" {
        severity: Error,
        status: 404,
        since: "0.16.0",
        meaning: "There is no installed plugin by that name, so nothing was removed. The message \
            lists what is installed.",
        remedy: "See what is on this machine with lemonfiber plugin installed, and remove it \
            by that id.",
        household: fault,
    }
    /// Nothing by that id is installed, so there is no version to replace.
    NOTHING_TO_UPDATE = "PLUGIN-11" {
        severity: Error,
        status: 404,
        since: "0.16.0",
        meaning: "The plugin is not installed, so there is nothing to update. Nothing was \
            changed.",
        remedy: "Install it instead, with lemonfiber plugin install on the same source.",
        household: fault,
    }
    /// The version installed would not come off, so nothing else was touched.
    STUCK = "PLUGIN-12" {
        severity: Error,
        status: 500,
        since: "0.16.0",
        meaning: "The installed version would not stop, so it was not updated. It is still \
            installed, and nothing else changed.",
        remedy: "Check the container engine is running, then try the update again.",
        household: fault,
    }
    /// Raised when a plugin's service would answer on a label another plugin's already does.
    ANSWERED = "PLUGIN-13" {
        severity: Error,
        status: 400,
        since: "0.16.0",
        meaning: "The plugin's service would answer on a hostname another plugin already answers \
            on. The proxy will not start with two sites at one address, because that would bring \
            down every route it serves.",
        remedy: "Give the plugin's service another hostname in its manifest, or remove the other \
            plugin first.",
        household: fault,
    }
    /// Raised when a plugin is installed from a source other than the one its name is
    /// already installed from.
    TWO_SOURCES = "PLUGIN-14" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The plugin is already installed from another source, and this is a second one \
            for the same name. Two sources for one name are two plugins as far as anybody can \
            tell, and which of them this machine runs is yours to choose. Nothing was written; \
            the message names both sources.",
        remedy: "To run the new source in its place, run lemonfiber plugin update on it. To \
            keep the one installed, nothing needs doing.",
        household: fault,
    }
    /// Raised when a plugin is named from a git source and fetching from one is
    /// switched off.
    SOURCE_OFF = "PLUGIN-15" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "Fetching a plugin from a git source is switched off on this machine, so the \
            source was not asked. Nothing was fetched or installed.",
        remedy: "Install it from a directory instead, or allow it with lemonfiber config set \
            LEMONFIBER_REACH_PLUGIN_SOURCE on.",
        household: fault,
    }
    /// Raised when a git source could not be reached or would not hand over a revision.
    UNFETCHED = "PLUGIN-16" {
        severity: Error,
        status: 500,
        since: "0.17.0",
        meaning: "The git source could not be fetched: it did not answer, or would not hand over \
            the revision asked for. Nothing was installed, and the message carries what went \
            wrong.",
        remedy: "Check the address, and that this machine can reach it, then install it again.",
        household: fault,
    }
    /// Raised when a git source holds no branch, tag or commit by the name given.
    NO_REVISION = "PLUGIN-17" {
        severity: Error,
        status: 404,
        since: "0.17.0",
        meaning: "The git source holds no branch, tag or commit by the name given. Nothing was \
            fetched or installed.",
        remedy: "Name a branch, a tag or a whole commit after the last \"@\", or leave it off for \
            what the source serves by default.",
        household: fault,
    }
    /// Raised when a plugin's service would be named, where lemonfiber keeps what a
    /// service holds, as another installed plugin's service already is.
    SPELLED_ALIKE = "PLUGIN-24" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The plugin's service would be named as another installed plugin's service \
            already is, once case and \"-\" or \"_\" are set aside. lemonfiber writes a plugin's \
            container under its service's name and keeps what the service holds in settings \
            named after it, so the two would be one container sharing one credential. Nothing \
            was written; the message names both services.",
        remedy: "Remove the other plugin first, or install a version of this one whose service \
            is named otherwise.",
        household: fault,
    }
    /// Raised when an install, an update or a removal answers an offer that was read
    /// against a plugin, a stack or a record that has since moved.
    PLUGIN_OFFER_MOVED = "PLUGIN-25" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "That agreement was given for a different reading of the plugin: since it was \
            read, the plugin, the stack or the record of what is installed changed. Agreeing to \
            it now would be agreeing to something nobody saw, so nothing was changed; the \
            message names what moved.",
        remedy: "Read it again, and answer the name it prints.",
        household: fault,
    }
    /// Raised when a value a recipe would carry to a destination, or the egress guard's
    /// shape a service would take, was not approved as itself, or an approval names
    /// something the reading does not list.
    UNAPPROVED = "PLUGIN-26" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "A value a recipe would send to another host, or the egress guard's shape a \
            service would take, was not approved as itself, or an approval names something the \
            reading does not list. Each is agreed to on its own, apart from the plugin, so \
            nothing was changed.",
        remedy: "Approve each one the reading lists, by name, with --approve, and nothing \
            else.",
        household: fault,
    }
    /// Raised when the source an update names holds a different plugin from the one
    /// it was asked to update.
    ANOTHER_PLUGIN = "PLUGIN-27" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The source the update names holds a different plugin from the one it was asked \
            to update. An update puts a new version of the installed plugin in its place, so \
            nothing was changed.",
        remedy: "Name a source that holds the plugin being updated, or install the other one on \
            its own.",
        household: fault,
    }
    /// Raised when a plugin's service would take a name, a port or a label something
    /// already on this machine holds: a service of the stack or of the operator's
    /// overlay, another plugin's port, or a site in the proxy's live configuration.
    OCCUPIED = "PLUGIN-28" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The plugin's service would take a name, a port or a label something on this \
            machine already holds: a service of the stack or of your own overlay, another \
            plugin's port, or a site the proxy already serves. Nothing was written; the message \
            names each clash.",
        remedy: "Rename or move what holds them, or install a version of the plugin that \
            declares others.",
        household: fault,
    }
    /// Raised when a git source is named over a transport other than https, before
    /// anything is asked of it.
    SCHEME_REFUSED = "PLUGIN-31" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The git source is named over a transport other than https, so nothing was \
            asked of it and nothing was installed. A source fetched over anything else can be \
            read or rewritten on its way here.",
        remedy: "Name the same repository by its https address.",
        household: fault,
    }
    /// Raised when a git source's host is, or stands for, an address on this machine
    /// or on a network of its own: loopback, private, link-local or unspecified.
    ADDRESS_REFUSED = "PLUGIN-32" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The git source's host is, or stands for, an address on this machine or on a \
            network of its own — loopback, private, link-local or unspecified. A plugin is \
            fetched only from somewhere every machine could reach, so nothing was fetched and \
            nothing was installed.",
        remedy: "Install it from a directory on this machine, or from a public https address.",
        household: fault,
    }
    /// Raised when a recipe substitutes a value into a header's name, which is a fixed
    /// identifier of the protocol and written out; the manifest's every other fault is
    /// listed beside it.
    HEADER_NAMED = "PLUGIN-33" {
        severity: Error,
        status: 400,
        since: "0.17.0",
        meaning: "The plugin's recipe substitutes a value into a header's name, which is a fixed \
            identifier of the protocol and is written out. The manifest is refused whole — \
            nothing was installed or written — and the message lists every other violation \
            beside it.",
        remedy: "Read what each one says, and take it up with whoever published the plugin.",
        household: fault,
    }
    /// Raised when a recipe of the act asks the operator for a value that was not
    /// given, or a value was given that no recipe of the act asks for.
    INPUT_UNMATCHED = "PLUGIN-34" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "A recipe of the plugin asks the operator for a value that was not given, or a \
            value was given that no recipe of it asks for. Nothing was installed and nothing was \
            written, and the message names each input.",
        remedy: "Give each input the plugin's recipes ask for, by name, and nothing else.",
        household: fault,
    }
    /// Raised when a recipe's call was not sent because its host stands for an address
    /// not out on the internet; the install or update was put back.
    CALL_REFUSED = "PLUGIN-35" {
        severity: Error,
        status: 500,
        since: "0.18.0",
        meaning: "A recipe's call names a host that is, or stands for, an address not out on the \
            internet, so it was not sent. The install or update was put back, and the message \
            names the steps that had run before it.",
        remedy: "Read what the message says, and take it up with whoever published the plugin.",
        household: fault,
    }
    /// Raised when a recipe's step failed any other way — nothing answered, the answer
    /// was not the one it expects, a capture found nothing, or the answer was larger
    /// than a recipe reads; the install or update was put back.
    STEP_FAILED = "PLUGIN-36" {
        severity: Error,
        status: 500,
        since: "0.18.0",
        meaning: "A step of a recipe failed: nothing answered, the answer was not the one the \
            recipe expects, a capture found nothing, or the answer was larger than any a recipe \
            reads. The install or update was put back, and the message names the steps that had \
            run before it.",
        remedy: "Check the service the recipe calls is running, then try again. If it keeps \
            failing, take it up with whoever published the plugin.",
        household: fault,
    }
    /// Raised when a recipe's call path is not a plain absolute path; the manifest's
    /// every other fault is listed beside it.
    PATH_NOT_PLAIN = "PLUGIN-37" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "A recipe's call path is not a plain absolute path. The manifest is refused \
            whole — nothing was installed or written — and the message lists every other \
            violation beside it.",
        remedy: "Read what each one says, and take it up with whoever published the plugin.",
        household: fault,
    }
    /// Raised when a recipe's call was not sent because a value it carries may not go
    /// where it was going: not where its pairs say, not back to the service a
    /// credential belongs to, or outside without its approval; the install or update
    /// was put back.
    VALUE_WITHHELD = "PLUGIN-38" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "A recipe's call would have carried a value somewhere it may not go: not where \
            the plugin's pairs say, not back to the service a credential belongs to, or outside \
            without the operator's approval. It was not sent, and the install or update was put \
            back.",
        remedy: "Read what the message says, and take it up with whoever published the plugin.",
        household: fault,
    }
    /// Nothing by that id is installed, so there is nothing to prove again.
    NOTHING_TO_PROVE = "PLUGIN-39" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "The plugin is not installed, so nothing was asked and nothing was cleared. The \
            message lists what is installed.",
        remedy: "See what is on this machine with lemonfiber plugin installed, and prove it by \
            that id.",
        household: fault,
    }
    /// Raised when a proof an installed plugin declares, run as the image's own program,
    /// does not hold in the doctor.
    PROOF_RUN_FAILED = "PLUGIN-41" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "A proof an installed plugin declares ran the image's own program in a \
            container of its own, and what it came to is not what the proof declares. The \
            message names the proof, the plugin and each fault.",
        remedy: "Prove the plugin again with lemonfiber plugin prove, and take what it says up \
            with whoever published the plugin.",
        household: fault,
    }
    /// Raised when a proof an installed plugin declares, asked of its service, does not
    /// hold in the doctor.
    PROOF_ASKED_FAILED = "PLUGIN-43" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "A proof an installed plugin declares asked one of its services a question, and \
            the answer is not what the proof declares. The message names the proof, the plugin \
            and each fault.",
        remedy: "Prove the plugin again with lemonfiber plugin prove, and take what it says up \
            with whoever published the plugin.",
        household: fault,
    }
    /// Raised when a part this build installs as a plugin still runs as the stack's own
    /// service, or a plugin is installed at another copy than the one this build ships, so
    /// moving or updating it is on offer.
    MOVE_OFFERED = "PLUGIN-42" {
        severity: Warning,
        status: 409,
        since: "0.18.0",
        meaning: "This release runs a part of the stack as a plugin, and this machine still runs \
            it as the stack's own service. Moving it in place keeps its container name, its \
            configuration, its data and its credentials. Or a plugin here was installed from \
            an earlier release, and this one ships a newer copy. Until the stack is updated \
            each keeps running as it is.",
        remedy: "Read what would change with lemonfiber update stack, then confirm it with \
            lemonfiber update stack --confirm.",
        household: fault,
    }
    /// Raised when a run names a plugin that is not installed, or a demand recipe the
    /// plugin does not declare.
    NOTHING_TO_RUN = "PLUGIN-44" {
        severity: Error,
        status: 404,
        since: "0.18.0",
        meaning: "There is no installed plugin by that name, or it declares no recipe by that \
            name that runs on demand, so nothing was run. The message lists what there is.",
        remedy: "See what is installed with lemonfiber plugin installed, and each plugin's \
            demand recipes on its reading, and run one by those names.",
        household: fault,
    }
    /// Raised when the manifest kept for an installed plugin is missing or is not the one
    /// that was installed, so its demand recipes cannot be read.
    MANIFEST_UNKEPT = "PLUGIN-45" {
        severity: Error,
        status: 409,
        since: "0.18.0",
        meaning: "A demand recipe is run from the manifest kept beside the install record when \
            the plugin was installed, and that manifest is missing or is not the one the record \
            names, so nothing was run.",
        remedy: "Update the plugin from its source with lemonfiber plugin update, which keeps \
            its manifest again, then run the recipe.",
        household: fault,
    }
    /// Raised when a plugin's setting or secret names, as the variable an earlier release
    /// kept its value under, one another installed plugin's setting or secret names.
    EARLIER_TAKEN = "PLUGIN-48" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "A setting or a secret of the plugin names in was the variable an earlier \
            release kept its value under, and another installed plugin's setting or secret names \
            the same one, so the stack's value would be filed under both. Nothing was written; \
            the message names both.",
        remedy: "Remove the other plugin first, or install a version of this one whose was \
            names the variable its own setting was kept under.",
        household: fault,
    }
    /// Raised when a recipe runs on claim in a plugin none of whose services speaks
    /// `owner.claim@1`; the manifest's every other fault is listed beside it.
    UNCLAIMED_RECIPE = "PLUGIN-53" {
        severity: Error,
        status: 400,
        since: "0.18.0",
        meaning: "A recipe of the plugin runs once a part it claims is lemonfiber's, and none of \
            its services claims a part, so the recipe would never run. The manifest is refused \
            whole — nothing was installed or written — and the message names the recipe and \
            lists every other violation beside it.",
        remedy: "Take it up with whoever published the plugin: a recipe that runs on claim \
            belongs to a plugin whose adapter speaks owner.claim@1.",
        household: fault,
    }
    /// Raised when an image a plugin pins carries a signature that verifies against none
    /// of the keys named for that image.
    UNSIGNED_AS_NAMED = "PLUGIN-54" {
        severity: Error,
        status: 400,
        since: "0.19.2",
        meaning: "An image the plugin pins carries a signature or an attestation, and it \
            verifies against none of the keys named for that image. A claimed signature that \
            does not hold is refused: nothing was installed or written, and the message names \
            the service, the image and why.",
        remedy: "Take it up with whoever published the plugin, or with whoever named its keys: \
            the image or the keys named for it are not the ones that were signed.",
        household: fault,
    }
    /// Raised when a key named for a plugin's images is not one lemonfiber reads.
    NAMED_KEY_UNREADABLE = "PLUGIN-55" {
        severity: Error,
        status: 400,
        since: "0.19.2",
        meaning: "A key named for the plugin's images is neither a P-256 public key nor a \
            keyless identity lemonfiber reads, so its images cannot be checked against it. \
            Nothing was installed or written, and the message names the key and what is wrong \
            with it.",
        remedy: "Take it up with whoever named the plugin's keys.",
        household: fault,
    }
    /// Raised when a key is named for a service the plugin does not declare.
    KEY_FOR_UNDECLARED = "PLUGIN-56" {
        severity: Error,
        status: 400,
        since: "0.19.2",
        meaning: "A key is named for the image of a service the plugin does not declare, so \
            the keys named and the plugin are not about the same images. Nothing was installed \
            or written, and the message names the key and the service.",
        remedy: "Take it up with whoever named the plugin's keys: each key names the service \
            whose image it signs.",
        household: fault,
    }
    /// Raised when data already there was written by an older version than a service takes.
    DATA_TOO_OLD = "PLUGIN-61" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A service would start on data an older version of it wrote than it takes. It \
            would convert that data as it starts, one way, so nothing was started, stopped or \
            written, and what ran goes on running.",
        remedy: "Make a copy of the data, update the service where it is now to the version the \
            message names, and run this again; or start without the data, as the message says.",
        household: fault,
    }
    /// Raised when two sources say two versions wrote the data already there.
    DATA_CONTRADICTED = "PLUGIN-62" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "What lemonfiber wrote down of a service's data and the container that stands \
            on it name two versions, and the service does not run to say which. Nothing was \
            changed.",
        remedy: "Start the service as it is now, so it can say its version, and run this again.",
        household: fault,
    }
    /// Raised when nothing says which version wrote the data already there.
    DATA_UNDATED = "PLUGIN-63" {
        severity: Error,
        status: 409,
        since: "0.20.0",
        meaning: "A service takes data from one version on, and nothing says which version wrote \
            the data already there: it does not run, lemonfiber wrote nothing down, and no \
            container stands on it. Nothing was changed.",
        remedy: "Start the service as it was, so it can say its version, and run this again.",
        household: fault,
    }
}
