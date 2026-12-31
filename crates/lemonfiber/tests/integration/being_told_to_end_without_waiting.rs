//! A run whose terminal is closed cleans up first; one told a second time, or told while it asks
//! something at its keyboard, ends at once, and the next one says what may still run.
//!
//! Asked of the binary itself in a real terminal, which `script` opens and which is closed by
//! ending `script`. A shell runs it there and passes the hangup on, as the one an operator types
//! into does, and writes down how it ended.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::being_told_to_end_stops_what_was_started::{
    binary, in_time, machine, pulling, told, GOES_ON,
};

/// What the next operation says of the programs a run that has gone had started.
const MAY_GO_ON: &str = "What it had started may still run";

/// The longest a run that ends at once takes, well under what a clean-up is given.
const AT_ONCE: Duration = Duration::from_secs(5);

/// Where what is said goes for a run in a terminal: there, and where the shell keeps the
/// terminal's error stream.
const TO_THE_TERMINAL: &str = "2>&3 3>&-";

/// Where the claim on that machine's stack is.
fn claim(root: &Path) -> PathBuf {
    root.join("config/lemonfiber/lifecycle.lock")
}

/// What `file` on that machine holds.
fn held(root: &Path, file: &str) -> String {
    std::fs::read_to_string(root.join(file)).unwrap_or_default()
}

/// The number `file` on that machine holds, once it holds one.
fn number(root: &Path, file: &str) -> Option<u32> {
    held(root, file).trim().parse().ok()
}

/// `word` as a shell reads one word.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// The binary asked `args` in a terminal, after `before` and with what it says sent as `sent`
/// has it; what the terminal shows is kept in `shown`, its number in `pid`, the code the shell
/// gives it in `ended` and what the shell says of it in `shell-said`.
fn in_a_terminal(root: &Path, before: &str, args: &[&str], sent: &str) -> std::io::Result<Child> {
    let mut asked = binary(root);
    asked.args(args);
    let words = std::iter::once(asked.get_program()).chain(asked.get_args());
    let command: Vec<String> = words.map(|word| quoted(&word.to_string_lossy())).collect();
    let written = format!(
        "trap 'kill -s HUP \"$(cat pid)\"' HUP\nexec 4<&0\n\
         (\ntrap : HUP\nexec 3>&2 2>shell-said\n\
         /bin/sh -c 'echo $$ > pid; exec \"$@\"' sh {before} {command} {sent}\n\
         echo $? > ended\n) <&4 &\n\
         while [ ! -e ended ]; do wait; done\n",
        command = command.join(" "),
    );
    std::fs::write(root.join("run.sh"), written)?;
    let takes_a_command = Command::new("script")
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .is_ok_and(|said| said.status.success());
    let mut terminal = Command::new("script");
    if takes_a_command {
        terminal.args(["-qec", "/bin/bash run.sh", "/dev/null"]);
    } else {
        terminal.args(["-q", "/dev/null", "/bin/bash", "run.sh"]);
    }
    terminal.env_clear();
    for (name, value) in asked.get_envs() {
        if let Some(value) = value {
            terminal.env(name, value);
        }
    }
    terminal
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(std::fs::File::create(root.join("shown"))?)
        .stderr(Stdio::null())
        .spawn()
}

/// Everything there is to read of a run in a terminal, for a failure to show.
fn all(root: &Path) -> String {
    ["shown", "said", "shell-said", "ended"]
        .map(|file| format!("{file}: {}", held(root, file)))
        .join("\n")
}

/// A pull in a terminal that is closed once the pull holds the stack and has started a program,
/// and the code the shell gives it.
fn closed_on(root: &Path, before: &str, sent: &str) -> Option<u32> {
    let terminal = in_a_terminal(root, before, &["pull", "tv"], sent);
    assert!(terminal.is_ok(), "{terminal:?}");
    let mut terminal = terminal.ok()?;
    assert!(in_time(|| number(root, "begun").is_some()), "{}", all(root));
    assert!(claim(root).exists(), "it holds the stack: {}", all(root));

    assert!(terminal.kill().is_ok() && terminal.wait().is_ok());

    assert!(in_time(|| number(root, "ended").is_some()), "{}", all(root));
    number(root, "ended")
}

