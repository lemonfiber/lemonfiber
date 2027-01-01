//! What this product knows about the person running it, and what would notice it
//! starting to know something.
//!
//! Every claim here is a claim about an absence, which is the hardest kind to keep:
//! it is true today by nobody having added anything, and one commit undoes it. So
//! none of these tests asserts the absence directly. Each reads a corpus that grows
//! when somebody adds something — the resolved dependency graph, the hosts the
//! shipped source names, the reaches of the one port that produces unpredictable
//! bytes — and fails on anything in it that is not written down here with a reason.
//!
//! **The corpus is what ships**, in the sense [`source_tree::shipped`] means: a
//! file's own tests cut off the bottom, and a module the compiler only builds for
//! tests dropped whole. A fixture naming an address is a fixture.
//!
//! **What is not covered**, since a guard that reads as wider than it is becomes a
//! reason not to look. A host assembled at runtime rather than written down is
//! invisible to the sweep below, and so is one that arrives from configuration —
//! the operator's own indexer is exactly that, and is theirs to name. What the
//! randomness sweep holds is the *reach*, not what becomes of the bytes: the
//! declaration is where somebody has to write that down, and writing it down is the
//! moment anybody asks whether the value outlives the run. Neither gap is closed by
//! reading source text, and both are closed at the seam instead — there is one
//! transport and one randomness port, and a new reach of either is red here before
//! it is anything else.

use std::collections::{BTreeMap, BTreeSet};

use crate::refused::{COLLECTING, RUNNING, banned, belongs, family, resolved};
use crate::source_tree::{crates_that_ship, in_a_crate_that_ships, shipped};

/// Whether lemonfiber itself sends a request to a host it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// lemonfiber sends a request there, or asks a container to.
    Asked,
    /// The name appears in something an operator reads and nothing fetches it.
    Printed,
}

/// Every host outside this machine that the shipped half of this workspace names,
/// what lemonfiber does about it, and why it is there.
///
/// The list is short by design and the shortness is the claim. A host arriving here
/// is a decision somebody writes a sentence for; a host arriving in the source and
/// not here fails, which is the half that survives an update check being added by
/// whoever is in a hurry.
const NAMED: &[(&str, Reach, &str)] = &[
    (
        "api.github.com",
        Reach::Asked,
        "where this project's own releases are listed, asked at most once a day to find out \
         whether a newer lemonfiber exists; the request is unauthenticated and carries no \
         identifier, no configuration and not even the version running, and one setting \
         stops it entirely",
    ),
    (
        "api.pushbullet.com",
        Reach::Asked,
        "the second of the two places a household member may already receive what the request \
         service sends them, written to only where that member gave it an address and left \
         refusals switched on there, and carrying the reason their request was turned down \
         and nothing about them or this machine",
    ),
    (
        "api.pushover.net",
        Reach::Asked,
        "the first of those two, reached the same way and under the member's own application \
         rather than any of this household's",
    ),
    (
        "docs.docker.com",
        Reach::Printed,
        "where a remedy sends an operator who has no container engine; the sentence is printed \
         beside the finding and nothing here fetches it",
    ),
    (
        "duckduckgo.com",
        Reach::Printed,
        "where the dashboard's search box sends what somebody types into it, unless the \
         operator records another address; the browser goes there when somebody searches, and \
         nothing here fetches it",
    ),
    (
        "github.com",
        Reach::Asked,
        "the community quality guides the quality sync tool syncs profiles from, asked for once \
         per diagnosis so a sync that would bring nothing back is reported rather than assumed \
         fine",
    ),
    (
        "icanhazip.com",
        Reach::Asked,
        "the second of two independent addresses the leak check compares egress against, \
         asked by the container rather than by lemonfiber, because two sources disagreeing is \
         the only way a wrong one is distinguishable from a working tunnel",
    ),
    (
        "ifconfig.me",
        Reach::Asked,
        "the first of those two, and the default an operator replaces or switches off with \
         one setting",
    ),
    (
        "image.tmdb.org",
        Reach::Asked,
        "where the request service's catalogue publishes a title's poster; lemonfiber fetches \
         the poster of a title a member's search found from beneath this address and nowhere \
         else, and hands the member the picture so their own device never reaches it",
    ),
    (
        "in-toto.io",
        Reach::Printed,
        "the prefix of the statement type a signed attestation names its payload by, read to \
         tell a statement lemonfiber checks from one it does not; it is an identifier inside \
         the attestation and nothing fetches it",
    ),
    (
        "lemonfiber.app",
        Reach::Printed,
        "where the reference for an error code lives, printed beside the code so somebody \
         reading a failure can go and look it up themselves; and the sender every wake's \
         signature names, the same on every stack so it names no household, an identifier \
         inside the signed token a push service reads that nothing fetches",
    ),
    (
        "mds3.fidoalliance.org",
        Reach::Printed,
        "where the FIDO Alliance's Metadata Service publishes the authenticator metadata file, \
         printed so the operator knows where to download it; lemonfiber imports only the file \
         the operator hands it and never fetches it",
    ),
    (
        "schemas.microsoft.com",
        Reach::Printed,
        "the namespace a Windows task definition is written in, which names the format Task \
         Scheduler reads; it is an identifier inside the file and nothing fetches it",
    ),
    (
        "slsa.dev",
        Reach::Printed,
        "the prefix of the predicate type a build provenance statement in an image index names \
         itself by, read to pick those statements out from the rest; it is an identifier in the \
         registry's answer and nothing fetches it",
    ),
    (
        "trash-guides.info",
        Reach::Printed,
        "named in a comment as where the community profiles come from; the quality sync tool \
         syncs them on its own schedule and lemonfiber never reads that site",
    ),
];

