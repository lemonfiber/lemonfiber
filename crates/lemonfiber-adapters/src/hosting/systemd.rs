//! A user service in the operator's own session.
//!
//! `--user` throughout, which is the whole of what keeps this out of root: the
//! unit lives under the operator's own configuration directory and is managed by
//! the instance of systemd their login already runs, so nothing here needs a
//! privilege they do not have and nothing another account on the machine picks
//! up. A system unit would have needed one, and would have run as somebody else
//! against a library owned by them.
//!
//! What that costs is stated where the report is built rather than worked around
//! here: a user session ends at logout unless the account is set to linger, and
//! turning that on for somebody is not this program's to do quietly.
//!
//! The unit carries `Restart=no`. See the note on the module above.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;

use lemonfiber_platform::host::HostOs;
use lemonfiber_platform::shell::line;
use lemonfiber_ports::hosting::{
    Cadence, Failure, Held, Host, Hosted, Manager, Placed, Program, Standing,
};
use lemonfiber_ports::process::Output;
use lemonfiber_ports::Runner;

use super::{after, complaint, definition, put, put_back, take};

/// What this manager is called where its refusals are reported.
const MANAGER: &str = "systemd";

/// What the unit of each of lemonfiber's commands begins with.
const UNITS: &str = "lemonfiber-";

/// What a unit that runs a command ends in.
const SERVICE: &str = ".service";

/// How long a command asked to end is given before systemd ends it: a guard that hangs is
/// off for no longer than this while it is started again.
const ENDS_WITHIN: &str = "TimeoutStopSec=10";

/// What `systemctl is-active` says about a unit it is running.
const ACTIVE: &str = "active";

/// What it says about a unit whose run ended in a failure.
const FAILED: &str = "failed";

/// What it says about a unit whose run is over, or is ending.
const OVER: [&str; 2] = ["inactive", "deactivating"];

/// The key naming what a unit runs.
const RUNS: &str = "ExecStart=";

/// The key naming where it writes, and the way a file is named after it.
const WRITES: &str = "StandardOutput=";

/// How systemd is told to append to a file rather than take over one.
const APPEND: &str = "append:";

/// Why a definition holding a control character is not written.
const UNREPRESENTABLE: &str =
    "a value in it holds a line break or another control character, which a unit cannot carry";

/// A user service, written into a directory and managed through `systemctl`.
pub struct Systemd {
    units: PathBuf,
    runner: Arc<dyn Runner>,
}

impl Systemd {
    /// Units kept in this directory, managed by running programs through this runner.
    #[must_use]
    pub const fn over(units: PathBuf, runner: Arc<dyn Runner>) -> Self {
        Self { units, runner }
    }

    /// The unit systemd knows one of lemonfiber's commands by.
    fn unit(name: &str) -> String {
        format!("{UNITS}{name}{SERVICE}")
    }

    /// The timer that starts that unit, for a command started on a clock.
    fn timer(name: &str) -> String {
        format!("lemonfiber-{name}.timer")
    }

    /// Where that unit's definition is written.
    fn at(&self, name: &str) -> PathBuf {
        self.units.join(Self::unit(name))
    }

    /// Where that unit's timer is written.
    fn timer_at(&self, name: &str) -> PathBuf {
        self.units.join(Self::timer(name))
    }

    /// The unit systemd is told to enable and asked about: the timer, where one is written.
    fn enabled(&self, name: &str) -> String {
        if definition(&self.timer_at(name)).is_some() {
            Self::timer(name)
        } else {
            Self::unit(name)
        }
    }

    /// Run a program, or nothing where it could not be run at all.
    async fn spoke(&self, argv: &[&str]) -> Option<Output> {
        let argv: Vec<String> = argv.iter().map(|word| (*word).to_owned()).collect();
        self.runner.run(&argv).await.ok()
    }

    /// Tell systemd to re-read what is on disk.
    async fn reread(&self) {
        let _ = self.spoke(&["systemctl", "--user", "daemon-reload"]).await;
    }

    /// What systemd says about a unit it may or may not be running.
    ///
    /// Read from what it wrote rather than from how it exited: `is-active`
    /// answers a question by its exit status, so a unit that is merely not
    /// running looks exactly like a systemd that could not be asked.
    async fn says(&self, name: &str) -> Standing {
        match self.word(name).await.as_deref() {
            Some(ACTIVE) => Standing::Running,
            Some(FAILED | "activating") => Standing::Stopped,
            Some(word) if OVER.contains(&word) => Standing::Stopped,
            _ => Standing::Unsaid,
        }
    }