/// Have the program that machine's `docker` starts say something all the while, so that a run
/// is printing when its terminal goes away.
fn talks_on(root: &Path) -> bool {
    let docker = root.join("bin/docker");
    let quiet = std::fs::read_to_string(&docker).unwrap_or_default();
    let talking = quiet.replace(
        "\nwait;;",
        "\n(while :; do echo pulled a layer; sleep 0.01; done) &\nwait;;",
    );
    talking != quiet && std::fs::write(&docker, talking).is_ok()
}

/// A pull whose terminal is closed, what it says sent as `sent` has it, leaves nothing of what it
/// started, holds the stack no more and ends by the hangup.
fn cleans_up(named: &str, sent: &str) {
    let root = machine(named);
    assert!(talks_on(&root));
    let ended = closed_on(&root, "", sent);
    assert_eq!(ended, Some(129), "{}", all(&root));
    let shell = held(&root, "shell-said");
    assert!(shell.contains("Hangup"), "ended by the signal: {shell}");
    assert!(!claim(&root).exists(), "the stack is held by nobody");
    std::thread::sleep(GOES_ON + Duration::from_secs(1));
    assert!(!root.join("went-on").exists(), "what it started went on");
}

#[test]
fn a_run_whose_terminal_is_closed_stops_what_it_started_and_gives_the_stack_back() {
    cleans_up("closed", TO_THE_TERMINAL);
}

#[test]
fn a_run_whose_errors_go_to_a_file_is_told_that_its_terminal_is_closed() {
    cleans_up("closed-errors-kept", "2>said 3>&-");
}

#[test]
fn a_run_started_to_outlive_its_terminal_goes_on_once_that_is_closed() {
    let root = machine("outlives");
    let ended = closed_on(&root, "nohup", ">said 2>&1 3>&-");
    assert!(ended.is_some_and(|code| code < 128), "{}", all(&root));
    assert!(root.join("went-on").exists(), "what it started was ended");
    assert!(!claim(&root).exists(), "the stack is held by nobody");
}

/// What the next operation on that machine says, which takes the stack.
fn next_one_takes_it(root: &Path) -> String {
    let next = pulling(root);
    assert!(next.is_ok(), "{next:?}");
    let Ok(mut next) = next else {
        return String::new();
    };
    assert!(in_time(|| next.try_wait().is_ok_and(|over| over.is_some())));
    let said = held(root, "said");
    assert!(said.contains("taking the stack"), "{said}");
    said
}

/// A run that is killed stops nothing. The next one names what it left and waits for it, or
/// says that something may still run where this machine does not let every process be looked at.
#[test]
fn what_a_run_that_was_killed_left_is_named_or_said_to_go_on() {
    let root = machine("killed");
    let run = pulling(&root);
    assert!(run.is_ok(), "{run:?}");
    let Ok(mut run) = run else { return };
    assert!(in_time(|| number(&root, "begun").is_some()));
    assert!(run.kill().is_ok() && run.wait().is_ok());
    assert!(claim(&root).exists(), "nothing was cleaned up");

    let said = next_one_takes_it(&root);

    let named = said.contains("may still run of it: ") && said.contains("(process ");
    assert!(named || said.contains(MAY_GO_ON), "{said}");
}

/// A signal a wrapper passes on beside the terminal's own is one signal.
#[test]
fn a_signal_that_comes_twice_at_once_cuts_no_clean_up_off() {
    let root = machine("twice-at-once");
    let run = pulling(&root);
    assert!(run.is_ok(), "{run:?}");
    let Ok(mut run) = run else { return };
    assert!(in_time(|| number(&root, "begun").is_some()));
    let both = format!("kill -TERM {0}; sleep 0.05; kill -TERM {0}", run.id());
    let sent = Command::new("/bin/sh").args(["-c", &both]).status();
    assert!(sent.is_ok());
    assert!(in_time(|| run.try_wait().is_ok_and(|over| over.is_some())));
    assert!(!claim(&root).exists(), "the stack is held by nobody");
}