/// The reaches of the one port that produces unpredictable bytes, and what each
/// makes of them.
///
/// The question a persistent installation identifier would be the wrong answer to
/// is *what is this value, and does it outlive the run* — so that is what an entry
/// says. Five, and none of them is about the installation: two mint credentials for
/// something on this machine, two are salts that exist precisely so one value cannot
/// be recognised as another, and the fifth is a key that never leaves the disk it is
/// written to.
///
/// That fifth one is the entry worth reading twice, because it is the only one that is
/// deliberately *stable* — which is the shape an identifier has. What makes it not one
/// is the other half of the question: nothing carries it anywhere.
const MINTING: &[(&str, &str)] = &[
    (
        "crates/lemonfiber-core/src/listener/drawing.rs",
        "the port the stack's own containers reach the core on. It is kept beside the settings \
         and told to those containers and the fences before them; the doctor names it to the \
         operator, so a bundle they share may hold it. It is one of 12768 that every \
         installation draws from, and no request that leaves this machine carries it",
    ),
    (
        "crates/lemonfiber-core/src/app/admitting/signing_in.rs",
        "the device name one household member's sign-in, or claim, is given at the media \
         server. Drawn fresh for every sign-in, held in memory with nothing but that sign-in's session, sent \
         only to the media server on this machine, and never written down or reused — so it \
         names one sign-in and nothing about the installation, and a second sign-in carries \
         another",
    ),
    (
        "crates/lemonfiber-api/src/guard.rs",
        "the token every web request must carry, and the name a long job is redeemed by. Minted \
         per run, held in memory, and never written down — a second run of the surface issues \
         another",
    ),
    (
        "crates/lemonfiber-core/src/app/admitting/sessions.rs",
        "a session's secret, drawn fresh for every sign-in, handed only to whoever signed \
         in, held in memory for the session's life and never written down, so it names one \
         session and nothing about the installation, and the next sign-in carries another",
    ),
    (
        "crates/lemonfiber-core/src/keys.rs",
        "the secret of one integration key the operator minted for a program they chose. Shown \
         once, in the reply that minted it, and kept only as a digest; it identifies the key it \
         was minted for, which the operator can revoke, and nothing about the installation — a \
         second key carries another",
    ),
    (
        "crates/lemonfiber-core/src/plugin/seeding.rs",
        "the credential a plugin's upstream answers to, minted at install for that one service, \
         and the salt its hashed form is written with. Held in the secret store and written into \
         the service's own files and its adapter's on this machine, and sent nowhere else; a \
         reinstall elsewhere mints another. Also the stand-in a recording, a proof or a lent \
         adapter gives a throwaway service for a value only the operator holds, made for that \
         one run: it reaches only the throwaway container, every answer is scrubbed of it before \
         a recording is written, and the next run makes another, so it outlives nothing that \
         could identify this installation",
    ),
    (
        "crates/lemonfiber-core/src/screening/door.rs",
        "the id of one play of an item, drawn fresh for each play and named in the stream or \
         playlist location the member plays from, which the media server in this stack \
         answers. The next play draws another, so it outlives nothing that could identify this \
         installation",
    ),
    (
        "crates/lemonfiber-core/src/secret.rs",
        "the two passwords lemonfiber has to mint rather than read: the torrent client's web UI \
         and the media server's administrator. Recorded in the settings file because the \
         services authenticate with them, and sent to those services on this machine and \
         nowhere else",
    ),
    (
        "crates/lemonfiber-core/src/admission.rs",
        "the salt one stored password is hashed with. Deliberately different for every record \
         and never sent anywhere: it is what stops two machines writing down the same password \
         the same way, which is the opposite of a value anything could be recognised by",
    ),
    (
        "crates/lemonfiber-core/src/bundle/allowed.rs",
        "the salt a support bundle's redaction marks are derived from. Made for one bundle and \
         discarded with it, so the same withheld value carries a different mark in the next \
         one — deliberately not stable, and stability is what an identifier is",
    ),
    (
        "crates/lemonfiber-core/src/companion/identifier.rs",
        "the stack's own identifier, which a paired phone knows this stack by. It outlives the \
         run and has to — a phone pairing again has to land on the machine it already holds — \
         and it is derived from nothing, so it carries nothing about the address, the household \
         or anybody in it. It leaves this machine only inside pairing material, which the \
         operator hands to their own phone themselves; it reaches no request this product \
         makes, no report sent anywhere and no bundle",
    ),
    (
        "crates/lemonfiber-core/src/device_keys/challenge.rs",
        "the challenge a phone signs to prove the operator for one mint. Drawn fresh for each \
         asking, held in memory for one minute and spent by the first request presenting it, \
         never written down — so it names one mint and nothing about the installation, and \
         the next mint is handed another",
    ),
    (
        "crates/lemonfiber-core/src/app/lent.rs",
        "the key pair a stack signs its wakes with, and the key and the salt each wake is \
         encrypted under. The pair is drawn once and its public half goes with every wake, to \
         the distributor a phone of the household registered and nowhere else, as RFC 8292 \
         has it; the others are drawn for one message and discarded with it",
    ),
    (
        "crates/lemonfiber-core/src/sign_in_codes.rs",
        "the handle a member's device finishes signing in by a code with. Drawn fresh for each \
         code, held in memory against the session that asked until the code is spent or lapses, \
         never written down or sent anywhere but back to that device — so it names one sign-in \
         and nothing about the installation, and the next code is handed another",
    ),
    (
        "crates/lemonfiber-core/src/settings/secrets/keyed.rs",
        "the secret store's key, which every fingerprint of a secret in the change journal is \
         keyed under. It is drawn once, written into the owner-only secret store and read \
         nowhere else: it reaches no request, no report and no bundle, so there is nobody it \
         could identify this installation to",
    ),
];

