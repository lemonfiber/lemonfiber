//! Constructing the Compose invocation, and nothing else.
//!
//! [`build`] is a pure function over a plan, the settings and the environment.
//! It does not spawn anything, which is what lets every form on every platform
//! be covered by golden files with no daemon present — and it is why a rehearsal
//! and a real run cannot disagree, because they are the same function and the
//! rehearsal simply declines to hand the result to a process.
//!
//! Profiles arrive already resolved and narrowed. Nothing here knows what a
//! service is.

use std::collections::BTreeSet;
use std::path::Path;

use crate::config::Settings;
use crate::platform::Environment;

use super::closure::Plan;

/// What only a start tells Compose: to leave what it starts running.
const STARTING: &str = "--detach";

/// What to do with the profiles in a plan.
///
/// Every variant changes something. Reading what is running — state, stats,
/// logs — goes through the Engine API instead, because observation is streamed
/// and cheap there and spawning a process once a second to watch nineteen
/// services would be both wasteful and visibly jittery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Start, detached.
    Up,
    /// Start named services, detached, leaving the rest alone.
    Start(Vec<String>),
    /// Stop and remove.
    Down,
    /// Stop named services without removing them, leaving the rest alone.
    Stop(Vec<String>),
    /// Stop named services and remove their containers, leaving the rest alone.
    ///
    /// Apart from [`Self::Down`], which takes the whole project with it, and apart
    /// from [`Self::Stop`], which leaves a stopped container where it was. This is
    /// what a removal reaches for before it writes the project again: the entry that
    /// declared the service is about to go, and a container Compose no longer knows
    /// about is one nothing will ever take down.
    Remove(Vec<String>),
    /// Create the containers named services are missing, starting none.
    Create(Vec<String>),
    /// Create the containers of named services again, starting none: Compose hands each volume
    /// nobody named of the container that goes to the one that comes.
    Renew(Vec<String>),
    /// Restart named services, leaving the rest alone.
    Restart(Vec<String>),
    /// Fetch newer images without applying them, for named services or, where none
    /// are named, for the whole project.
    Pull(Vec<String>),
    /// Run one service to completion in a container of its own, removed once it exits,
    /// starting nothing it depends on.
    Once(String),
    /// Resolve the project and print it, changing nothing.
    Config,
}

impl Action {
    /// What this action is called, for reporting it back.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Up | Self::Start(_) | Self::Renew(_) => "up",
            Self::Down => "down",
            Self::Stop(_) => "stop",
            Self::Remove(_) => "rm",
            Self::Create(_) => "create",
            Self::Restart(_) => "restart",
            Self::Pull(_) => "pull",
            Self::Once(_) => "run",
            Self::Config => "config",
        }
    }

    /// The Compose subcommand and its own arguments.
    ///
    /// `registry` is whether this operator allows images to be fetched. Where they
    /// do not, a start is told never to pull rather than being left to Compose's
    /// default of fetching whatever is missing — the setting has to reach the one
    /// command that would otherwise do it silently, or it is a setting that means
    /// nothing. A start creates only the containers that are missing: lemonfiber takes
    /// away first each one it creates again.
    pub(crate) fn argv(&self, registry: bool) -> Vec<String> {
        let creating = |words: &[&str]| {
            let mut argv: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            argv.push("--no-recreate".to_owned());
            if !registry {
                argv.push("--pull".to_owned());
                argv.push("never".to_owned());
            }
            argv
        };
        let starting = || creating(&["up", STARTING]);
        match self {
            Self::Up => starting(),
            Self::Start(services) => fenced(starting(), services),
            Self::Down => vec!["down".to_owned()],
            Self::Stop(services) => fenced(vec!["stop".to_owned()], services),
            // `--stop` because a running container cannot be removed, and `--force`
            // because the question it would otherwise ask is put to a terminal nobody
            // is watching — this runs inside an install that is already failing.
            Self::Remove(services) => fenced(
                vec!["rm".to_owned(), "--force".to_owned(), "--stop".to_owned()],
                services,
            ),
            Self::Create(services) => fenced(creating(&["create"]), services),
            Self::Renew(services) => {
                let mut argv = ["up", "--no-start", "--no-deps", "--force-recreate"]
                    .map(str::to_owned)
                    .to_vec();
                if !registry {
                    argv.push("--pull".to_owned());
                    argv.push("never".to_owned());
                }
                fenced(argv, services)
            }
            Self::Restart(services) => fenced(vec!["restart".to_owned()], services),
            Self::Pull(services) => fenced(vec!["pull".to_owned()], services),
            Self::Once(service) => {
                let mut argv = vec![
                    "run".to_owned(),
                    "--rm".to_owned(),
                    "--no-deps".to_owned(),
                    "--no-TTY".to_owned(),
                ];
                if !registry {
                    argv.push("--pull".to_owned());
                    argv.push("never".to_owned());
                }
                fenced(argv, std::slice::from_ref(service))
            }
            Self::Config => vec!["config".to_owned()],
        }
    }
}

