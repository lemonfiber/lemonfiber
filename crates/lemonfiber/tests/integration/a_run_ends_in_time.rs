//! A run that has its answer ends with it, whatever is still waiting on a drive.
//!
//! Asked of the program as it ships: what keeps a process from ending is a thread of its own,
//! which nothing inside it can say anything about.

use std::io::{BufRead as _, Read as _, Write as _};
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

/// The settings of the machine at `root`, naming a data location of its own.
fn settled(root: &Path) -> Option<PathBuf> {
    let media = root.join("media");
    let settings = root.join("config/lemonfiber");
    for made in [&media, &settings, &root.join("data")] {
        std::fs::create_dir_all(made).ok()?;
    }
    let settings = settings.join(".env");
    std::fs::write(&settings, format!("DATA_ROOT={}\n", media.display())).ok()?;
    Some(settings)
}

/// `asked` of the machine at `root`, whose engine is nowhere.
fn running(root: &Path, asked: &[&str]) -> Option<Child> {
    Command::new(BINARY)
        .arg("--config-dir")
        .arg(root.join("config"))
        .arg("--data-dir")
        .arg(root.join("data"))
        .arg("--json")
        .args(asked)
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
        .stderr(Stdio::piped())
        .spawn()
        .ok()
}

/// Put in place of `settings` what answers nothing, reached at the path given back too.
fn silenced(root: &Path, settings: &Path) -> PathBuf {
    let pipe = root.join("silent");
    let made = Command::new("mkfifo").arg(&pipe).status();
    assert!(made.is_ok_and(|made| made.success()));
    assert!(std::fs::hard_link(&pipe, root.join("beside")).is_ok());
    assert!(std::fs::rename(root.join("beside"), settings).is_ok());
    pipe
}

/// Have `settings` hold `answer` from now on, and answer so whatever asked them at `pipe`.
fn answering(settings: &Path, pipe: &Path, answer: &[u8]) {
    let written = settings.with_extension("answering");
    assert!(std::fs::write(&written, answer).is_ok());
    assert!(std::fs::rename(&written, settings).is_ok());
    let asked = std::fs::OpenOptions::new().write(true).open(pipe);
    assert!(asked.is_ok_and(|mut asked| asked.write_all(answer).is_ok()));
}

/// What `from` holds up to its first line's end.
fn first_line(from: impl std::io::Read) -> String {
    let mut line = String::new();
    let _ = std::io::BufReader::new(from).read_line(&mut line);
    line
}

/// How a guard ended: its code, and each document it said, its answer the last of them.
type Ended = (Option<i32>, Vec<serde_json::Value>);

/// How a guard ends once its data location goes: with its settings on a drive that never
/// answers again, where they are `silent`.
fn lost(name: &str, silent: bool) -> Option<Ended> {
    let root = Scratch::new(name);
    let settings = settled(&root)?;
    let mut guard = running(&root, &["watch", "library"])?;
    let begun = within(|| beneath(&root.join("config"), "guard.json").is_some());
    if silent {
        let _ = silenced(&root, &settings);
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

/// A guard that lost its drive ends, so the machine lists it as stopped, also where a read it
/// began is never answered: with the same code and the same whole answer as one nothing holds up,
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

/// Settings that never answer end a command in time, saying so, and with it what a guard that
/// starts now does not do yet.
#[test]
fn settings_silent_from_the_start_end_a_command_that_says_so() {
    let root = Scratch::new("ends-silent-doctor");
    let Some(settings) = settled(&root) else {
        unreachable!("a machine is set up");
    };
    let _ = silenced(&root, &settings);
    let Some(mut doctor) = running(&root, &["doctor"]) else {
        unreachable!("a doctor runs");
    };

    let ended = within(|| matches!(doctor.try_wait(), Ok(Some(_))));
    let _ = doctor.kill();
    let code = doctor.wait().ok().and_then(|ended| ended.code());
    let mut said = String::new();
    let heard = doctor.stderr.take();
    assert!(heard.is_some_and(|mut heard| heard.read_to_string(&mut said).is_ok()));
    assert!(ended, "the doctor waits for ever: {said}");
    assert!(code.is_some_and(|code| code != 0), "{code:?}");
    assert!(said.contains("nothing answered in time"), "{said}");
    assert!(said.contains("guards nothing yet"), "{said}");
}

/// Settings on a drive that takes twelve seconds to turn are waited for: the command says that it
/// waits, beside its answer, and then answers as ever.
#[test]
fn settings_that_answer_late_cost_a_command_nothing_but_the_wait() {
    let mut answers = Vec::new();
    for late in [false, true] {
        let root = Scratch::new("ends-late");
        let Some(settings) = settled(&root) else {
            unreachable!("a machine is set up");
        };
        let answer = std::fs::read(&settings).unwrap_or_default();
        let pipe = late.then(|| silenced(&root, &settings));
        let Some(version) = running(&root, &["version"]) else {
            unreachable!("a command runs");
        };
        if let Some(pipe) = pipe {
            std::thread::sleep(Duration::from_secs(12));
            answering(&settings, &pipe, &answer);
        }
        let Ok(ended) = version.wait_with_output() else {
            unreachable!("a command ends");
        };
        let beside = String::from_utf8_lossy(&ended.stderr).into_owned();
        assert_eq!(beside.contains("waiting"), late, "{beside}");
        assert!(!beside.contains("could not be read"), "{beside}");
        answers.push((ended.status.code(), ended.stdout));
    }
    assert!(answers.iter().all(|(code, _)| *code == Some(0)));
    assert_eq!(answers.first(), answers.last());
}

/// A guard that starts over settings that do not answer says so, and begins once they do.
#[test]
fn a_guard_over_settings_silent_from_the_start_says_so_and_begins_later() {
    let root = Scratch::new("ends-silent-guard");
    let Some(settings) = settled(&root) else {
        unreachable!("a machine is set up");
    };
    let answer = std::fs::read(&settings).unwrap_or_default();
    let pipe = silenced(&root, &settings);
    let Some(mut guard) = running(&root, &["watch", "library"]) else {
        unreachable!("a guard runs");
    };

    let said = guard.stdout.take().map(first_line).unwrap_or_default();
    let early = beneath(&root.join("config"), "guard.json");
    answering(&settings, &pipe, &answer);
    let begun = within(|| beneath(&root.join("config"), "guard.json").is_some());
    let going_on = matches!(guard.try_wait(), Ok(None));
    let _ = guard.kill();
    let _ = guard.wait();

    assert!(said.contains("guards nothing yet"), "{said}");
    assert_eq!(early, None, "it has not begun while they are silent");
    assert!(begun && going_on, "it begins once they answer");
}
