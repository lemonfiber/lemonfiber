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

/// A project of the operator's own, one of its services called as one of the stack's is.
const THEIRS: &str = "name: theirs
services:
  sonarr: {image: 'busybox:1.37', command: [sleep, '86400'], volumes: ['held:/held'], networks: [own]}
  page: {image: 'busybox:1.37', command: [sleep, '86400']}
networks: {own: {}}
volumes: {held: {}}
";

/// Two services and their networks, brought up as the stack's for a clean-up of their own.
const STANDING_IN: &str = "services:
  sonarr: {image: 'busybox:1.37', command: [sleep, '86400'], networks: [own, shared]}
  seerr: {image: 'busybox:1.37', command: [sleep, '86400'], networks: [shared]}
networks: {own: {}, shared: {}}
";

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

/// Run `command` as it is printed, in `shell`, from the directory `within`, with the shell naming
/// `file` as Compose's own where it does.
fn typed(shell: &[&str], command: &str, (within, file): (&Path, Option<&Path>)) -> Option<Output> {
    let (program, args) = shell.split_first()?;
    let mut typing = Command::new(program);
    typing.args(args).arg(command).current_dir(within);
    match file {
        Some(file) => typing.env("COMPOSE_FILE", file),
        None => typing.env_remove("COMPOSE_FILE"),
    };
    let ran = typing.output();
    let from = within.display();
    println!("{program} {command} in {from} with {file:?}: {ran:?}");
    ran.ok()
}

/// Bring the project written in `file` up, as `project` where it is named.
fn brought_up(file: &Path, project: &[&str]) {
    let at = file.display().to_string();
    let named = ["compose", "--file", at.as_str()];
    let up = [&named[..], project, &["up", "--detach"][..]].concat();
    let ran = docker(&up);
    assert!(ran.is_ok(), "{ran:?}");
}

/// The operator's own project: each container by its id, since when it runs, each network by its
/// id, and each volume.
fn theirs() -> [Vec<String>; 3] {
    const LABEL: &str = "label=com.docker.compose.project=theirs";
    let ids = lines(&["ps", "--quiet", "--filter", LABEL]);
    let since = "{{.Id}} {{.State.Running}} {{.State.StartedAt}}";
    let mut inspecting = vec!["inspect", "--format", since];
    inspecting.extend(ids.iter().map(String::as_str));
    [
        lines(&inspecting),
        lines(&["network", "ls", "--quiet", "--filter", LABEL]),
        lines(&["volume", "ls", "--quiet", "--filter", LABEL]),
    ]
}

/// Forget everything lemonfiber keeps beneath `root` while the engine is stopped, bring the engine
/// back, and run the command that was printed: every container and network of the project goes and
/// every volume stays, from a directory that holds a project of the operator's own and with
/// `COMPOSE_FILE` naming that one, of which nothing stops or goes; and it ends as well in every
/// shell here with nothing left to remove.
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

    let within = root.join("theirs");
    let (file, standing_in) = (within.join("compose.yaml"), root.join("standing-in.yaml"));
    assert!(std::fs::create_dir_all(&within).is_ok());
    assert!(std::fs::write(&file, THEIRS).is_ok());
    assert!(std::fs::write(&standing_in, STANDING_IN).is_ok());
    brought_up(&file, &[]);
    let (own, kept) = (theirs(), volumes());
    let sizes = own.each_ref().map(Vec::len);
    assert_eq!(sizes, [2, 2, 1], "{own:?}");

    let (sh, powershell) = (["sh", "-c"], ["pwsh", "-NoProfile", "-Command"]);
    let cleaned = |shell: &[&str], at: (&Path, Option<&Path>), what: &str| {
        let ran = typed(shell, &command, at);
        assert!(ran.is_some_and(|ran| ran.status.success()), "{what}");
        assert_eq!(
            containers(),
            Vec::<String>::new(),
            "{what}: containers left"
        );
        assert_eq!(theirs(), own, "{what}: the operator's own project");
        assert_eq!(volumes(), kept, "{what}: the volumes");
        assert_eq!(networks(), Vec::<String>::new(), "{what}: networks left");
    };
    let elsewhere = Path::new("/");
    cleaned(&sh, (&within, None), "beside a compose.yaml");
    cleaned(&sh, (elsewhere, None), "with nothing left");
    cleaned(
        &powershell,
        (elsewhere, None),
        "with nothing left, in PowerShell",
    );
    for shell in [&sh[..], &powershell[..]] {
        brought_up(&standing_in, &["--project-name", "lemonfiber"]);
        assert_eq!((containers().len(), networks().len()), (2, 2));
        cleaned(shell, (&within, Some(&file)), "with COMPOSE_FILE");
    }
    cleaned(
        &sh,
        (elsewhere, Some(&file)),
        "with nothing left and COMPOSE_FILE",
    );
}