/// A Compose invocation aimed at named services, or at the whole project where none
/// are named.
///
/// Starting, stopping, restarting and fetching differ in the words in front and in
/// nothing else, and the part that is easy to get wrong is shared: a `--` fences the service
/// names off from option parsing, so one that begins with a dash is treated as a name
/// and not as a flag.
fn fenced(mut argv: Vec<String>, services: &[String]) -> Vec<String> {
    if !services.is_empty() {
        argv.push("--".to_owned());
        argv.extend(services.iter().cloned());
    }
    argv
}

/// Build the argument vector for a Compose invocation.
///
/// `stack` is the project directory: Compose resolves every relative path in the
/// generated project against it, and reads the project from [`crate::project::FILE`]
/// beneath it. The operator's own overlays are layered after it, so they win.
///
/// `environment` does not currently change the result. It is an argument rather
/// than something to add later because the first thing that depends on it
/// should not also be the change that threads it through every call site.
#[must_use]
pub fn build(
    plan: &Plan,
    settings: &Settings,
    stack: &Path,
    action: &Action,
    environment: Environment,
) -> Vec<String> {
    let _ = environment;

    // The endpoint is named on the invocation rather than left to whatever the shell
    // exported. Compose is a subprocess and would inherit the environment, which is
    // how it came to obey a remote context that the Engine API client silently
    // ignored — the writes went to the server and the reads came from the laptop.
    // Naming it here means both halves read the same field of the same settings, so
    // there is no arrangement of environment and configuration that can separate
    // them. Nothing is added where nothing was chosen, because a guessed endpoint
    // would override the machine's own conventions with this build's idea of them.
    let mut argv = settings.docker.command();

    argv.push("compose".to_owned());

    argv.push("--project-name".to_owned());
    argv.push(settings.project.clone());

    argv.push("--project-directory".to_owned());
    argv.push(stack.display().to_string());

    argv.push("--file".to_owned());
    argv.push(stack.join(crate::project::FILE).display().to_string());

    if matches!(
        action,
        Action::Up | Action::Start(_) | Action::Create(_) | Action::Renew(_)
    ) {
        argv.push("--file".to_owned());
        argv.push(stack.join(crate::project::LABELS).display().to_string());
    }

    for overlay in &settings.overlays {
        argv.push("--file".to_owned());
        argv.push(overlay.display().to_string());
    }

    // Sorted, because the plan holds an ordered set: the same request must
    // produce the same command, or golden files test nothing and a cached
    // Compose project churns for no reason.
    for profile in &plan.profiles {
        argv.push("--profile".to_owned());
        argv.push(profile.clone());
    }

    argv.extend(action.argv(settings.reaching.allows(crate::config::REACH_REGISTRY_KEY)));
    argv
}

/// `argv` with the project read from `files` alone, in their order.
pub(crate) fn read_from(argv: Vec<String>, files: &[String]) -> Vec<String> {
    let mut words = argv.into_iter();
    let mut files = files.iter();
    let mut read = Vec::new();
    while let Some(word) = words.next() {
        if word == "--file" {
            words.next();
            let given = files.by_ref();
            read.extend(given.flat_map(|file| ["--file".to_owned(), file.clone()]));
        } else {
            read.push(word);
        }
    }
    read
}

/// The services `command`, one [`build`] made, names, where it is a start: none where it starts
/// every service of the profiles it turns on. Nothing where it is another command.
pub(crate) fn started(command: &[String]) -> Option<&[String]> {
    command.iter().position(|word| word == STARTING)?;
    let fence = command.iter().position(|word| word == "--");
    Some(fence.map_or(&[], |at| command.get(at + 1..).unwrap_or_default()))
}

/// The profiles `command`, one [`build`] made, turns on.
pub(crate) fn profiles(command: &[String]) -> BTreeSet<String> {
    command
        .windows(2)
        .filter_map(|pair| match pair {
            [word, profile] if word == "--profile" => Some(profile.clone()),
            _ => None,
        })
        .collect()
}

/// `command`, a start [`build`] made, naming `services` in place of what it names; where there
/// are none, the same command only read, which starts nothing.
pub(crate) fn naming(command: &[String], services: &[String]) -> Vec<String> {
    let words = command.iter().take_while(|word| *word != "--").cloned();
    if services.is_empty() {
        let read = ["config", "--quiet"].map(str::to_owned);
        return words.take_while(|word| word != "up").chain(read).collect();
    }
    fenced(words.collect(), services)
}

#[cfg(test)]
mod tests;
