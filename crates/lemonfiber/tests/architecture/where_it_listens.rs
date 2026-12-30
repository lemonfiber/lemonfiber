//! Where this product listens, and what could move it.
//!
//! The web surface answers this machine unless somebody asks otherwise, and asking
//! otherwise is refused without a password. Three things hold that, and only the
//! first is a line somebody could read and believe: every address beyond this
//! machine that the shipped half of this workspace names is one the policy names,
//! and is named in the one file that decides the tier; nothing else in that half
//! takes a socket at all; and the one thing an operator can type about it settles a
//! **tier** rather than an address. A guard over the first alone would restate the
//! function it was reading — the function looks the same whether or not a flag
//! somewhere else can override it.
//!
//! **Both families or neither.** The tier that answers this machine names an address
//! on IPv4 and one on IPv6, and so does the tier that answers a network. A policy
//! that named one family and not the other would be enforced on the one it named and
//! absent on the one it did not, which reads as enforced and is worse than nothing.
//!
//! **The corpus is what ships**, which is narrower than what is under a `src/` in
//! two ways. A file's own tests are cut off the bottom, and a module the compiler
//! only builds for tests is dropped whole — five modules here are declared that
//! way, to keep a fake beside the code it fakes. A test that binds a socket is a
//! test: it serves nobody, and holding the fake servers in this workspace to this
//! rule would put every one of them on an exception list and teach whoever reads it
//! that the list means nothing.
//!
//! **What is not covered**, since a guard that reads as wider than it is becomes a
//! reason not to look: an address arriving as a hostname resolved when the process
//! runs, and one assembled from parts rather than written down. Neither exists
//! here; both would be a change to the one function that makes the address, in the
//! one file this names.

use std::collections::BTreeSet;
use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use crate::source_tree::{crates_that_ship, in_a_crate_that_ships, shipped};

/// The calls that take an address from the operating system, and the call that
/// serves on what one of them gave.
///
/// Written as the call rather than as the type, so importing `TcpListener` to name
/// it in a signature is not read as listening on one.
const LISTENING: &[&str] = &[
    "TcpListener::bind",
    "TcpSocket::bind",
    "UdpSocket::bind",
    "UnixListener::bind",
    "axum::serve(",
    "serve_connection(",
];

/// The named address constant that is loopback.
const LOOPBACK: &str = "LOCALHOST";

/// What wrapping a socket in TLS would take, in the shapes it comes in.
///
/// Read from the manifest of the crate that takes the socket rather than from its
/// code, because a certificate turned on is a dependency first: the code that would
/// do it cannot be written until something is there to write it with, and a
/// dependency arriving is a line in a diff somebody has to add on purpose.
const TLS: &[&str] = &[
    "rustls",
    "native-tls",
    "tokio-native-tls",
    "openssl",
    "axum-server",
];

/// The two of those the surface serves encrypted with, when it is asked to.
const SERVES_TLS: &[&str] = &["rustls", "tokio-rustls"];

/// The files that may name them, and what each does with them.
///
/// One decides whether a run encrypts at all and holds the certificate it presents,
/// and one hands each connection to it. A third arriving is a second way to turn a
/// certificate on, which is the argument this list exists to make somebody have.
const ENCRYPTS: &[(&str, &str)] = &[
    (
        "crates/lemonfiber/src/ui/encrypted.rs",
        "whether a run encrypts, which only the flag asking for it turns on, and the \
         certificate it presents",
    ),
    (
        "crates/lemonfiber/src/ui/answering.rs",
        "handing each connection to that certificate before anything is read from it",
    ),
    (
        "crates/lemonfiber/src/ui/holding.rs",
        "carrying what the first hands over to the second",
    ),
];

