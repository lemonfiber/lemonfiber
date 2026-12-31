//! Git, run against a repository somebody else controls.
//!
//! Every git command lemonfiber runs on a plugin's source goes through here, so what
//! git is allowed to do with that repository is settled in one place rather than at
//! each call. Three things are settled.
//!
//! **No git configuration but what is passed here is read.** The system and global files can
//! carry a credential helper, a large-file filter that fetches from any address a
//! repository's attributes name, a filesystem monitor that runs a program, or an
//! `insteadOf` that sends the fetch somewhere else. None of that was chosen for a
//! stranger's repository, so neither file is read, and what git needs is set here. Nor is
//! that of a repository the directory lemonfiber was started in belongs to: every call names
//! the [`Place`] it runs in, which is a checkout of lemonfiber's own or no repository at all.
//!
//! **Nothing of this run's environment reaches it but what is named here.** A `GIT_DIR` left
//! set moves the repository elsewhere, and in a home directory the transport finds a `.netrc`
//! whose password it sends to the host that asks. So git is started with an environment made
//! here, whose home is a directory made new and empty for that call. Of this run's own it is
//! given where programs are, what Windows needs to start one, and the proxy this machine
//! reaches the internet through, each by name.
//!
//! **Nothing waits on a person or on a host that does not answer.** A repository that
//! went private makes git ask for a password, and git asks the terminal directly
//! rather than through what it was handed, so the asking is switched off and fails at
//! once. Every command has a deadline, and a command past it is ended rather than left
//! running.
//!
//! **Only https is spoken, no redirect is followed, and a link is checked out as a
//! file.** Every other transport is refused by git itself, whatever the address says; a
//! source that answers with somewhere else is not followed there; and a link in the
//! repository becomes a small file holding its target, so nothing read out of a
//! checkout can reach a file outside it.

use std::path::Path;
use std::time::Duration;

use crate::app::Ctx;
use crate::plugin::program::Throwaway;
use crate::ports::process::Environment;

/// How long asking a source which commit a name points at may take.
///
/// A listing is one small exchange, so a host that has not answered in this time is
/// not going to.
pub(crate) const ASKING: Duration = Duration::from_secs(30);

/// How long one step of fetching a commit may take.
///
/// A fetch carries a whole tree at one commit, which on a slow link is the longest
/// thing git is asked to do here; this is room for that and a bound on a source that
/// keeps sending.
pub(crate) const FETCHING: Duration = Duration::from_secs(120);

/// How many sources are asked at once when every installed plugin's is.
///
/// Enough that one slow host does not hold the rest back, and few enough that a
/// machine with many plugins does not open a connection to every host in one moment.
pub(crate) const AT_ONCE: usize = 4;

/// Where a command runs, which decides what repository's configuration git reads.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Place<'a> {
    /// In no repository: git is told of none, and started in the directory files that are taken
    /// away again are made in.
    Nowhere,
    /// In this checkout, which lemonfiber made and nobody else can enter.
    Checkout(&'a Path),
}

impl Place<'_> {
    /// What git is told ahead of what is asked, so that it runs there and nowhere else.
    fn told(self) -> Vec<String> {
        let within = |at: &Path| vec!["-C".to_owned(), at.display().to_string()];
        match self {
            Self::Nowhere => {
                let mut told = within(&lemonfiber_platform::beneath::temporary());
                told.push("--git-dir=/dev/null".to_owned());
                told
            }
            Self::Checkout(at) => within(at),
        }
    }
}

/// The configuration every command is run under, as `-c` pairs.
///
/// Hooks off, so nothing in the repository runs; links checked out as files; no
/// filesystem monitor, which is a program git would start; no attributes of this account's own,
/// which name filters; no program asked for a password; https as the one
/// transport, which also refuses `file`, `ext` and every other git would otherwise
/// follow an address to; and no redirect followed, so the host a source was checked
/// for is the host it is fetched from.
const SETTINGS: [&str; 8] = [
    "core.hooksPath=/dev/null",
    "core.symlinks=false",
    "core.fsmonitor=false",
    "core.attributesFile=/dev/null",
    "credential.helper=",
    "protocol.allow=never",
    "protocol.https.allow=always",
    "http.followRedirects=false",
];

