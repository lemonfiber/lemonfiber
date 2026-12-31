//! An update undone on a real service: a plugin at one release of its upstream is updated to
//! the next, which carries its database forward, and undoing that brings the earlier release
//! back on the database it left, with what was stored since set aside until the undo is
//! undone. The image the update brings is not on the machine before it, and the earlier
//! release runs until it is.

pub mod household;

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

use super::core::Core;
use super::guarding::docker;
use super::{started, step, waited};

/// The variable naming the checkout of the plugin at the earlier release.
pub const EARLIER: &str = "UNDO_EARLIER";

/// The variable naming the checkout of it at the later one.
pub const LATER: &str = "UNDO_LATER";

/// What setup is told to fetch over: nothing.
const NOTHING_FETCHED: &str = "none";

/// The form the stack runs, which carries no release of the service of its own.
const FORMS: [&str; 1] = ["search"];

/// The id both checkouts are given, which no plugin this build carries has.
const PLUGIN: &str = "songs";

/// The service whose data the update carries forward, and its database.
const SERVICE: &str = "songs";
const DATABASE: &str = "navidrome.db";

/// The newest step its database was carried forward by.
const CARRIED: &str = "select max(version_id) from goose_db_version";

/// How long the service may take to answer.
const RUNS_WITHIN: Duration = Duration::from_secs(5 * 60);

/// What the machine holds of the service.
#[derive(Debug, PartialEq, Eq)]
struct Held {
    /// The image its container runs.
    image: String,
    /// The step its database stands at.
    carried: String,
    /// Which of the files stored before and after the update it holds.
    stored: [bool; 2],
}

/// The files a run stores before the update, and after it.
const STORED: [&str; 2] = ["before-the-update", "after-the-update"];

/// What a run says last, once everything in it held, which the job looks for.
pub const HELD: &str = "The update was undone, and the undo of it too.";

/// Update the plugin at `earlier` to `later` in a stack this build sets up beneath `root`,
/// undo the update, and undo that.
///
/// # Panics
///
/// At the first step that does not come to what it should, naming it and what was said.
pub fn run(root: &Path, (earlier, later): (&Path, &Path)) {
    let Some(core) = started(root, &FORMS, NOTHING_FETCHED, &[]) else {
        return;
    };
    let install = ["plugin", "install", &earlier.to_string_lossy()];
    held_to(&core.approved(&install), "install");
    store(&core, STORED[0]);
    let before = held(&core);

    let here = images();
    let watching = watching();
    let update = ["plugin", "update", PLUGIN, &later.to_string_lossy()];
    held_to(&core.approved(&update), "update");
    let came = watched(watching);
    store(&core, STORED[1]);
    let after = held(&core);
    ran_until_fetched(&here, &came, &after.image);
    assert_ne!(before.image, after.image);
    assert_ne!(
        before.carried, after.carried,
        "the update carried nothing forward"
    );

    let rehearsed = core.run(&["--dry-run", "undo", &updated(&core, PLUGIN)], "");
    step(&rehearsed, "the rehearsed undo");
    assert_eq!(held(&core), after, "a rehearsal changed something");

    step(&core.run(&["undo", &updated(&core, PLUGIN)], ""), "undo");
    assert_eq!(held(&core), before);
    step(&core.agreed(&["plugin", "prove", PLUGIN]), "conformance");

    step(
        &core.run(&["undo", &updated(&core, PLUGIN)], ""),
        "the undo undone",
    );
    assert_eq!(held(&core), after);
    println!("{HELD}");
}

/// Every image on this machine, by its digest.
///
/// # Panics
///
/// Where the engine does not say.
fn images() -> String {
    let listed = docker(&["images", "--digests", "--format", "{{.Digest}}"]);
    assert!(listed.is_ok(), "{listed:?}");
    listed.unwrap_or_default()
}

/// The engine, saying from now on each image it has fetched and each container that ended.
fn watching() -> std::io::Result<Child> {
    let since = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let service = r#"{{index .Actor.Attributes "com.docker.compose.service"}}"#;
    Command::new("docker")
        .args(["events", "--since", &since.to_string()])
        .args(["--filter", "event=pull", "--filter", "event=die"])
        .args([
            "--format",
            &format!("{{{{.Action}}}} {{{{.Actor.ID}}}} {service}"),
        ])
        .stdout(Stdio::piped())
        .spawn()
}