/// The files that listen, and what each one serves.
///
/// Two entries, and the pair is the point: one file decides which addresses may be
/// taken and takes them, and one holds what was taken open. A third arriving here is
/// red until somebody writes down what it serves, and writing that down is the moment
/// anybody asks what address it took.
const LISTENS: &[(&str, &str)] = &[
    (
        "crates/lemonfiber-adapter-kit/src/lib.rs",
        "a plugin's adapter answering the core on the plugin's own network, in the adapter's \
         container and never in this binary, under the key the core wrote for that plugin",
    ),
    (
        "crates/lemonfiber/src/ui/reach.rs",
        "the web surface's sockets, and the policy that decides which addresses it may \
         ask for at all",
    ),
    (
        "crates/lemonfiber-adapters/src/docker/standing_in.rs",
        "the download client a curator registers while it is recorded, answered by this \
         binary on the one address the engine's containers reach this machine by, refusing \
         every query it was not given, for as long as that recording runs",
    ),
    (
        "crates/lemonfiber-pinned/src/fake.rs",
        "a TLS server on loopback presenting a certificate made for one test, built only into \
         tests and the test-support feature that crates reaching a pinned service test with, \
         never into anything released",
    ),
    (
        "crates/lemonfiber/src/listening.rs",
        "the two doors the stack's own containers reach the core at, on the one address the core \
         names for them — this machine's loopback, or the engine's gateway to it — always \
         encrypted, serving no page and no action and taking only the keys minted for them",
    ),
    (
        "crates/lemonfiber/src/passing.rs",
        "the pass service answering the stream guard, in its own container, at the one \
         address the core gives it on the network it shares with the guard alone",
    ),
    (
        "crates/lemonfiber/src/ui/answering.rs",
        "holding open what that policy handed over, which is the other half of the one \
         thing this product serves — each connection bounded in how long its headers may \
         take and in how many are held at once",
    ),
];

/// The one file allowed to name an address beyond this machine.
///
/// Named as a path rather than as a rule about paths, because the point is that
/// there is exactly one of it: an address written anywhere else is one nothing had to
/// argue for.
const DECIDES: &str = "crates/lemonfiber/src/ui/reach.rs";

/// The files that name addresses to refuse them, and why none of those is one this
/// product listens on or connects to.
///
/// The opposite of the policy below rather than an exception to it: every address and
/// range written here is one a call or a fetch is turned away from. A file arriving on
/// this list is somebody writing down that it only ever refuses, which is the claim a
/// reviewer checks.
const REFUSES: &[(&str, &str)] = &[
    (
        "crates/lemonfiber-outward/src/lib.rs",
        "reading an address a name or a source was written as, in every spelling, so it can \
         be classed before anything is asked",
    ),
    (
        "crates/lemonfiber-outward/src/classes.rs",
        "the ranges no call or fetch goes to — this machine, a network of its own, and the \
         ranges nothing out on the internet answers on",
    ),
];

/// The files that write out an address they read in something they were handed, and what
/// that is: none is one this product listens on, and none is written in the source.
const READS: &[(&str, &str)] = &[(
    "crates/lemonfiber-pinned/src/certificate.rs",
    "the address a pinned certificate is made out to, handed on as the name whoever trusts \
     that certificate checks it as",
)];

/// The files that name addresses the core assigns on the project's own networks, the
/// block each such address lies in, and why none of those is one this product listens
/// on or connects to.
///
/// Every address written here lies in a subnet of the generated project's own networks,
/// which the engine routes nowhere it would not route a network it drew itself, and
/// the fixed ones are what the core hands to another service as the proxy it trusts.
/// An address in a listed file outside its block, or one not written as four numbers,
/// is held to the policy like any other.
const ASSIGNS: &[(&str, (Ipv4Addr, u8), &str)] = &[
    (
        "crates/lemonfiber-core/src/topology.rs",
        (Ipv4Addr::new(10, 80, 96, 0), 24),
        "the subnets and the fixed addresses the guarded door and the proxy hold on the \
         networks of the door's asks, which the media server and the door are told to trust",
    ),
    (
        "crates/lemonfiber-core/src/topology/subnets.rs",
        (Ipv4Addr::new(10, 80, 0, 0), 16),
        "the range every network of the project is given its subnet from, so the engine \
         draws none from its own pools",
    ),
];

/// The files that name an address only to ask which way it would be routed, the block it
/// lies in, and what is asked. Nothing is sent there, and the block is one set aside for
/// documentation, which no host has.
const ROUTED: &[(&str, (Ipv4Addr, u8), &str)] = &[(
    "crates/lemonfiber-core/src/doctor/vpn/killswitch.rs",
    (Ipv4Addr::new(192, 0, 2, 0), 24),
    "the address the egress guard's own routes are asked about, to read which device its \
     traffic to the internet leaves by",
)];

/// The files that write the interface the generated project publishes the household
/// tier on while the operator has narrowed it to none, that address, and why.
///
/// The policy's tier written into the project rather than bound here: the engine
/// publishes on it, and the operator narrows it with `LAN_BIND`. An address arriving
/// here is a second interface the project publishes on, which is the moment to ask
/// what would then be reachable from where.
const PUBLISHES: &[(&str, &str, &str)] = &[(
    "crates/lemonfiber-core/src/project/entry.rs",
    "0.0.0.0",
    "every interface, which is the household tier the policy names, published by the \
     engine until LAN_BIND narrows it",
)];