/// The clean-up is held up where it gives the stack back, by a claim that cannot be read to its
/// end, which is put back as it stood once the run is over.
#[test]
fn a_run_told_a_second_time_ends_at_once_and_the_next_one_takes_the_stack() {
    let root = machine("told-twice");
    let terminal = in_a_terminal(&root, "", &["pull", "tv"], TO_THE_TERMINAL);
    assert!(terminal.is_ok(), "{terminal:?}");
    let Ok(mut terminal) = terminal else { return };
    assert!(
        in_time(|| number(&root, "begun").is_some()),
        "{}",
        all(&root)
    );
    let run = number(&root, "pid").unwrap_or_default();
    let stood = std::fs::read_to_string(claim(&root)).unwrap_or_default();
    assert!(stood.starts_with(&run.to_string()), "{stood}");
    assert!(std::fs::remove_file(claim(&root)).is_ok());
    let unending = Command::new("mkfifo").arg(claim(&root)).status();
    assert!(unending.is_ok_and(|made| made.success()));

    assert!(told(run, "TERM"));
    let started = number(&root, "begun").unwrap_or_default();
    assert!(in_time(|| !told(started, "0")), "what it started was ended");
    std::thread::sleep(Duration::from_secs(3));
    assert!(told(run, "HUP"), "a hangup is not a second time");
    std::thread::sleep(Duration::from_secs(1));
    assert!(number(&root, "ended").is_none(), "{}", all(&root));

    let again = Instant::now();
    assert!(told(run, "TERM"));
    assert!(
        in_time(|| number(&root, "ended").is_some()),
        "{}",
        all(&root)
    );
    assert!(again.elapsed() < AT_ONCE, "{:?}", again.elapsed());
    assert_eq!(number(&root, "ended"), Some(143), "{}", all(&root));
    let shell = held(&root, "shell-said");
    assert!(shell.contains("Terminated"), "ended by the signal: {shell}");
    let _ = terminal.kill();
    let _ = terminal.wait();
    assert!(std::fs::remove_file(claim(&root)).is_ok());
    assert!(std::fs::write(claim(&root), stood).is_ok());

    next_one_takes_it(&root);
}

/// The claim is written in the name of the run that asks, as one that held the stack while it
/// asked would have left it.
#[test]
fn a_run_told_to_end_while_it_asks_ends_at_once_and_the_next_one_takes_the_stack() {
    let root = machine("asking");
    let asks = ["settings", "secret", "wireguard:private-key"];
    let terminal = in_a_terminal(&root, "", &asks, TO_THE_TERMINAL);
    assert!(terminal.is_ok(), "{terminal:?}");
    let Ok(mut terminal) = terminal else { return };
    let asked = in_time(|| held(&root, "shown").contains("wireguard:private-key"));
    assert!(asked, "{}", all(&root));
    let pid = number(&root, "pid").unwrap_or_default();
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let since = now.map(|since| since.as_secs()).unwrap_or_default();
    let kept = claim(&root);
    let beside = kept.parent().map(std::fs::create_dir_all);
    assert!(beside.is_some_and(|made| made.is_ok()));
    assert!(std::fs::write(&kept, format!("{pid}\n{since}\npull")).is_ok());

    let began = Instant::now();
    assert!(told(pid, "TERM"), "{}", all(&root));
    assert!(
        in_time(|| number(&root, "ended").is_some()),
        "{}",
        all(&root)
    );
    assert!(began.elapsed() < AT_ONCE, "{:?}", began.elapsed());
    assert_eq!(number(&root, "ended"), Some(143), "{}", all(&root));
    let shell = held(&root, "shell-said");
    assert!(shell.contains("Terminated"), "ended by the signal: {shell}");
    assert!(kept.exists(), "nothing was cleaned up");
    let _ = terminal.kill();
    let _ = terminal.wait();

    next_one_takes_it(&root);
}

/// Whoever read what a run says can be gone before the run is over, as a terminal can: the run
/// does what it was asked to all the same.
#[test]
fn a_run_whose_words_nobody_takes_does_its_work_to_the_end() {
    let root = machine("unread");
    let docker = root.join("bin/docker");
    let script = format!(
        "#!/bin/sh\ncase \" $* \" in *\" pull \"*)\n\
         for each in 1 2 3 4 5; do echo pulled a layer; sleep 0.2; done\n\
         echo on > '{}/went-on';;\nesac\n",
        root.path().display()
    );
    assert!(std::fs::write(&docker, script).is_ok());
    let run = binary(&root)
        .args(["pull", "tv"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    assert!(run.is_ok(), "{run:?}");
    let Ok(mut run) = run else { return };
    drop(run.stdout.take());

    let mut ended = None;
    assert!(in_time(|| {
        ended = run.try_wait().ok().flatten();
        ended.is_some()
    }));

    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert!(root.join("went-on").exists(), "the pull was cut off");
    assert!(!claim(&root).exists(), "the stack is held by nobody");
}
