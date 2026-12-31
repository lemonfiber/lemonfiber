//! Forgetting everything while Docker does not answer, and what the command it prints leaves once
//! Docker is back.

use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

use super::super::core::{strings_under, Core};
use super::super::guarding::docker;
use super::super::waited;

/// The label every container, network and volume of the stack carries.
const OURS: &str = "label=com.docker.compose.project=lemonfiber";

/// A volume of the project no service mounts, which nothing here may take.
const KEPT: &str = "kept-by-the-clean-up";

/// How long the engine may take to answer again, with every container back that starts by itself.
const BACK_WITHIN: Duration = Duration::from_secs(3 * 60);

/// Each line `docker` prints for `args`, sorted.
fn lines(args: &[&str]) -> Vec<String> {
    let said = docker(args);
    assert!(said.is_ok(), "{said:?}");
    let mut lines: Vec<String> = said
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    lines.sort();
    lines
}

/// Every container of the project, by its name, whether it runs or not.
fn containers() -> Vec<String> {
    lines(&["ps", "--all", "--filter", OURS, "--format", "{{.Names}}"])
}

/// Every network of the project, by its name.
fn networks() -> Vec<String> {
    lines(&["network", "ls", "--filter", OURS, "--format", "{{.Name}}"])
}

/// Every volume the engine holds.
fn volumes() -> Vec<String> {
    lines(&["volume", "ls", "--quiet"])
}

/// Have the engine's own service `act`.
fn engine(act: &str) {
    let ran = Command::new("sudo")
        .args(["-n", "systemctl", act, "docker.socket", "docker.service"])
        .output();
    assert!(
        ran.as_ref().is_ok_and(|ran| ran.status.success()),
        "{act}: {ran:?}"
    );
}

/// Run `command` as it is printed, in `shell`, from a directory that holds nothing of the stack.
fn typed(shell: &[&str], command: &str) -> Option<Output> {
    let (program, args) = shell.split_first()?;
    let ran = Command::new(program)
        .args(args)
        .arg(command)
        .current_dir("/")
        .output();
    println!("{program} {command}: {ran:?}");
    ran.ok()
}

/// Forget everything lemonfiber keeps beneath `root` while the engine is stopped, bring the engine
/// back, and run the command that was printed: every container and network of the project goes and
/// every volume stays, and it ends as well in every shell here with nothing left to remove.
///
/// # Panics
///
/// At the first step that does not come to what it should.
pub(super) fn gone(core: &Core, root: &Path) {
    let _ = lines(&["volume", "create", "--label", &OURS[6..], KEPT]);
    let (held, kept) = (containers(), volumes());
    assert!(!held.is_empty() && !networks().is_empty());
    assert!(kept.iter().any(|one| one == KEPT), "{kept:?}");

    engine("stop");
    let refused = core.run(&["forget", "--confirm"], "");
    println!("{}", refused.printed);
    assert!(!refused.succeeded, "the ordinary yes took everything");
    let asked = refused.printed.split("forget --unseen ").nth(1);
    let is_named = |one: &char| one.is_ascii_alphanumeric() || *one == '-';
    let name: String = asked
        .unwrap_or_default()
        .chars()
        .take_while(is_named)
        .collect();
    assert!(!name.is_empty(), "no listing is named");
    let forgot = core.run(&["forget", "--unseen", &name], "");
    println!("{}", forgot.printed);
    let command = strings_under(&forgot.said, "clean_up");
    let command = command.first().cloned().unwrap_or_default();
    assert!(!command.is_empty(), "no command is printed");
    let stack = root.join("data/lemonfiber/stack");
    let place = stack.join("config/jellyfin");
    assert!(
        place.is_file(),
        "no file is in the place of {}",
        place.display()
    );

    engine("start");
    assert!(waited(BACK_WITHIN, || docker(&["info"]).is_ok()));
    println!("Back with the engine: {:?}", containers());
    assert_eq!(containers(), held, "what the engine holds when it is back");
    assert!(place.is_file(), "the engine made a directory of it");

    let shells: [&[&str]; 2] = [&["sh", "-c"], &["pwsh", "-NoProfile", "-Command"]];
    for shell in [shells[0], shells[0], shells[1]] {
        let ran = typed(shell, &command);
        assert!(ran.is_some_and(|ran| ran.status.success()), "{shell:?}");
        assert_eq!(containers(), Vec::<String>::new());
        assert_eq!(networks(), Vec::<String>::new());
        assert_eq!(volumes(), kept, "the volumes");
    }
}
