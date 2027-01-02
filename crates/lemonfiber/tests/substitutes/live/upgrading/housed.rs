//! A stack the last release runs behind its egress guard, with a service in the guard's network
//! that was made for this proof: none the release ships keeps files in a volume nobody named
//! there. It stands for one an operator added in their overlay, keeps a book in such a volume,
//! and is given another image, which makes no volume there, together with this build. Its files
//! cannot be copied, since a link stands in the place of the copy.
//!
//! The guard then keeps its container and says so with what to do, and the rest moves on. Once
//! that service is stopped the guard gets its change, each later start names the service and
//! goes on without it, and once the link is gone its files come along.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use super::super::core::{Core, Ran};
use super::super::guarding::{Peer, TOOLS, docker};
use super::super::unnamed::{DIGEST, IMAGE};
use super::super::{TORRENT, container, started_by, step, waited};
use super::{at, containers, listed, settled, stack_of};

/// The variable that has the upgrade run with a client in the guard's network.
pub const HOUSED: &str = "UPGRADE_HOUSED";

/// The forms the stack runs: the one with the guard, and the one with the request gate, without
/// which the release's seed is not whole.
const FORMS: [&str; 2] = ["auto", "library"];

/// The start of the stack in them.
const UP: [&str; 3] = ["up", FORMS[0], FORMS[1]];

/// The guard.
const GUARD: &str = "gluetun";

/// The service made for this proof.
const READER: &str = "reader";

/// Where the image it runs first declares a volume.
const KEPT_AT: &str = "/var/lib/registry";

/// What it keeps there.
const BOOK: &str = "a book";

/// How long every container may take to run and be healthy, the tunnel among them.
const SETTLES_WITHIN: Duration = Duration::from_secs(10 * 60);

/// The operator's overlay: the service in the guard's network, on `profile`, running `image`.
fn overlay(profile: &str, image: &str) -> String {
    format!(
        "services:\n  {READER}:\n    image: {image}\n    entrypoint: [sleep, \"86400\"]\n    \
         init: true\n    network_mode: \"service:{GUARD}\"\n    profiles: [{profile}]\n"
    )
}

/// The profile the project beneath `root` has the guard on.
fn profile_of_the_guard(root: &Path) -> Option<String> {
    let written = stack_of(root).join(lemonfiber_core::project::FILE);
    let text = std::fs::read_to_string(written).ok()?;
    let read: Value = serde_norway::from_str(&text).ok()?;
    let profile = read.pointer(&format!("/services/{GUARD}/profiles/0"))?;
    profile.as_str().map(str::to_owned)
}

/// The id of each service's container.
fn ids(held: &BTreeMap<String, Value>) -> BTreeMap<String, String> {
    held.iter()
        .map(|(service, one)| (service.clone(), at(one, "/Id").to_owned()))
        .collect()
}

/// Every container of the stack once each but `off` runs and is healthy.
///
/// # Panics
///
/// Where one does not in time.
fn standing(what: &str, off: &[&str]) -> BTreeMap<String, Value> {
    let mut held = BTreeMap::new();
    let came_up = waited(SETTLES_WITHIN, || {
        held = containers().unwrap_or_default();
        let mut waited_for = held.iter().filter(|(one, _)| !off.contains(&one.as_str()));
        !held.is_empty() && waited_for.all(|(_, one)| settled(one))
    });
    let states: Vec<_> = held
        .iter()
        .map(|(service, one)| (service, at(one, "/State/Status")))
        .collect();
    assert!(came_up, "after {what}: {states:?}");
    held
}

/// Each service `ran` left out, with whether it keeps what it had and what it waits for.
fn left(ran: &Ran) -> BTreeMap<String, (bool, String)> {
    listed(ran, "/data/carried_over/left_out")
        .map(|one| {
            let kept = one.get("runs_on") == Some(&Value::Bool(true));
            let kind = at(one, "/wants/kind").to_owned();
            (at(one, "/service").to_owned(), (kept, kind))
        })
        .collect()
}

