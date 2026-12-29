//! Where this machine keeps lemonfiber's files, and the capabilities a run holds.
//!
//! Resolving a home directory and reading the settings out of it are the two
//! things every command needs before it can do anything, and both depend on the
//! machine rather than on what was asked. Kept together, and away from the
//! dispatcher, because that is the seam a test cannot cross.
//!
//! Both directories can be named instead of resolved, which is what `--config-dir`
//! and `--data-dir` are for: a second instance on one machine, an install on a
//! removable disk, or a machine whose home directory this program cannot work out at
//! all. The platform is asked only for whichever half was not named.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser as _;
use lemonfiber_adapters::{Launchd, Systemd, TaskScheduler, Unhosted};
use lemonfiber_core::acknowledged::Acknowledged;
use lemonfiber_core::app::{answering, Ctx, STARTS_WITHIN};
use lemonfiber_core::archive::Archiving;
use lemonfiber_core::config::paths::Paths;
use lemonfiber_core::config::{Settings, Surroundings};
use lemonfiber_core::contained::MOUNT_TABLE;
use lemonfiber_core::platform::HOST_OS;
use lemonfiber_core::ports::hosting::Manager;
use lemonfiber_core::ports::{Host, Narrator, Runner};
use lemonfiber_core::stack::Source;
use lemonfiber_core::PRODUCT;
use tokio::runtime::Handle;

use lemonfiber::carried::STACK;
use lemonfiber::cli::{Cli, Request};

use crate::engine::Narrating;
use crate::exit::complain;
use crate::say::complain;

/// The context what was typed is carried out in, as [`beginning`] reaches it.
///
/// # Errors
///
/// As [`beginning`]'s.
pub(crate) async fn begun(cli: &mut Cli) -> Result<Ctx, ExitCode> {
    let goes_on = !cli.dry_run && cli.command.as_ref().is_some_and(Request::goes_on);
    beginning(cli.stack_dir.take(), (cli.dry_run, cli.force), goes_on).await
}

/// The context a run over `stack_dir` is carried out in, once the settings answer. One that
/// `goes_on` for as long as it is left waits for them; any other gives up and says that they do
/// not.
///
/// # Errors
///
/// The code the run ends with, where they do not answer and it is not to wait.
pub(crate) async fn beginning(
    stack_dir: Option<PathBuf>,
    (dry_run, force): (bool, bool),
    goes_on: bool,
) -> Result<Ctx, ExitCode> {
    let at = Handle::current();
    let reading = move || at.block_on(context(stack_dir, dry_run, force));
    let env = here().map(|paths| paths.env_file());
    let narrator: &dyn Narrator = if goes_on { &Narrating } else { &Beside };
    let within = (!goes_on).then_some(STARTS_WITHIN);
    answering(env.as_deref(), narrator, within, reading)
        .await
        .map_err(|problem| complain(&problem))
}

/// Says a wait beside the answer rather than in it: on standard error, so whatever reads the
/// answer reads nothing else.
struct Beside;

#[async_trait::async_trait]
impl Narrator for Beside {
    async fn say(&self, said: &str) {
        complain!("{said}");
    }
}

/// Everything a command needs that the command itself does not carry.
async fn context(stack_dir: Option<PathBuf>, dry_run: bool, force: bool) -> Ctx {
    // The path outlives the process, and `Source` is Copy so it can be handed
    // around freely; leaking one allocation at startup buys both.
    let stack = match stack_dir {
        Some(path) => Source::External(Box::leak(path.into_boxed_path())),
        None => Source::Embedded(&STACK),
    };

    let settings = read_settings(None);
    // Settled here rather than at each of the surfaces that explains something,
    // because it is a property of the run: the two places that build a context are
    // the only two that could be told, and neither can then be told wrong.
    crate::render::glossary::settle(settings.explanations);
    // And what this operator has already gone and found out about, so a report names
    // those words rather than teaching them again.
    crate::render::glossary::settle_known(here().map_or_else(Acknowledged::default, |paths| {
        Acknowledged::at(&paths.acknowledged())
    }));
    // And which machine this run is about, before it does anything. Settled here
    // because this is where the one answer for the run already lives: everything
    // below reads it off the settings rather than asking the environment again.
    crate::render::host::settle(&settings);

    // Docker Engine and Docker Desktop are told apart by where the engine was found,
    // which the settings already carry.
    let environment = settings.environment();

    // Every engine seam is built from the one resolved target the settings carry,
    // which is the same field the Compose invocation is built from. That is the whole
    // of what stops the reads and the writes reaching different machines: there is no
    // second place to resolve one.
    let reaching = lemonfiber_adapters::live_reaching(&settings.docker);
    let runner: Arc<dyn Runner> = Arc::clone(&reaching.runner);
    let ctx = Ctx::new(reaching, stack, settings, environment)
        // Which service manager this machine has is decided from the target it was
        // built for and handed in, so the core asks a port rather than the operating
        // system — and a machine whose home directory cannot be found hosts nothing
        // rather than writing a definition into a directory nothing could later find
        // to remove.
        .with_hosting(manager(&runner))
        // A wait says what it is waiting for, and this is where those words go on a
        // terminal. The web surface replaces it with one that says them on the stream
        // a browser holds open, which is the only reason this is a value rather than
        // a call from inside the wait.
        .with_narrator(Arc::new(crate::engine::Narrating))
        .with_listening(Arc::new(crate::listening::Sockets));

    // Where archives are kept, and what packs them. The packing lives in this
    // crate because the crate that reasons about backups keeps no dependency on
    // how a `.tar.gz` is written, so this is the one place the two meet. Absent
    // where this machine would not say where its own files go, which is the same
    // absence every other reader of `here` handles.
    let ctx = match here() {
        None => ctx,
        Some(paths) => ctx
            // What left this machine is written down where this machine keeps its
            // files, which only the edge knows. A run that cannot be told where
            // that is records nothing rather than guessing at a directory.
            .recording_at(paths.outbound())
            .with_archives(Archiving {
                paths,
                vault: Arc::new(lemonfiber::archive::Tar),
            }),
    };

    // A rehearsal takes nothing, so the two never both apply — but a rehearsal that
    // was also asked to force is a rehearsal, because the harmless reading of an
    // ambiguous pair of flags is the one to take.
    let mut ctx = if dry_run {
        ctx.rehearsing()
    } else if force {
        ctx.forcing()
    } else {
        ctx
    };
    ctx.filed().await;
    ctx.settings = read_settings(Some(&ctx));
    ctx.surrounded_by(surroundings(here().as_ref()))
}