/// What a file that takes bytes from the randomness port holds: the port's name,
/// and the call.
///
/// Both, because either alone reads the wrong files. `.bytes(` on its own is also
/// how a string is walked byte by byte, which two files here do and neither has
/// anything to do with randomness; the port's name on its own is also what a
/// signature passing the port along says, and a file that only hands it on mints
/// nothing.
const MINTED_BY: (&str, &str) = ("Random", ".bytes(");

/// The one adapter allowed to reach the operating system's randomness, and the call
/// it reaches it with.
const OS_RANDOMNESS: (&str, &str) = ("crates/lemonfiber-random/src/lib.rs", "getrandom");

/// The text inside double quotes on one line.
fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('"').skip(1).step_by(2)
}

/// The host a piece of text names, where it names one outside this machine.
///
/// A name with no dot is a container on the stack's own network or a placeholder a
/// format string fills in; a loopback address is this machine; and the top-level
/// names reserved for documentation cannot be registered by anybody, so a URL under
/// one is an illustration rather than a destination.
fn host_of(said: &str) -> Option<String> {
    let after = said
        .split_once("://")
        .filter(|(scheme, _)| scheme.ends_with("http") || scheme.ends_with("https"))
        .map(|(_, rest)| rest)?;
    let host: String = after
        .chars()
        .take_while(|letter| letter.is_ascii_alphanumeric() || *letter == '.' || *letter == '-')
        .collect();
    let reserved = [".example", ".test", ".invalid", ".localhost"];
    if !host.contains('.')
        || host.parse::<std::net::IpAddr>().is_ok()
        || reserved.iter().any(|end| host.ends_with(end))
    {
        return None;
    }
    Some(host.to_ascii_lowercase())
}