/// The addresses beyond this machine that the policy names, and what each is for.
///
/// Two, and they are one decision written on both families. An entry arriving here
/// is somebody writing down that a new address may be listened on, which is the
/// moment to ask what would then be reachable from where.
const POLICY: &[(&str, &str)] = &[
    (
        "Ipv4Addr::UNSPECIFIED",
        "every interface, which is the household tier: opt-in, and refused unless a \
         password has been set",
    ),
    (
        "Ipv6Addr::UNSPECIFIED",
        "the same tier on the other family, because a policy that named one and not the \
         other would be absent on the one it did not name",
    ),
];

/// What the web surface can be asked for, and what each answer settles.
///
/// No address is on this list, and that is the whole of it. One of them settles how
/// far it may be reached, and what it settles is a **tier**: two words, whose
/// addresses are the policy's to name and whose network half is refused without a
/// password. There is still nothing to type that names an address, and the difference
/// is invisible in the function that builds one, which reads exactly the same either
/// way.
const ASKED: &[(&str, &str)] = &[
    (
        "lan",
        "how far it may be reached, which is a tier and not an address — what a tier \
         comes to is the policy's, and what the policy allows is refused without a \
         password",
    ),
    (
        "port",
        "which port on this machine, and nothing about which machine or which interface",
    ),
    (
        "no_browser",
        "whether a desktop is asked to open one, which settles nothing about the socket",
    ),
    (
        "assets",
        "the directory the app being served is read from, which is a path and not an address",
    ),
    (
        "largest_asset",
        "the largest file served from that directory, which is a size and not an address",
    ),
    (
        "set_password",
        "whether a password is asked for before it starts, which settles who may open it and \
         nothing about where it is opened from",
    ),
    (
        "transport",
        "whether what passes is encrypted, which settles nothing about which address it \
         passes on",
    ),
];

/// An address named in the workspace: what was written, where, and what it reaches.
#[derive(Debug)]
struct Named {
    /// The file it was written in.
    file: String,
    /// The line it was written on, counted from one.
    line: usize,
    /// The address as it was written.
    written: String,
    /// Whether it names somewhere only this machine can reach.
    loopback: bool,
    /// The address it names, where it is written whole.
    address: Option<IpAddr>,
}

/// The text inside double quotes on one line.
fn quoted(line: &str) -> impl Iterator<Item = &str> {
    line.split('"').skip(1).step_by(2)
}

/// The address a literal is, where it is one.
///
/// A literal that parses is an address whoever typed it meant. One that does not is
/// a sentence, a path or another program's configuration file, and reading those
/// would report the prose rather than the product.
fn parsed(said: &str) -> Option<(String, IpAddr)> {
    let trimmed = said.trim();
    let address = trimmed
        .parse::<IpAddr>()
        .ok()
        .or_else(|| trimmed.parse::<SocketAddr>().ok().map(|socket| socket.ip()))?;
    Some((trimmed.to_owned(), address))
}

/// The constants named on `Ipv4Addr` or `Ipv6Addr` on one line, written whole.
///
/// The type and the word after the colons, because which family an address belongs
/// to is half of what this file is about — a policy is not applied equally to two
/// families by a reader that cannot tell them apart. A method is taken as readily as
/// a constant, because an address built from four numbers in code that ships is the
/// same decision written less legibly.
fn constants(line: &str) -> impl Iterator<Item = String> + '_ {
    ["Ipv4Addr::", "Ipv6Addr::"]
        .into_iter()
        .flat_map(move |marker| line.match_indices(marker).zip(std::iter::repeat(marker)))
        .filter_map(|((at, _), marker)| Some((marker, line.get(at + marker.len()..)?)))
        .map(|(marker, rest)| {
            let named: String = rest
                .chars()
                .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
                .collect();
            format!("{marker}{named}")
        })
}

/// The address `Ipv4Addr::new` builds on one line, where its four parts are numbers.
fn built(line: &str) -> Option<IpAddr> {
    let (_, rest) = line.split_once("Ipv4Addr::new(")?;
    let (parts, _) = rest.split_once(')')?;
    let octets: Vec<u8> = parts
        .split(',')
        .map(|part| part.trim().parse().ok())
        .collect::<Option<_>>()?;
    let octets: [u8; 4] = octets.try_into().ok()?;
    Some(IpAddr::V4(Ipv4Addr::from(octets)))
}