/// This operator's home directory, where the platform will say.
///
/// Its own function rather than a line in the settings, because the strategy it asks
/// has to be brought into scope and doing that inside the record would import a name
/// for the whole of it.
fn home_directory() -> Option<PathBuf> {
    use etcetera::BaseStrategy as _;

    Some(
        etcetera::choose_base_strategy()
            .ok()?
            .home_dir()
            .to_path_buf(),
    )
}

/// This machine's own service manager, reached where it keeps its definitions.
///
/// The directories are the platforms' own rather than lemonfiber's: a launch agent
/// is only loaded from `~/Library/LaunchAgents`, and a user unit only from the XDG
/// configuration directory, so neither is somewhere this program gets to choose.
fn manager(runner: &Arc<dyn Runner>) -> Arc<dyn Host> {
    use etcetera::BaseStrategy as _;

    let Ok(strategy) = etcetera::choose_base_strategy() else {
        return Arc::new(Unhosted);
    };
    match Manager::on(HOST_OS) {
        Manager::Launchd => Arc::new(Launchd::over(
            strategy.home_dir().join("Library/LaunchAgents"),
            Arc::clone(runner),
        )),
        Manager::Systemd => Arc::new(Systemd::over(
            strategy.config_dir().join("systemd/user"),
            Arc::clone(runner),
        )),
        Manager::TaskScheduler => Arc::new(TaskScheduler::over(
            strategy.data_dir().join("lemonfiber/tasks"),
            Arc::clone(runner),
        )),
        Manager::Unsupported => Arc::new(Unhosted),
    }
}

/// The operator's settings, read from their file as it stands now, with what the stores
/// `run` reads hold for each name a setting or a secret was read into, and nothing for
/// those names where there is no run to read them for yet.
///
/// What a run starts from. Every command it carries out reads them again as it begins,
/// from the same [`surroundings`].
pub(crate) fn read_settings(run: Option<&Ctx>) -> Settings {
    settings_at(run, here().as_ref())
}

/// The settings kept beneath `paths`, the run's own records laid over the file's where
/// `run` is given: what a run that has just written its settings there reads them back from.
pub(crate) fn settings_at(run: Option<&Ctx>, paths: Option<&Paths>) -> Settings {
    Settings::read(run, &surroundings(paths))
}

/// What only this program knows about where it runs, with lemonfiber's own files kept
/// beneath `paths`.
fn surroundings(paths: Option<&Paths>) -> Surroundings {
    Surroundings {
        paths: paths.cloned(),
        program: std::env::current_exe().ok(),
        home: home_directory(),
        docker: lemonfiber_adapters::docker_target(),
        host_locale: std::env::var(lemonfiber_core::locale::HOST).ok(),
        mounts: std::fs::read_to_string(MOUNT_TABLE).ok(),
    }
}

/// Record that a word has been gone and found out about.
///
/// Beside where the record is read, because both answer the same question about
/// where this machine keeps its files.
///
/// Best effort and silent: the answer has already been given, and a record that
/// could not be written costs one repeated explanation rather than anything the
/// operator needs telling about now. Written only where it actually changed, so
/// asking about the same word twice touches nothing.
///
/// A rehearsal writes nothing, which this is not exempt from.
pub(crate) fn remember(words: &[&str], rehearsing: bool) {
    if rehearsing {
        return;
    }
    let Some(paths) = here() else {
        return;
    };
    let path = paths.acknowledged();
    let mut known = Acknowledged::at(&path);
    // Read and written once however many words were opened at a time, which is what
    // a pane does — the file is small, but a screenful of separate rewrites is a
    // screenful of chances for two of them to lose each other's.
    // Every word is taken, and `|=` is what says so: `any` and `fold` with `||`
    // both short-circuit, so a screenful would record its first new word and
    // silently drop the rest. Clippy suggests `any` here and is wrong, because it
    // cannot see that taking a word is what changes the record.
    let mut changed = false;
    for word in words {
        changed |= known.take(word);
    }
    if !changed {
        return;
    }
    if let Some(text) = known.to_json() {
        let _ = std::fs::write(&path, text);
    }
}