    /// The one word systemd has for a unit, or nothing where it could not be asked.
    async fn word(&self, name: &str) -> Option<String> {
        let unit = self.enabled(name);
        self.spoke(&["systemctl", "--user", "is-active", &unit])
            .await
            .map(|output| output.stdout.trim().to_owned())
    }

    /// Whether the unit just started did, where `ends` is whether it may be over already with
    /// its work done. One that failed did not, and one systemd says nothing of is taken to have.
    async fn started(&self, name: &str, ends: bool) -> bool {
        match self.word(name).await.as_deref() {
            Some(FAILED) => false,
            Some(word) if OVER.contains(&word) => ends,
            _ => true,
        }
    }
}

/// The unit systemd reads, one value to a line so it can be read back.
fn written(hosted: &Hosted) -> String {
    let out = specified(&hosted.output.to_string_lossy());
    let runs: Vec<String> = std::iter::once(hosted.program.to_string_lossy().into_owned())
        .chain(hosted.arguments.iter().cloned())
        .map(|word| quoting(&word))
        .collect();
    let runs = runs.join(" ");
    let about = specified(&hosted.about);
    let (kind, install) = match hosted.cadence {
        Cadence::Kept => ("simple", "\n[Install]\nWantedBy=default.target\n"),
        Cadence::Minutely => ("oneshot", ""),
    };
    format!(
        "[Unit]\n\
         Description=lemonfiber: {about}\n\
         \n\
         [Service]\n\
         Type={kind}\n\
         {RUNS}{runs}\n\
         Restart=no\n\
         {ENDS_WITHIN}\n\
         {WRITES}{APPEND}{out}\n\
         StandardError={APPEND}{out}\n\
         {install}"
    )
}

/// The timer that starts a command at the start of every minute.
fn timed(hosted: &Hosted) -> String {
    let about = specified(&hosted.about);
    format!(
        "[Unit]\n\
         Description=lemonfiber: {about}\n\
         \n\
         [Timer]\n\
         OnCalendar=minutely\n\
         AccuracySec=1s\n\
         \n\
         [Install]\n\
         WantedBy=timers.target\n"
    )
}

/// Whether every value the unit would carry can be carried by one line of it.
///
/// A unit is read a line at a time, so a line break inside a value ends it and starts
/// a directive of the value's choosing — an `ExecStartPre=` that runs before the
/// command, or a section header that moves everything after it. No escape inside a
/// quoted word stops that, so a value holding one is refused rather than written.
fn representable(hosted: &Hosted) -> bool {
    std::iter::once(hosted.program.to_string_lossy())
        .chain(std::iter::once(hosted.output.to_string_lossy()))
        .chain(hosted.arguments.iter().map(|word| word.as_str().into()))
        .chain(std::iter::once(hosted.about.as_str().into()))
        .all(|value| !value.chars().any(char::is_control))
}

/// A value with the specifier sign doubled, which systemd expands in every value it
/// reads — the description, the command and the path it writes to alike.
fn specified(value: &str) -> String {
    value.replace('%', "%%")
}

/// One argument as systemd reads them: quoted, with the two characters it escapes
/// escaped, the specifier sign doubled, and the dollar sign doubled so it is not read
/// as the start of a variable.
fn quoting(word: &str) -> String {
    format!(
        "\"{}\"",
        specified(&word.replace('\\', "\\\\").replace('"', "\\\"")).replace('$', "$$")
    )
}

/// A value read back out of a unit, with the specifier sign single again.
fn unspecified(value: &str) -> String {
    value.replace("%%", "%")
}

/// The arguments of a quoted command line, with those escapes taken back out.
fn quoted(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut word = String::new();
    let mut inside = false;
    let mut escaping = false;
    for letter in line.chars() {
        if escaping {
            word.push(letter);
            escaping = false;
        } else if letter == '\\' {
            escaping = true;
        } else if letter == '"' {
            if inside {
                found.push(unspecified(&std::mem::take(&mut word)).replace("$$", "$"));
            }
            inside = !inside;
        } else if inside {
            word.push(letter);
        }
    }
    found
}

#[async_trait]
impl Host for Systemd {
    fn manager(&self) -> Manager {
        Manager::Systemd
    }

