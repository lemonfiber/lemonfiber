//! A media server standing in, proved through what it serves: the library the seed
//! furnished it holds a title written there once the walkthrough has it look again, and,
//! where it holds the household's members too, a member invited into it holds that title, and
//! one invited once the household moved back signs in at the server it moved back to, each with
//! a one-time code first and then with a password of their own.
//! One serving nothing watched runs beside the one chosen, holds a title of its own and is
//! refused in its place. One claimed against an account outside the house is installed and left unclaimed, and
//! read as held by nobody.

use std::path::Path;
use std::time::Duration;

use lemonfiber_contract::capabilities::media::serve;
use lemonfiber_contract::capabilities::owner::claim;
use lemonfiber_core::ports::media::TitleKind;
use lemonfiber_core::ports::service::Library as _;
use lemonfiber_error::codes::config::PART_UNCLAIMED;
use lemonfiber_error::codes::wire::MEDIA_UNSERVED;

use super::core::{strings_under, Core};
use super::{
    fixture, providing, started, step, undone, waited_every, Substitution, IDENTIFIES, LOOKING,
    MEMBER,
};
use crate::SERVES;

/// What setup is told to fetch over: nothing, which makes it a stack serving a library
/// alone.
const NOTHING_FETCHED: &str = "none";

/// The state a wiring that did not come to what it should is in.
const FAILED: &str = "failed";

/// How long a title written into a library may take to be held.
const HELD_WITHIN: Duration = Duration::from_secs(5 * 60);

/// Whoever is invited once the household moved back.
const LATER: &str = "later";

/// Why the household moves back, as the choice records it.
const BACK: &str = "the substitutes arm proves the way back";

/// The media servers of the bundle that serve nothing watched.
const SHELVES: [&str; 3] = ["navidrome", "audiobookshelf", "calibre-web-automated"];

/// Whether the container of `service` runs.
fn runs(service: &str) -> bool {
    std::process::Command::new("docker")
        .args(["inspect", "--format", "{{.State.Running}}"])
        .arg(super::container(service))
        .output()
        .is_ok_and(|output| String::from_utf8_lossy(&output.stdout).trim() == "true")
}

/// Whether what `core` reads as held, for `whom`, names the fixture.
fn holds(core: &Core, whom: &[&str]) -> bool {
    let mut asked = vec!["held"];
    asked.extend(whom);
    strings_under(&core.run(&asked, "").said, "title")
        .iter()
        .any(|title| title == fixture::TITLE)
}

/// Run `substitution`, a media server, live through a stack this build sets up beneath
/// `root` with `forms`, serving `media`, the household signing in through it too where it is
/// an identity source, with no choice of its own.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &Path, media: &str, forms: &[&str], substitution: &Substitution) {
    let identifies = providing(&substitution.plugin, IDENTIFIES);
    let Some(core) = started(
        root,
        forms,
        NOTHING_FETCHED,
        std::slice::from_ref(substitution),
    ) else {
        return;
    };
    if let Some(service) = &identifies {
        let signed_in = super::door::settled(&core.run(&["wiring"], ""), None, IDENTIFIES);
        assert_eq!(
            signed_in.as_ref(),
            Some(service),
            "the household does not sign in through {}",
            substitution.plugin
        );
    }

    for shelf in SHELVES {
        assert!(
            runs(shelf),
            "{shelf} does not run beside {}",
            substitution.plugin
        );
    }
    let library = super::library(root, media);
    assert!(
        library.is_dir(),
        "the seed furnished no library for {media} at {}",
        library.display()
    );
    let written = fixture::written(&library, media);
    assert!(written.is_ok(), "{written:?}");
    assert!(
        waited_every(HELD_WITHIN, LOOKING, || {
            let _ = core.run(&["walkthrough", fixture::TITLE], "");
            holds(&core, &["--defaults"])
        }),
        "{} never held {written:?}",
        substitution.plugin
    );

    if identifies.is_some() {
        let invited = core.run(&["invite", MEMBER, "--code"], "");
        step(&invited, "invite");
        assert!(
            waited_every(HELD_WITHIN, LOOKING, || holds(&core, &["--member", MEMBER])),
            "{MEMBER} never held {written:?} in {}",
            substitution.plugin
        );
        let trees = super::trees(std::slice::from_ref(substitution));
        if let Some(behind) = super::door::Behind::of(&core, forms, &trees) {
            behind.enters_once(&core, MEMBER, &invited);
            let link = super::invited::link(&invited);
            behind.signs_in(&core, (MEMBER, &link), Some(fixture::TITLE));
        }
        moved_back(&core, forms, &substitution.stands_in_for);
    }

    undone(&core);
}