/// Whether an address lies in a block.
fn within(address: Option<IpAddr>, (base, length): (Ipv4Addr, u8)) -> bool {
    let Some(IpAddr::V4(address)) = address else {
        return false;
    };
    let mask = u32::MAX.checked_shl(32 - u32::from(length)).unwrap_or(0);
    u32::from(address) & mask == u32::from(base) & mask
}

/// The addresses written on one line, each with whether it is loopback and what it
/// names where it is written whole.
fn addresses_on(line: &str) -> Vec<(String, bool, Option<IpAddr>)> {
    let mut found: Vec<(String, bool, Option<IpAddr>)> = constants(line)
        .map(|named| {
            let loopback = named.ends_with(LOOPBACK);
            let address = (named == "Ipv4Addr::new").then(|| built(line)).flatten();
            (named, loopback, address)
        })
        .collect();
    found.extend(
        quoted(line)
            .filter_map(parsed)
            .map(|(written, address)| (written, address.is_loopback(), Some(address))),
    );
    found
}

/// Every address the shipped half of this workspace names.
///
/// Only in the crates a release is built from: a fixture names whatever address a test
/// needs a name to stand for, and nothing it names is anything a release could bind.
fn named() -> Vec<Named> {
    let crates = crates_that_ship();
    let mut found = Vec::new();
    for (file, ships) in shipped()
        .into_iter()
        .filter(|(file, _)| in_a_crate_that_ships(file, &crates))
    {
        for (number, line) in ships.lines().enumerate() {
            found.extend(
                addresses_on(line)
                    .into_iter()
                    .map(|(written, loopback, address)| Named {
                        file: file.clone(),
                        line: number + 1,
                        written,
                        loopback,
                        address,
                    }),
            );
        }
    }
    found
}

/// The fields one struct declares.
///
/// Read from the text rather than from the type, because what is being checked is
/// the surface an operator types at. A field here is a flag, and a flag naming an
/// address is the defect this exists for.
fn fields_of<'a>(text: &'a str, name: &str) -> BTreeSet<&'a str> {
    let opening = format!("pub struct {name} {{");
    text.lines()
        .skip_while(|line| !line.starts_with(opening.as_str()))
        .skip(1)
        .take_while(|line| *line != "}")
        .filter_map(|line| line.trim_start().strip_prefix("pub "))
        .filter_map(|field| field.split(':').next())
        .collect()
}

/// Nothing that ships takes a socket without being written down.
///
/// The address a listener is given is checked below, and that check is worth
/// nothing on its own: it reads the files this workspace has today. This is the
/// half that survives a file being added — a new listener anywhere is red before
/// anybody has to notice it in review.
#[test]
fn nothing_that_ships_listens_without_being_written_down() {
    let declared: BTreeSet<String> = LISTENS.iter().map(|(file, _)| (*file).to_owned()).collect();
    let listening: BTreeSet<String> = shipped()
        .into_iter()
        .filter(|(_, ships)| LISTENING.iter().any(|call| ships.contains(call)))
        .map(|(file, _)| file)
        .collect();
    assert!(
        !listening.is_empty(),
        "nothing in this workspace listens, which means this is looking for the wrong call"
    );
    assert_eq!(
        listening, declared,
        "the shipped half of these files takes a socket and this list disagrees about which \
         may — add the file with what it serves, or serve it from the surface that already \
         listens"
    );
}