    async fn place(&self, hosted: &Hosted) -> Result<Placed, Failure> {
        placed(self, hosted).await
    }

    async fn standing(&self, name: &str) -> Result<Held, Failure> {
        standing_of(self, name).await
    }

    async fn installed(&self) -> Result<Vec<String>, Failure> {
        super::names(MANAGER, &self.units, UNITS, SERVICE)
    }

    async fn withdraw(&self, name: &str) -> Result<Vec<PathBuf>, Failure> {
        withdrawn(self, name).await
    }
}

/// Write the unit, enable and start it, and where that refuses, put back what was installed
/// under the name before and start it, or take the unit away where nothing was.
async fn placed(systemd: &Systemd, hosted: &Hosted) -> Result<Placed, Failure> {
    let at = systemd.at(&hosted.name);
    if !representable(hosted) {
        return Err(Failure::Unwritable {
            at,
            reason: UNREPRESENTABLE.to_owned(),
        });
    }
    let timer = systemd.timer_at(&hosted.name);
    let (former, former_timer) = (definition(&at), definition(&timer));
    put(&at, &written(hosted))?;
    if hosted.cadence == Cadence::Minutely {
        if let Err(failure) = put(&timer, &timed(hosted)) {
            put_back(&at, former.as_deref());
            return Err(failure);
        }
    }
    systemd.reread().await;
    let unit = systemd.enabled(&hosted.name);
    // Restarted rather than started: starting a unit that runs leaves it running, and what
    // is installed again is to be what was just written.
    for act in ["enable", "restart"] {
        let told = systemd.spoke(&["systemctl", "--user", act, &unit]).await;
        let refusal = match told {
            Some(output) if output.succeeded() => continue,
            Some(output) => complaint(&output),
            None => "systemctl could not be run".to_owned(),
        };
        let _ = systemd
            .spoke(&["systemctl", "--user", "disable", "--now", &unit])
            .await;
        let stands = put_back(&at, former.as_deref());
        put_back(&timer, former_timer.as_deref());
        systemd.reread().await;
        if stands {
            let unit = systemd.enabled(&hosted.name);
            for act in ["enable", "restart"] {
                let _ = systemd.spoke(&["systemctl", "--user", act, &unit]).await;
            }
        }
        return Err(refused(&refusal));
    }
    Ok(Placed {
        definition: at,
        started: systemd.started(&hosted.name, hosted.ends).await,
    })
}

/// What the unit on disk says, and what systemd says about it.
async fn standing_of(systemd: &Systemd, name: &str) -> Result<Held, Failure> {
    let at = systemd.at(name);
    let Some(text) = definition(&at) else {
        return Ok(Held::absent());
    };
    let arguments = after(&text, RUNS)
        .map(|line| quoted(&line))
        .unwrap_or_default();
    Ok(Held {
        standing: systemd.says(name).await,
        definition: Some(at),
        program: arguments.first().map(|at| Program {
            at: PathBuf::from(at),
            present: Path::new(at).exists(),
        }),
        runs: (!arguments.is_empty()).then(|| line(&arguments, HostOs::Linux)),
        arguments: arguments.into_iter().skip(1).collect(),
        output: after(&text, WRITES).and_then(|value| {
            value
                .strip_prefix(APPEND)
                .map(|path| PathBuf::from(unspecified(path)))
        }),
    })
}

/// Disable and stop it and remove the unit, refusing while it is still running.
async fn withdrawn(systemd: &Systemd, name: &str) -> Result<Vec<PathBuf>, Failure> {
    let at = systemd.at(name);
    if definition(&at).is_none() {
        return Ok(Vec::new());
    }
    let unit = systemd.enabled(name);
    let _ = systemd
        .spoke(&["systemctl", "--user", "disable", "--now", &unit])
        .await;
    if matches!(systemd.says(name).await, Standing::Running) {
        return Err(refused("it is still running"));
    }
    let timer = systemd.timer_at(name);
    let mut removed = Vec::new();
    if definition(&timer).is_some() {
        take(&timer)?;
        removed.push(timer);
    }
    take(&at)?;
    removed.push(at);
    systemd.reread().await;
    Ok(removed)
}

/// A refusal in systemd's name.
fn refused(reason: &str) -> Failure {
    Failure::Refused {
        manager: MANAGER,
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests;