/// The household moved back to `server`, a media server the bundle holds, and somebody invited
/// there choosing a password on the page and signing in with it.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
fn moved_back(core: &Core, forms: &[&str], server: &str) {
    let (media, accounts) = (providing(server, SERVES), providing(server, IDENTIFIES));
    assert!(media.is_some() && accounts.is_some(), "{server}");
    let media = media.unwrap_or_default();
    step(
        &core.agreed(&["wiring", "fill", SERVES, &media, "--reason", BACK]),
        "the way back",
    );
    step(&core.run(&["seed"], ""), "seed after the way back");
    assert_eq!(
        super::door::settled(&core.run(&["wiring"], ""), None, IDENTIFIES),
        accounts,
        "the household does not sign in through {server} again"
    );

    let invited = core.run(&["invite", LATER, "--code"], "");
    step(&invited, "invite after the way back");
    let behind = super::door::Behind::of(core, forms, &[]);
    assert!(behind.is_some(), "nothing guards {server}");
    if let Some(behind) = behind {
        behind.enters_once(core, LATER, &invited);
        let link = super::invited::link(&invited);
        behind.signs_in(core, (LATER, &link), None);
    }
}

/// Run `substitution`, a media server that serves nothing watched, live through a stack this
/// build sets up beneath `root` with `forms`, serving `media`: it runs beside the one that
/// fills the capability, holds a title written into its library, and is refused in the place
/// of the other, which goes on running.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn beside(root: &Path, media: &str, forms: &[&str], substitution: &Substitution) {
    let Some(core) = started(root, forms, NOTHING_FETCHED, &[]) else {
        return;
    };
    let (plugin, other) = (&substitution.plugin, &substitution.stands_in_for);
    step(&core.agreed(&["plugin", "prove", plugin]), "conformance");

    let written = fixture::written(&super::library(root, media), media);
    assert!(written.is_ok(), "{written:?}");
    let server = super::solving::spoken(&core, plugin, &substitution.capability);
    assert!(server.is_ok(), "{:?}", server.as_ref().err());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    assert!(runtime.is_ok(), "{:?}", runtime.as_ref().err());
    let (Ok(server), Ok(runtime)) = (server.map(serve::Adapter), runtime) else {
        return;
    };
    let kinds = TitleKind::declared(&[media.to_owned()]);
    assert!(
        waited_every(HELD_WITHIN, LOOKING, || runtime.block_on(async {
            let _ = server.rescan().await;
            for kind in &kinds {
                if server
                    .has_item(*kind, fixture::TITLE)
                    .await
                    .unwrap_or(false)
                {
                    return true;
                }
            }
            false
        })),
        "{plugin} never held {written:?}"
    );

    let service = super::providing(plugin, &substitution.capability);
    assert!(service.is_some(), "{substitution:?}");
    let Some(service) = service else {
        return;
    };
    let refused = core.run(&["wiring", "fill", &substitution.capability, &service], "");
    assert!(
        !refused.succeeded && refused.printed.contains(&format!("\"{MEDIA_UNSERVED}\"")),
        "{plugin} was not refused in the place of {other}:\n{}",
        refused.printed
    );
    for one in [plugin, other] {
        assert!(runs(one), "{one} does not run");
    }
}