/// Every address beyond this machine is one the policy names, in the file that
/// decides the tier.
///
/// Loopback needs nothing written down: it names this machine, and no arrangement of
/// this machine's own addresses puts anything on a network. Everything else does,
/// and it has to be here — an address written somewhere else is one nothing had to
/// argue for, and the argument is the only thing standing between the most
/// privileged surface in the product and a network nobody chose.
///
/// Read from the words rather than from what a run binds, because a run binds the
/// address it was given and this is about the addresses that exist to be given.
#[test]
fn every_address_beyond_this_machine_is_one_the_policy_names() {
    let found = named();
    assert!(
        found
            .iter()
            .any(|address| address.file.ends_with("/ui/reach.rs")),
        "the sweep found no address in the file that decides the tier, so it is reading the \
         wrong thing: {found:?}"
    );
    let listed: Vec<&str> = REFUSES
        .iter()
        .chain(READS)
        .map(|(file, _)| *file)
        .chain(ASSIGNS.iter().chain(ROUTED).map(|(file, _, _)| *file))
        .chain(PUBLISHES.iter().map(|(file, _, _)| *file))
        .filter(|file| !found.iter().any(|address| address.file == *file))
        .collect();
    assert!(
        listed.is_empty(),
        "these are listed as naming addresses and name none: {listed:?}"
    );
    let declared: BTreeSet<&str> = POLICY.iter().map(|(named, _)| *named).collect();
    let unnamed: Vec<String> = found
        .iter()
        .filter(|address| !address.loopback)
        .filter(|address| {
            !REFUSES
                .iter()
                .chain(READS)
                .any(|(file, _)| *file == address.file)
        })
        .filter(|address| {
            !ASSIGNS
                .iter()
                .chain(ROUTED)
                .any(|(file, block, _)| *file == address.file && within(address.address, *block))
        })
        .filter(|address| {
            !PUBLISHES
                .iter()
                .any(|(file, written, _)| *file == address.file && *written == address.written)
        })
        .filter(|address| !declared.contains(address.written.as_str()) || address.file != DECIDES)
        .map(|address| {
            let named = address
                .address
                .map_or_else(|| address.written.clone(), |built| built.to_string());
            format!("{}:{}: `{named}`", address.file, address.line)
        })
        .collect();
    assert!(
        unnamed.is_empty(),
        "these name somewhere other than this machine, and either the policy does not name \
         them or they are written outside {DECIDES}: {unnamed:?}"
    );
}

/// The policy names each tier on both families.
///
/// The failure this exists for is not an address that should not be there; it is one
/// that should and is not. A tier named on IPv4 alone is a rule enforced on IPv4
/// alone, which reads as enforced everywhere — and the operator who checks their
/// firewall against it is checking the half that was written down.
#[test]
fn the_policy_names_each_tier_on_both_families() {
    let deciding: Vec<String> = named()
        .into_iter()
        .filter(|address| address.file == DECIDES)
        .map(|address| address.written)
        .collect();
    assert!(
        !deciding.is_empty(),
        "nothing in {DECIDES} names an address, so this is reading the wrong file"
    );
    for tier in ["LOCALHOST", "UNSPECIFIED"] {
        for family in ["Ipv4Addr::", "Ipv6Addr::"] {
            let wanted = format!("{family}{tier}");
            assert!(
                deciding.contains(&wanted),
                "the policy does not name `{wanted}`, so the tier it belongs to is applied to \
                 one family and not the other: {deciding:?}"
            );
        }
    }
}

/// The web surface can be asked for nothing that names an address.
///
/// The other half of the same property, and the half a reader cannot see: an address
/// built from a constant the policy names is still an address an operator could move
/// if a flag reached it. Held as the whole set rather than as a search for
/// address-sounding words, because the next flag will be called whatever it is
/// called, and a list of words to refuse would have to have guessed it.
///
/// One of them does move where it listens, and what it moves is a **tier** — the two
/// words the policy has addresses for, one of which is refused without a password.
/// So this holds the shape of the answer as well as the set of questions: the field
/// the flag fills is typed as that word and not as an address, which is the
/// difference between choosing between two arrangements somebody argued for and
/// naming one nobody did.
#[test]
fn the_web_surface_can_be_asked_for_nothing_that_names_an_address() {
    let declared: BTreeSet<&str> = ASKED.iter().map(|(flag, _)| *flag).collect();
    let shipped = shipped();
    // Found by the type's own name rather than at a path. The declaration moved out
    // of `cli.rs` into a module beside it the day the file reached its length cap,
    // and a guard reading a path reads whatever that path holds afterwards — here,
    // no fields at all, which is a red for the wrong reason and would have been a
    // green for the wrong reason had the assertion been an `is_empty`.
    let declaring: Vec<&String> = shipped
        .iter()
        .filter(|(_, ships)| ships.contains("pub struct RawUi {"))
        .map(|(path, _)| path)
        .collect();
    assert_eq!(
        declaring.len(),
        1,
        "the flags the surface takes are declared in {} files, so this reads one of \
         them and says nothing about the rest: {declaring:?}",
        declaring.len()
    );
    let parsing = declaring
        .first()
        .and_then(|path| shipped.get(*path))
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        fields_of(&parsing, "RawUi"),
        declared,
        "the web surface takes flags this list does not name — say what each settles, and \
         say it having checked that none of them settles the address"
    );
    let Some(serving) = shipped.get("crates/lemonfiber/src/ui.rs").cloned() else {
        unreachable!("the surface this command starts lives in the tree this crawl reads")
    };
    let reach: Vec<&str> = serving
        .lines()
        .map(str::trim)
        .filter_map(|line| line.strip_prefix("pub reach: "))
        .collect();
    assert_eq!(
        reach,
        vec!["Reach,"],
        "what the reach flag fills is not the policy's own word, so something an operator \
         types may be carrying an address"
    );
}