/// Each service `status` of `core` names as left out.
fn named_later(core: &Core) -> BTreeSet<String> {
    listed(&core.run(&["status"], ""), "/data/left_out")
        .map(|one| at(one, "/service").to_owned())
        .collect()
}

/// The volume at [`KEPT_AT`] of the service's container, where it has one.
fn volume() -> Option<String> {
    let format = "{{range .Mounts}}{{if eq .Type \"volume\"}}{{.Name}}{{end}}{{end}}";
    let named = docker(&["inspect", "--format", format, &container(READER)]).ok()?;
    (named.len() == 64).then_some(named)
}

/// What the book in `volume` says, only read.
fn book_in(volume: &str) -> Result<String, String> {
    let mounted = format!("{volume}:/held:ro");
    docker(&[
        "run",
        "--rm",
        "--volume",
        &mounted,
        TOOLS,
        "cat",
        "/held/book",
    ])
}

/// The stack the lemonfiber at `release` runs beneath `root`, its guard's tunnel led to `peer`.
fn guarded(release: &Path, root: &Path, peer: &Peer) -> Option<Core> {
    let released = Core::of(release, root);
    let released = started_by(released, root, (&FORMS, &[], false), TORRENT.protocol, &[])?;
    step(
        &released.run(
            &[
                "config",
                "set",
                lemonfiber_core::config::VPN_KEY,
                "on",
                "--confirm",
            ],
            "",
        ),
        "the VPN on",
    );
    let (host, port) = peer.endpoint.split_once(':').unwrap_or_default();
    let answers = [
        format!("{GUARD}:provider=custom"),
        format!("{GUARD}:addresses={}/32", Peer::GUARD),
        format!("{GUARD}:endpoint-ip={host}"),
        format!("{GUARD}:endpoint-port={port}"),
        format!("{GUARD}:endpoint-key={}", peer.key),
    ];
    step(&released.approved_installs(&UP), "up with a guard");
    let mut set = vec!["settings", "set"];
    set.extend(answers.iter().map(String::as_str));
    step(&released.agreed(&set), "the guard's settings");
    let key = format!("{GUARD}:wireguard-key");
    step(
        &released.withholding(
            &["settings", "secret", &key],
            &format!("{}\n", peer.minted),
            &[peer.minted.as_str()],
        ),
        "the guard's key",
    );
    step(&released.approved_installs(&UP), "up behind the guard");
    Some(released)
}

/// The containers the release ran with the service in the guard's network, and the volume it
/// keeps its book in.
struct Before {
    ids: BTreeMap<String, String>,
    kept: String,
}

/// Have `released` run the service, laid at `laid` on `profile`, and put a book in its volume.
///
/// # Panics
///
/// Where it does not run, or has no volume the engine named.
fn housed(released: &Core, (laid, profile): (&Path, &str)) -> Before {
    let first = overlay(profile, &format!("{IMAGE}@{DIGEST}"));
    assert!(std::fs::write(laid, first).is_ok());
    step(&released.approved_installs(&UP), "up with the reader");
    let ids = ids(&standing("the release's start", &[]));
    let kept = volume();
    assert!(kept.is_some(), "the reader has no volume the engine named");
    let wrote = format!("printf '{BOOK}' > {KEPT_AT}/book");
    let wrote = docker(&["exec", &container(READER), "sh", "-c", &wrote]);
    assert!(wrote.is_ok(), "{wrote:?}");
    Before {
        ids,
        kept: kept.unwrap_or_default(),
    }
}