/// Every host outside this machine the shipped half of this workspace names, and
/// where each was written.
fn hosts() -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (file, ships) in shipped() {
        for (number, line) in ships.lines().enumerate() {
            for host in quoted(line)
                .chain(std::iter::once(line))
                .filter_map(host_of)
            {
                let at = format!("{file}:{}", number + 1);
                let seen = found.entry(host).or_default();
                if !seen.contains(&at) {
                    seen.push(at);
                }
            }
        }
    }
    found
}

/// Nothing in the dependency graph is a thing that reports on its users.
///
/// The graph rather than the manifests, because a collector arrives as somebody
/// else's dependency at least as easily as it arrives as one of ours — and a
/// direct-dependency check would pass on a transitive one while reading as though
/// it had looked.
#[test]
fn nothing_this_binary_is_built_from_collects() {
    let collectors = family(COLLECTING);
    assert!(
        !collectors.is_empty(),
        "deny.toml gives no package the reason {COLLECTING:?}, so this sweeps for nothing"
    );
    let carried: Vec<String> = resolved()
        .into_iter()
        .filter(|name| belongs(name, &collectors))
        .collect();
    assert!(
        carried.is_empty(),
        "these are in the resolved graph and each of them exists to report somewhere: \
         {carried:?}"
    );
}

/// Every package the ban list refuses belongs to a family a guard sweeps for.
///
/// `cargo deny` reads a name at a time and is the one that runs on a dependency bump
/// nobody opened; the guards read the graph as resolved and match a family by its
/// stem. An entry whose reason is neither family's is a refusal no sweep reads, and
/// an entry with no reason at all is one no guard can place.
#[test]
fn every_refusal_belongs_to_a_family_a_guard_sweeps_for() {
    let stray: Vec<(String, String)> = banned()
        .into_iter()
        .filter(|(_, reason)| reason != COLLECTING && reason != RUNNING)
        .collect();
    assert!(
        stray.is_empty(),
        "deny.toml refuses these for a reason neither guard sweeps for: {stray:?}"
    );
}

/// Every host the shipped half names is written down, with what it is for.
///
/// Held in both directions. A host in the source and not on the list fails, which is
/// what makes an update check somebody adds a red run rather than a thing to notice
/// in review; and a host on the list that the source no longer names fails too,
/// because an entry excepting nothing reads as a decision about this product and is
/// a decision about a product that has moved on.
#[test]
fn every_host_beyond_this_machine_is_written_down() {
    let found = hosts();
    assert!(
        found.contains_key("ifconfig.me"),
        "the sweep found no host it is known to ship, so it is reading the wrong tree: {:?}",
        found.keys().collect::<Vec<_>>()
    );
    let declared: BTreeSet<&str> = NAMED.iter().map(|(host, _, _)| *host).collect();
    let undeclared: Vec<String> = found
        .iter()
        .filter(|(host, _)| !declared.contains(host.as_str()))
        .map(|(host, at)| format!("{host} ({})", at.join(", ")))
        .collect();
    assert!(
        undeclared.is_empty(),
        "the shipped source names these and nothing says what they are for — say whether \
         lemonfiber asks them for anything, and what turning that off would cost: {undeclared:?}"
    );
    let stale: Vec<&str> = declared
        .into_iter()
        .filter(|host| !found.contains_key(*host))
        .collect();
    assert!(
        stale.is_empty(),
        "these are written down as hosts this product names and nothing names them any \
         more: {stale:?}"
    );
}

/// Every host written down says what it is for.
///
/// A list whose entries may be blank is a list of names, and a name explains nothing
/// to whoever reads it next. A reason is a sentence somebody can disagree with.
#[test]
fn every_host_written_down_says_what_it_is_for() {
    let silent: Vec<&str> = NAMED
        .iter()
        .filter(|(_, _, reason)| reason.split_whitespace().count() < 8)
        .map(|(host, _, _)| *host)
        .collect();
    assert!(
        silent.is_empty(),
        "these are named in what ships and the list does not say what for: {silent:?}"
    );
    assert!(
        NAMED.iter().any(|(_, reach, _)| *reach == Reach::Asked),
        "nothing on this list is asked for anything, which means the distinction it draws is \
         not being drawn"
    );
}