/// A certificate of its own is served only where somebody asked for one.
///
/// A certificate this program made for itself is one a browser warns about, and an
/// operator who learns to click past that warning has been taught something that costs
/// them far more than plain text on a network they trust — so it is never the default.
/// A paired phone is the reader it exists for: it pins the certificate from pairing
/// material instead of asking anybody. Three things hold the default, and each is a
/// line somebody would have to argue away: the one flag that asks for it takes no
/// default and names no value; the only TLS the crate that serves carries is the one
/// library it serves with, and the API crate carries none; and the only files that
/// name it are the ones written down above.
#[test]
fn a_certificate_of_its_own_is_served_only_where_asked_for() {
    // `lemonfiber-core` is deliberately not read: it carries a TLS library for the
    // Usenet client, which is a connection this product *makes*, and it makes the
    // certificate this crate serves — which is not the same as serving it.
    let manifest = |path: &str| -> Option<String> {
        let text = fs::read_to_string(path).ok()?;
        // The declarations, not the prose about them: a manifest explains why several
        // of its dependencies are the ones they are.
        let declared: String = text
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect::<Vec<&str>>()
            .join("\n");
        declared.contains("[dependencies]").then_some(declared)
    };
    let carried = |declared: &str| -> BTreeSet<String> {
        declared
            .lines()
            .filter_map(|line| line.split_once(" = ").map(|(name, _)| name.trim()))
            .filter(|name| TLS.iter().any(|tls| name.contains(tls)))
            .map(str::to_owned)
            .collect()
    };
    let serving = manifest("Cargo.toml");
    let api = manifest("../lemonfiber-api/Cargo.toml");
    assert!(
        serving.is_some() && api.is_some(),
        "a manifest that serves could not be read, so this checks less than it says"
    );
    assert_eq!(
        carried(&serving.unwrap_or_default()),
        SERVES_TLS
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<BTreeSet<String>>(),
        "the crate that serves carries TLS beyond the one library it serves with"
    );
    assert_eq!(
        carried(&api.unwrap_or_default()),
        BTreeSet::<String>::new(),
        "the API crate carries what it would take to put a certificate in front of this"
    );

    let shipped = shipped();
    let naming: BTreeSet<&str> = shipped
        .iter()
        .filter(|(path, ships)| {
            path.starts_with("crates/lemonfiber/src/") && ships.contains("rustls")
        })
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!(
        naming,
        ENCRYPTS
            .iter()
            .map(|(path, _)| *path)
            .collect::<BTreeSet<&str>>(),
        "a certificate can be reached for somewhere this list does not name"
    );
    assert!(
        ENCRYPTS.iter().all(|(_, why)| !why.trim().is_empty()),
        "every file that encrypts says what it does with it"
    );

    let flag: Vec<&str> = shipped
        .values()
        .filter(|ships| ships.contains("pub struct RawUi {"))
        .flat_map(|ships| {
            let lines: Vec<&str> = ships.lines().map(str::trim).collect();
            lines
                .windows(2)
                .filter(|pair| pair.get(1) == Some(&"pub tls: bool,"))
                .filter_map(|pair| pair.first().copied())
                .collect::<Vec<&str>>()
        })
        .collect();
    assert_eq!(
        flag,
        vec![r#"#[arg(long, requires = "port")]"#],
        "the flag that turns a certificate on is not the bare switch that is off unless \
         somebody types it"
    );
}

/// Every declared entry says why it is one.
///
/// A list whose entries may be blank is a list of names, and a name explains
/// nothing to whoever reads it next. A reason is a sentence somebody can disagree
/// with.
#[test]
fn every_declared_entry_says_what_it_is_for() {
    let silent: Vec<&str> = LISTENS
        .iter()
        .chain(ASKED.iter())
        .filter(|(_, reason)| reason.split_whitespace().count() < 4)
        .map(|(named, _)| *named)
        .collect();
    assert!(
        silent.is_empty(),
        "these are written down as allowed and the list does not say what for: {silent:?}"
    );
}