/// What every command's environment sets beside its home.
///
/// The system and global configuration files unread, configuration passed through the environment
/// emptied, a new repository made from no template, every way of asking for a password switched
/// off, and a large-file filter left unrun should one be configured anywhere git still looks.
const ENVIRONMENT: [(&str, &str); 8] = [
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_COUNT", "0"),
    ("GIT_TEMPLATE_DIR", ""),
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GIT_ASKPASS", ""),
    ("SSH_ASKPASS", ""),
    ("GIT_LFS_SKIP_SMUDGE", "1"),
];

/// Every name a program looks for somebody's own files by, each set to the home made for the call.
const HOMES: [&str; 3] = ["HOME", "USERPROFILE", "XDG_CONFIG_HOME"];

/// What every command is given of this run's own environment: where programs are, what Windows
/// needs to start one, and the proxy the internet is reached through.
const PASSED: [&str; 18] = [
    "PATH",
    "PATHEXT",
    "SYSTEMROOT",
    "SYSTEMDRIVE",
    "WINDIR",
    "COMSPEC",
    "TEMP",
    "TMP",
    "http_proxy",
    "https_proxy",
    "HTTPS_PROXY",
    "all_proxy",
    "ALL_PROXY",
    "no_proxy",
    "NO_PROXY",
    "HTTP_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
];

/// The whole command for `args`: git, every setting, `pin` where the addresses a source was
/// checked for are held to, where it runs, then what was asked.
#[must_use]
pub(super) fn command(place: Place<'_>, pin: Option<&str>, args: &[&str]) -> Vec<String> {
    let mut command = vec!["git".to_owned()];
    for setting in SETTINGS.into_iter().chain(pin) {
        command.push("-c".to_owned());
        command.push(setting.to_owned());
    }
    command.extend(place.told());
    command.extend(args.iter().map(|arg| (*arg).to_owned()));
    command
}

/// The whole environment [`command`] is run with, at home in `home`.
#[must_use]
pub(super) fn environment(home: &Path) -> Environment {
    let set = |(name, value): (&str, &str)| (name.to_owned(), value.to_owned());
    let home = home.display().to_string();
    let homes = HOMES.map(|name| (name, home.as_str()));
    Environment {
        set: ENVIRONMENT.into_iter().chain(homes).map(set).collect(),
        passed: PASSED.to_vec(),
    }
}

/// Run git on a plugin's source in `place`, held to the addresses it was checked for where
/// `pin` names them, and hand back what it wrote, or why it did not finish.
///
/// # Errors
///
/// Where no home could be made for it, where git could not be started, where it ran past
/// `within`, and where it exited otherwise than cleanly, with the last line it wrote to say why.
pub(crate) async fn run(
    ctx: &Ctx,
    (place, pin): (Place<'_>, Option<&str>),
    args: &[&str],
    within: Duration,
) -> Result<String, String> {
    let command = command(place, pin, args);
    let home = Throwaway::of(None, ctx.seams.random.as_ref())?;
    let environment = environment(home.path());
    let ran = tokio::time::timeout(within, ctx.seams.runner.run_with(&command, &environment))
        .await
        .map_err(|_| overdue(within))?;
    let output = ran.map_err(|failure| failure.to_string())?;
    if output.succeeded() {
        return Ok(output.stdout);
    }
    let said = output.stderr.trim();
    Err(said
        .lines()
        .last()
        .unwrap_or("git gave no reason")
        .to_owned())
}

/// Said where git ran past its deadline.
fn overdue(within: Duration) -> String {
    format!(
        "git did not finish within {} seconds, so it was stopped",
        within.as_secs()
    )
}

#[cfg(test)]
mod tests;