/// The hosts this product asks for something are exactly the ones it tells the
/// operator about.
///
/// The sweep above reads source text and the enumeration is what an operator can
/// list, and until they are held to each other neither is worth much: a host could
/// be written down here and left out of the list somebody reads, or listed and
/// reached from nowhere. Held with the settings as they arrive and no stack
/// materialised, which is what leaves exactly the destinations that are constants —
/// the registries come from whichever images a stack declares, and the indexer and
/// the provider are wherever this operator pointed them.
#[test]
fn what_the_source_asks_for_is_what_the_operator_is_told_about() {
    let asked: BTreeSet<&str> = NAMED
        .iter()
        .filter(|(_, reach, _)| *reach == Reach::Asked)
        .map(|(host, _, _)| *host)
        .collect();
    let listed: BTreeSet<String> = lemonfiber_core::outbound::leaving(
        &lemonfiber_core::config::Settings::default(),
        &[],
        &[],
        &lemonfiber_core::outbound::Noted::default(),
        &|_| None,
    )
    .ours
    .into_iter()
    .flat_map(|entry| entry.destination)
    .filter_map(|where_to| host_of(&where_to))
    .collect();
    assert!(
        !listed.is_empty(),
        "the enumeration names nowhere at all, so this is holding the sweep to nothing"
    );
    assert_eq!(
        listed,
        asked.iter().map(|host| (*host).to_owned()).collect(),
        "the shipped source asks somewhere the operator is not told about, or the list \
         names somewhere nothing asks — the enumeration is what an operator acts on, so \
         the two cannot differ"
    );
}

/// Nothing mints a value this installation could be recognised by.
///
/// There is one source of unpredictable bytes in this workspace and it is behind a
/// port, which is what makes the question answerable at all: every value that could
/// become an identifier passes through one call, and this holds every reach of that
/// call to an entry saying what the bytes become and whether they outlive the run.
/// A crate only tests depend on is built into no release, so what it draws is not
/// held here.
///
/// A reach arriving without an entry is red. That is the whole mechanism — nothing
/// here can tell an identifier from a password by looking at it, and pretending
/// otherwise would be a guard that reads as stronger than it is.
#[test]
fn nothing_mints_a_value_this_installation_would_be_known_by() {
    let (port, call) = MINTED_BY;
    let crates = crates_that_ship();
    let reaching: BTreeSet<String> = shipped()
        .into_iter()
        .filter(|(file, _)| in_a_crate_that_ships(file, &crates))
        .filter(|(_, ships)| ships.contains(port) && ships.contains(call))
        .map(|(file, _)| file)
        .collect();
    assert!(
        !reaching.is_empty(),
        "nothing in this workspace takes bytes from the randomness port, which means this is \
         looking for the wrong call and would pass over anything that did"
    );
    let declared: BTreeSet<String> = MINTING.iter().map(|(file, _)| (*file).to_owned()).collect();
    assert_eq!(
        reaching, declared,
        "the shipped half of these takes unpredictable bytes and this list disagrees about \
         which may — say what the bytes become, and say it having checked that the value does \
         not identify the installation across requests"
    );
}

/// One adapter reaches the operating system's randomness, and nothing else does.
///
/// The port is only a seam while it is the only way through. A file taking bytes
/// from the platform directly would be outside the sweep above entirely, and the
/// failure would be silence.
#[test]
fn one_file_reaches_the_platform_for_randomness() {
    let (allowed, call) = OS_RANDOMNESS;
    let reaching: Vec<String> = shipped()
        .into_iter()
        .filter(|(_, ships)| ships.contains(call))
        .map(|(file, _)| file)
        .collect();
    assert_eq!(
        reaching,
        vec![allowed.to_owned()],
        "the platform's randomness is reached from somewhere other than the one adapter, or \
         from nowhere at all — either way the port below is no longer the only way through"
    );
}

/// Every reach of the randomness says what it makes.
#[test]
fn every_reach_of_the_randomness_says_what_it_makes() {
    let silent: Vec<&str> = MINTING
        .iter()
        .filter(|(_, becomes)| becomes.split_whitespace().count() < 8)
        .map(|(file, _)| *file)
        .collect();
    assert!(
        silent.is_empty(),
        "these mint a value and the list does not say what it is: {silent:?}"
    );
}