/// What `watching` said, one event a line, once it is told to end.
///
/// # Panics
///
/// Where it was not running or what it said does not read.
fn watched(watching: std::io::Result<Child>) -> Vec<String> {
    let said = watching.and_then(|mut engine| {
        engine.kill()?;
        engine.wait_with_output()
    });
    assert!(said.is_ok(), "{said:?}");
    let said = said.map(|output| output.stdout).unwrap_or_default();
    String::from_utf8_lossy(&said)
        .lines()
        .map(str::to_owned)
        .collect()
}

/// Hold an update to `image`, which was not among the images `here` before it, to the
/// container it replaced having ended only once that image was fetched, as `came` says.
///
/// # Panics
///
/// Where it was here already, was not fetched, or the container ended sooner.
fn ran_until_fetched(here: &str, came: &[String], image: &str) {
    let digest = image.rsplit('@').next().unwrap_or(image);
    assert!(!here.contains(digest), "{image} was here before the update");
    let fetched = came
        .iter()
        .position(|one| one.starts_with("pull ") && one.contains(digest));
    let ended = came
        .iter()
        .position(|one| one.starts_with("die ") && one.ends_with(&format!(" {SERVICE}")));
    assert!(fetched.is_some() && fetched < ended, "{came:#?}");
}

/// Hold `ran` to having succeeded.
///
/// # Panics
///
/// Where it did not, with what each proof and check came to and what was put back.
fn held_to(ran: &super::core::Ran, what: &str) {
    let said: Vec<String> = [
        "/data/update/stopped",
        "/data/update/restored",
        "/data/update/install/proofs",
        "/data/update/install/verified/broke",
        "/data/update/install/reversed/left",
        "/data/install/proofs",
        "/data/install/verified/broke",
        "/data/install/reversed/left",
    ]
    .iter()
    .flat_map(|at| {
        super::upgrading::documents(ran)
            .filter_map(move |said| Some(format!("{at}: {}", said.pointer(at)?)))
    })
    .collect();
    assert!(ran.succeeded, "{what} did not hold:\n{}", said.join("\n"));
}

/// Where the service keeps its data.
fn directory(core: &Core) -> PathBuf {
    lemonfiber_core::plugin::configuration(&core.paths().stack(), SERVICE)
}

/// Store a file named `named` beside the service's own.
///
/// # Panics
///
/// Where it cannot be written.
fn store(core: &Core, named: &str) {
    let written = std::fs::write(directory(core).join(named), named);
    assert!(written.is_ok(), "{written:?}");
}

/// What the machine holds of the service, once it runs.
///
/// # Panics
///
/// Where it does not run within [`RUNS_WITHIN`], or its database does not read.
fn held(core: &Core) -> Held {
    let mut image = Err(String::new());
    let runs = waited(RUNS_WITHIN, || {
        image = running(SERVICE);
        image.is_ok()
    });
    assert!(runs, "{image:?}");
    let at = directory(core);
    let read = Command::new("sqlite3")
        .args(["-readonly"])
        .arg(at.join(DATABASE))
        .arg(CARRIED)
        .output();
    let carried = read
        .as_ref()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned());
    assert!(carried.is_some(), "{read:?}");
    Held {
        image: image.unwrap_or_default(),
        carried: carried.unwrap_or_default(),
        stored: STORED.map(|named| at.join(named).is_file()),
    }
}

/// The image the one container of `service` runs, where it runs and is not unhealthy.
///
/// # Errors
///
/// What the engine said where it does not.
fn running(service: &str) -> Result<String, String> {
    let service = format!("label=com.docker.compose.service={service}");
    let listed = docker(&["ps", "--quiet", "--filter", &service])?;
    let state = "{{.State.Status}} {{if .State.Health}}{{.State.Health.Status}}{{end}}";
    let said = docker(&["inspect", "--format", state, &listed])?;
    if !["running", "running healthy"].contains(&said.as_str()) {
        return Err(said);
    }
    docker(&["inspect", "--format", "{{.Config.Image}}", &listed])
}

/// The stamp of the newest update of `plugin`, as the history shows it.
///
/// # Panics
///
/// Where the history shows none.
pub fn updated(core: &Core, plugin: &str) -> String {
    let history = core.run(&["history"], "");
    let stamp = history
        .said
        .pointer("/data/changes")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .find(|change| {
            let said = |key: &str| change.get(key).and_then(serde_json::Value::as_str);
            said("target") == Some(plugin)
                && said("did").is_some_and(|did| did.starts_with("moved from"))
        })
        .and_then(|change| change.get("at"))
        .map(ToString::to_string);
    assert!(stamp.is_some(), "{}", history.printed);
    stamp.unwrap_or_default()
}