/// What `doctor` summarises a part nobody holds as, for the part called `name`.
fn held_by_nobody(name: &str) -> String {
    format!("Nobody holds {name}")
}

/// The name of the part the plugin `tree` holds claims over `owner.claim`: the upstream its
/// speaker fronts, or the speaker itself.
///
/// # Errors
///
/// Where its manifest does not read, or no service of it speaks `owner.claim`.
fn claimed_part(tree: &Path) -> Result<String, String> {
    let at = tree.join("plugin.toml");
    let written = std::fs::read_to_string(&at).map_err(|why| format!("{}: {why}", at.display()))?;
    let manifest: toml::Value =
        toml::from_str(&written).map_err(|why| format!("{}: {why}", at.display()))?;
    let services = manifest
        .get("service")
        .and_then(toml::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let spoken = lemonfiber_contract::spoken(claim::CAPABILITY, claim::MAJOR);
    let speaker = services
        .iter()
        .find(|one| {
            one.get("speaks")
                .and_then(toml::Value::as_array)
                .is_some_and(|speaks| speaks.iter().any(|one| one.as_str() == Some(&spoken)))
        })
        .ok_or_else(|| format!("no service of {} speaks {spoken}", at.display()))?;
    let part = speaker
        .get("fronts")
        .and_then(toml::Value::as_str)
        .and_then(|fronted| {
            services
                .iter()
                .find(|one| one.get("id").and_then(toml::Value::as_str) == Some(fronted))
        })
        .unwrap_or(speaker);
    part.get("name")
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("the part {} claims is not named", at.display()))
}

/// Every document of `said`: each one a run printed, or the one it printed.
fn documents(said: &serde_json::Value) -> Vec<&serde_json::Value> {
    match said {
        serde_json::Value::Array(each) => each.iter().collect(),
        one => vec![one],
    }
}

/// Install the media server the plugin checked out at `tree` holds, whose upstream is
/// claimed against an account outside the house, into a stack this build sets up beneath
/// `root` with `forms`, read it as held by nobody, then seed it with no claim code given,
/// which stops it again and says its claim failed.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn unclaimed(root: &Path, forms: &[&str], tree: &Path) {
    let name = claimed_part(tree);
    assert!(name.is_ok(), "{name:?}");
    let Ok(name) = name else {
        return;
    };
    let Some(core) = started(root, forms, NOTHING_FETCHED, &[]) else {
        return;
    };
    step(
        &core.approved(&["plugin", "install", &tree.to_string_lossy()]),
        "install",
    );
    let read = core.run(&["doctor"], "");
    let nobody = documents(&read.said)
        .into_iter()
        .filter_map(|one| {
            one.pointer("/data/findings")
                .and_then(serde_json::Value::as_array)
        })
        .flatten()
        .any(|finding| {
            finding
                .pointer("/verdict/code")
                .and_then(serde_json::Value::as_str)
                == Some(PART_UNCLAIMED.as_str())
                && finding
                    .pointer("/verdict/summary")
                    .and_then(serde_json::Value::as_str)
                    == Some(held_by_nobody(&name).as_str())
        });
    assert!(
        nobody,
        "doctor does not read {name} as held by nobody:\n{}",
        read.printed
    );
    let seeded = core.run(&["seed"], "");
    let stopped = documents(&seeded.said)
        .into_iter()
        .filter_map(|one| {
            one.pointer("/data/wirings")
                .and_then(serde_json::Value::as_array)
        })
        .flatten()
        .any(|wiring| {
            wiring
                .get("connection")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|connection| connection.starts_with(&name))
                && wiring
                    .pointer("/state/state")
                    .and_then(serde_json::Value::as_str)
                    == Some(FAILED)
                && wiring
                    .pointer("/state/detail")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|detail| detail.contains("so lemonfiber stops it again"))
        });
    assert!(
        stopped && !seeded.succeeded,
        "seeding {name} with no code did not stop it again:\n{}",
        seeded.printed
    );
}