/// The two base directories lemonfiber's own files sit beneath, where the operator
/// named one instead of the platform's.
///
/// The pair rather than one directory, because the two mean different things to the
/// operating system and to whoever backs this machine up: configuration is small and
/// worth keeping, and the data directory holds what can be made again. An escape
/// hatch that collapsed them would make the distinction unavailable to anybody who
/// took it.
#[derive(Debug)]
struct Roots {
    /// Where configuration goes, instead of the directory this platform names.
    config: Option<PathBuf>,
    /// Where regenerable data goes, instead of the directory this platform names.
    data: Option<PathBuf>,
    /// The stack directory operated, instead of the stack this build carries.
    stack: Option<PathBuf>,
}

impl Roots {
    /// These directories as the flags that name them, each path as a shell hands it back in
    /// one piece, with a space after each; nothing where none was given.
    fn flags(&self) -> String {
        let named = [
            ("--config-dir", &self.config),
            ("--data-dir", &self.data),
            ("--stack-dir", &self.stack),
        ];
        let mut flags = String::new();
        for (flag, given) in named {
            if let Some(given) = given {
                let path: PathBuf = given.components().collect();
                let path = crate::render::typed(&path.to_string_lossy());
                flags.extend([flag, " ", &path, " "]);
            }
        }
        flags
    }
}

/// What this run was told about where its own files go.
///
/// Settled once and read by everything that asks, rather than handed to each reader:
/// where lemonfiber keeps its files is a property of the run, the same way the
/// explanations setting is, and there are six readers of it here. A reader told
/// separately is a reader that can be told something different, and a run that
/// answered two ways about where its own files are would write half of them
/// somewhere nothing later looks.
static ROOTS: std::sync::OnceLock<Roots> = std::sync::OnceLock::new();

/// Take where the operator wants lemonfiber's own files kept, for the rest of the run.
///
/// A second call is ignored rather than obeyed, which is what the answer being a
/// property of the run means: the flags are read once, before anything has asked
/// where anything is.
fn settle_roots(cli: &mut Cli) {
    let _ = ROOTS.set(Roots {
        config: cli.config_dir.take(),
        data: cli.data_dir.take(),
        stack: cli.stack_dir.clone(),
    });
}

/// `command` of lemonfiber, whole: named with the directories this run was given, so that it
/// reads the same files.
pub(crate) fn whole(command: &str) -> String {
    let flags = ROOTS.get().map(Roots::flags).unwrap_or_default();
    format!("{PRODUCT} {flags}{command}")
}

/// What the environment says about this terminal's character set.
///
/// Read here rather than deeper in, because this is the edge: what a locale means
/// is decided in [`crate::say`] where a test can reach it, and only this knows
/// where the locale came from. The same division the log viewer makes over
/// `NO_COLOR`.
///
/// Read in the order POSIX reads it: a specific override, then the character
/// category, then the general setting.
fn locale() -> Option<String> {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok().filter(|said| !said.is_empty()))
}

/// What was typed, with what the rest of the run reads settled by it: how things are said, to
/// whom, and where lemonfiber's own files are.
pub(crate) fn asked() -> Cli {
    // Settled before anything is printed, because it decides how everything is.
    crate::say::settle(locale().as_deref());
    let mut cli = Cli::parse();
    // And who it is for, which decides the same for every failure without any of
    // the twenty-six places that report one having to be told.
    crate::say::settle_audience(cli.json);
    // And where this run keeps lemonfiber's own files, before anything has asked.
    // Everything after this builds a context, and a context reads the settings out of
    // one of these directories.
    settle_roots(&mut cli);
    cli
}

pub(crate) fn here() -> Option<Paths> {
    use etcetera::BaseStrategy as _;

    let given = ROOTS.get();
    let config = given.and_then(|roots| roots.config.as_deref());
    let data = given.and_then(|roots| roots.data.as_deref());
    // Named both ways, and the platform is never asked. Worth the separate arm: a
    // machine whose home directory cannot be resolved is exactly the machine
    // somebody reaches for these flags on, and falling through here would answer it
    // with the absence the flags were given to fill.
    if let (Some(config), Some(data)) = (config, data) {
        return Some(Paths::rooted(config, data));
    }

    let strategy = etcetera::choose_base_strategy().ok()?;
    let platform_config = strategy.config_dir();
    let platform_data = strategy.data_dir();
    Some(Paths::rooted(
        config.unwrap_or(&platform_config),
        data.unwrap_or(&platform_data),
    ))
}

#[cfg(test)]
mod tests;
