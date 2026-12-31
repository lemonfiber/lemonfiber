//! A line, read by the shells it is written for, is exactly the words that went in.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use lemonfiber_platform::host::{HostOs, HOST_OS};

#[cfg(unix)]
use super::super::POSIX;
use super::super::{offer, Shell, ANY, WINDOWS};
use crate::problem::Remedy;

/// What says back the arguments it was started with, from the directory of this crate: a whole
/// path on Windows holds what a POSIX shell reads, and stands in no line for every shell.
const SAID: &str = "src/shell/tests/said.py";

/// Whether this machine runs Windows.
const ON_WINDOWS: bool = matches!(HOST_OS, HostOs::Windows);

/// The name Python goes by here.
const PYTHON: &str = if ON_WINDOWS { "python" } else { "python3" };

/// The parts a name is made of: what a shell reads, what a secret is known by, and what
/// anybody calls something.
const PARTS: [&str; 44] = [
    " ",
    "  ",
    "'",
    "\"",
    "$",
    "`",
    "\\",
    "!",
    "(id)",
    "{a,b}",
    "[ab]",
    "*",
    "?",
    "~",
    ";",
    "|",
    "&",
    "<",
    ">",
    "^",
    "%PATH%",
    "%",
    "#",
    ",",
    "=",
    ":",
    "@",
    "+",
    "-",
    "--",
    ".",
    "/",
    "TOKEN=",
    "api_key:",
    "USER",
    "\u{201c}",
    "\u{2019}",
    "\u{200b}",
    "\u{202e}",
    "\t",
    "tv",
    "\u{e9}t\u{e9}",
    "\u{65e5}\u{672c}",
    "7",
];

/// How many lines each set of shells is asked to read back.
const LINES: usize = 200;

/// The longest a shell may take over them.
const LONGEST: Duration = Duration::from_secs(300);

/// Names made of [`PARTS`], the same ones each time.
struct Names(u32);

impl Names {
    fn number(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        usize::try_from(self.0).unwrap_or_default() % below
    }

    fn name(&mut self) -> String {
        let parts = 1 + self.number(4);
        (0..parts)
            .filter_map(|_| PARTS.get(self.number(PARTS.len())).copied())
            .collect()
    }
}

/// A line and the words it stands for.
type Line = (String, Vec<String>);

/// Lines for `shells`: those of the names made that stand in one, as a remedy says them.
fn lines(shells: &[Shell]) -> Vec<Line> {
    let mut names = Names(2_463_534_242);
    let mut lines = Vec::new();
    for _ in 0..LINES * 100 {
        if lines.len() == LINES {
            break;
        }
        let words = [names.name(), names.name(), names.name()];
        let mut command = vec![PYTHON, SAID];
        command.extend(words.iter().map(String::as_str));
        let Some(line) = offer(&command, shells).line else {
            continue;
        };
        let remedy = Remedy::new("Run it").with_detail(line.as_str());
        assert_eq!(remedy.detail.as_deref(), Some(line.as_str()));
        lines.push((line, words.to_vec()));
    }
    assert_eq!(lines.len(), LINES, "too few names stand in a line");
    lines
}

/// `words` as [`SAID`] says them back.
fn as_said(words: &[String]) -> Vec<String> {
    words
        .iter()
        .map(|word| {
            let letters: Vec<String> = word
                .chars()
                .map(|letter| u32::from(letter).to_string())
                .collect();
            format!("said {}", letters.join(" "))
        })
        .collect()
}

/// A directory of a test's own, taken away with it.
struct Kept(PathBuf);

impl Kept {
    fn named(name: &str) -> Self {
        let at = std::env::temp_dir().join(format!("lemonfiber-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&at);
        assert!(std::fs::create_dir(&at).is_ok());
        Self(at)
    }

    /// The file `name` in it, holding `before` and then each of `lines` ended by `end`.
    fn script(&self, name: &str, before: &str, lines: &[Line], end: &str) -> PathBuf {
        let at = self.0.join(name);
        let mut text = before.to_owned();
        for (line, _) in lines {
            text.push_str(line);
            text.push_str(end);
        }
        assert!(std::fs::write(&at, text).is_ok());
        at
    }
}

impl Drop for Kept {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Hold each of `lines`, written in the file `file` that `run` has a shell read, to being read
/// back as its words.
fn read_back(lines: &[Line], file: &Path, run: &mut Command) {
    let heard = file.with_extension("said");
    let Ok(out) = std::fs::File::create(&heard) else {
        unreachable!("the directory was just made")
    };
    run.arg(file).current_dir(env!("CARGO_MANIFEST_DIR"));
    run.stdin(Stdio::null()).stdout(out);
    let Ok(mut shell) = run.spawn() else {
        assert!(
            std::env::var_os("CI").is_none(),
            "{run:?} is not here to read a line back"
        );
        return;
    };
    let began = Instant::now();
    while shell.try_wait().is_ok_and(|ended| ended.is_none()) && began.elapsed() < LONGEST {
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = shell.kill();
    let _ = shell.wait();
    let said = std::fs::read(&heard).unwrap_or_default();
    let said = String::from_utf8_lossy(&said);
    let mut said = said
        .lines()
        .map(str::trim_end)
        .filter(|line| line.starts_with("said"));
    let took = began.elapsed();
    for (at, (line, words)) in lines.iter().enumerate() {
        let got: Vec<&str> = said.by_ref().take(words.len()).collect();
        assert_eq!(
            got,
            as_said(words),
            "{run:?} read line {at}, {line}, after {took:?}"
        );
    }
    assert_eq!(said.next(), None, "{run:?}");
}

/// Every POSIX shell reads each line back as its words, whichever machine it was written for.
#[cfg(unix)]
#[test]
fn a_posix_shell_reads_back_the_words_that_went_in() {
    let kept = Kept::named("read-back-posix");
    for (name, shells) in [("posix", POSIX), ("any", ANY)] {
        let lines = lines(shells);
        let file = kept.script(name, "", &lines, "\n");
        for shell in ["sh", "bash"] {
            read_back(&lines, &file, &mut Command::new(shell));
        }
    }
}

/// `PowerShell` reads each line back as its words, on whichever machine it runs.
#[test]
fn powershell_reads_back_the_words_that_went_in() {
    let kept = Kept::named("read-back-powershell");
    let shells: &[&str] = if ON_WINDOWS {
        &["pwsh", "powershell"]
    } else {
        &["pwsh"]
    };
    for (name, for_these) in [("windows.ps1", WINDOWS), ("any.ps1", ANY)] {
        let lines = lines(for_these);
        let file = kept.script(name, "\u{feff}", &lines, "\r\n");
        for shell in shells {
            let mut run = Command::new(shell);
            run.args(["-NoProfile", "-NonInteractive"]);
            if ON_WINDOWS {
                run.args(["-ExecutionPolicy", "Bypass"]);
            }
            read_back(&lines, &file, run.arg("-File"));
        }
    }
}

/// The command prompt reads each line back as its words, where there is one.
#[test]
fn the_command_prompt_reads_back_the_words_that_went_in() {
    if !ON_WINDOWS {
        return;
    }
    let kept = Kept::named("read-back-cmd");
    for (name, shells) in [("windows.cmd", WINDOWS), ("any.cmd", ANY)] {
        let lines = lines(shells);
        let before = "@echo off\r\nchcp 65001 >nul\r\n";
        let file = kept.script(name, before, &lines, "\r\n");
        read_back(&lines, &file, Command::new("cmd").args(["/D", "/C"]));
    }
}
