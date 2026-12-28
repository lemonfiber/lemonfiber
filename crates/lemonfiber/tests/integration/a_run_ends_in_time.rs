//! A run that has its answer ends with it, whatever is still waiting on a drive.
//!
//! Asked of the program as it ships: what keeps a process from ending is a thread of its own,
//! which nothing inside it can say anything about.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use lemonfiber_fixtures::scratch::Scratch;

/// The binary Cargo built for this test.
const BINARY: &str = env!("CARGO_BIN_EXE_lemonfiber");

/// How long a run is given before it is taken to hang.
const PATIENCE: Duration = Duration::from_secs(120);

/// Whether `there` came to hold within [`PATIENCE`].
fn within(mut there: impl FnMut() -> bool) -> bool {
    let began = Instant::now();
    while began.elapsed() < PATIENCE {
        if there() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// The file called `name` somewhere beneath `root`.
fn beneath(root: &Path, name: &str) -> Option<PathBuf> {
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .find_map(|entry| match entry.path() {
            path if path.is_dir() => beneath(&path, name),
            path => (entry.file_name() == name).then_some(path),
        })
}

/// A guard over a data location of its own on the machine at `root`, whose engine is nowhere.
fn guard(root: &Path) -> Option<Child> {
    let media = root.join("media");
    let settings = root.join("config/lemonfiber");
    for made in [&media, &settings, &root.join("data")] {
        std::fs::create_dir_all(made).ok()?;
    }
    std::fs::write(
        settings.join(".env"),
        format!("DATA_ROOT={}\n", media.display()),
    )
    .ok()?;
    Command::new(BINARY)
        .arg("--config-dir")
        .arg(root.join("config"))
        .arg("--data-dir")
        .arg(root.join("data"))
        .args(["--json", "watch", "library"])
        .env_clear()
        .env("PATH", "")
        .env("HOME", root)
        .env(
            "DOCKER_HOST",
            format!("unix://{}", root.join("no-engine.sock").display()),
        )
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()
}

/// How a guard ended: its code, and each document it said, its answer the last of them.
type Ended = (Option<i32>, Vec<serde_json::Value>);

/// How a guard ends once its data location goes: with its settings on a drive that never
/// answers again, where they are `silent`.
fn lost(name: &str, silent: bool) -> Option<Ended> {
    let root = Scratch::new(name);
    let mut guard = guard(&root)?;
    let begun = within(|| beneath(&root.join("config"), "guard.json").is_some());
    if silent {
        let pipe = root.join("silent");
        let made = Command::new("mkfifo").arg(&pipe).status();
        assert!(made.is_ok_and(|made| made.success()));
        let settings = beneath(&root.join("config"), ".env")?;
        assert!(std::fs::rename(&pipe, settings).is_ok());
    }
    assert!(std::fs::remove_dir_all(root.join("media")).is_ok());

    let ended = within(|| matches!(guard.try_wait(), Ok(Some(_))));
    let _ = guard.kill();
    let code = guard.wait().ok()?.code();
    let mut said = String::new();
    guard.stdout.take()?.read_to_string(&mut said).ok()?;
    assert!(begun, "the guard began");
    assert!(ended, "the guard went on after it had answered: {said}");
    assert!(said.ends_with('\n'), "its last line is whole: {said}");
    let said: Result<_, _> = said.lines().map(serde_json::from_str).collect();
    Some((code, said.ok()?))
}

/// The text at `pointer` in `document`.
fn text<'a>(document: Option<&'a serde_json::Value>, pointer: &str) -> &'a str {
    document
        .and_then(|document| document.pointer(pointer))
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
}

/// A guard that lost its drive ends, so the machine starts it again, also where a read it began
/// is never answered: with the same code and the same whole answer as one nothing holds up,
/// having said that its settings could not be read.
#[test]
fn a_guard_whose_read_is_never_answered_ends_as_any_other_does() {
    let Some((ordinary, answer)) = lost("ends-ordinary", false) else {
        unreachable!("a guard nothing holds up runs and answers");
    };
    let Some((silent, said)) = lost("ends-silent", true) else {
        unreachable!("a guard whose settings never answer runs and answers");
    };

    assert!(ordinary.is_some());
    assert!(text(answer.last(), "/data/reason").contains("no longer present"));
    assert_eq!((silent, said.last()), (ordinary, answer.last()));
    assert!(
        text(said.first(), "/data").contains("could not be read"),
        "{said:?}"
    );
}