/// Hold the first start of `core`, this build, to leaving the guard and the service with their
/// containers of `before` and to moving the rest on.
///
/// # Panics
///
/// Where it does not.
fn waits(core: &Core, before: &Before) {
    let up = core.approved_installs(&UP);
    let shown = core.shown(&["status"]);
    println!("As it is shown:\n{shown}");
    assert!(!up.succeeded, "it left services out:\n{}", up.printed);
    let said = left(&up);
    let expected = [(READER, "files"), (GUARD, "within")];
    for (service, kind) in expected {
        let wants = Some(&(true, kind.to_owned()));
        assert_eq!(said.get(service), wants, "{service}: {said:?}");
    }
    assert!(
        shown.contains(&format!("down --service {READER}")),
        "{shown}"
    );
    let after = ids(&standing("this build's start", &[]));
    for one in [GUARD, READER] {
        assert_eq!(after.get(one), before.ids.get(one), "{one}");
    }
    let mut others = after.iter();
    assert!(
        others.any(|(one, id)| before.ids.get(one) != Some(id)),
        "the rest did not move on: {after:?}"
    );
    assert_eq!(book_in(&before.kept).as_deref(), Ok(BOOK));
    let named = named_later(core);
    assert!(named.contains(GUARD) && named.contains(READER), "{named:?}");
}

/// Stop the service, and hold two starts of `core` after it to giving the guard its change, to
/// leaving the service as it is and to naming it.
///
/// # Panics
///
/// Where one does not.
fn goes_on_without_it(core: &Core, before: &Before) {
    let stopped = core.run(&["down", "--service", READER], "");
    step(&stopped, "the reader stopped");
    for turn in ["the start after it was stopped", "a later start"] {
        let said = left(&core.approved_installs(&UP));
        let only = BTreeMap::from([(READER.to_owned(), (false, "files".to_owned()))]);
        assert_eq!(said, only, "{turn}");
        let now = standing(turn, &[READER]);
        let status = now.get(READER).map(|one| at(one, "/State/Status"));
        assert_eq!(status, Some("exited"), "{turn}");
        let now = ids(&now);
        assert_ne!(now.get(GUARD), before.ids.get(GUARD), "{turn}: the guard");
        assert_eq!(now.get(READER), before.ids.get(READER), "{turn}");
        let named = BTreeSet::from([READER.to_owned()]);
        assert_eq!(named_later(core), named, "{turn}");
    }
    assert_eq!(book_in(&before.kept).as_deref(), Ok(BOOK));
}

/// Hold a start of `core` to copying the service's book, nothing standing in the way any more.
///
/// # Panics
///
/// Where it does not, or anything still waits.
fn comes_along(core: &Core, before: &Before) {
    let up = core.approved_installs(&UP);
    step(&up, "the start once the copy can be made");
    let to = listed(&up, "/data/carried_over/carried")
        .find(|one| at(one, "/volume") == before.kept)
        .map(|one| at(one, "/to").to_owned());
    let copied = std::fs::read_to_string(Path::new(&to.unwrap_or_default()).join("book"));
    assert_eq!(copied.ok().as_deref(), Some(BOOK));
    standing("the last start", &[]);
    assert_eq!(book_in(&before.kept).as_deref(), Ok(BOOK), "the volume");
    assert!(named_later(core).is_empty(), "nothing waits any more");
}

/// The upgrade of a stack the lemonfiber at `release` sets up beneath `root` with such a service.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(release: &Path, root: &Path) {
    println!("{READER} was made for this proof: no service the release ships keeps files so.");
    let peer = Peer::started();
    assert!(peer.is_ok(), "the peer: {:?}", peer.as_ref().err());
    let Ok(peer) = peer else {
        return;
    };
    let Some(released) = guarded(release, root, &peer) else {
        return;
    };
    let profile = profile_of_the_guard(root);
    assert!(profile.is_some(), "the guard is on no profile");
    let profile = profile.unwrap_or_default();

    let core = Core::beneath(root);
    let laid = lemonfiber_core::overlay::at(&core.paths().env_file());
    let before = housed(&released, (&laid, &profile));

    assert!(std::fs::write(&laid, overlay(&profile, TOOLS)).is_ok());
    let mounts = stack_of(root).join("mounts");
    let tree = mounts.join(READER);
    assert!(std::fs::create_dir_all(&mounts).is_ok());
    assert!(lemonfiber_platform::fs::link_directory(root, &tree).is_ok());
    waits(&core, &before);
    goes_on_without_it(&core, &before);
    assert!(std::fs::remove_file(&tree).is_ok());
    comes_along(&core, &before);
}
