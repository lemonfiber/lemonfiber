//! Testing cross-seeding: that the tool answers, that the client and every indexer take their
//! credentials, that an item the client holds is matched, and that a file links from where
//! the item is into where matches are linked.
//!
//! A client that holds nothing is tested with a file of lemonfiber's own instead, which is
//! removed again whatever the test came to.

use std::path::{Path, PathBuf};

use lemonfiber_contract::capabilities::torrent::crossseed;

use super::placing::{mounts, on_host};
use super::{kept, Came, For, Kept, Proved, Tries};
use crate::app::needing::Needed;
use crate::app::setup::proving::nearest_existing;
use crate::app::Ctx;
use crate::config::held::{beside, Hold};
use crate::error::Problem;
use crate::platform::Environment;
use crate::ports::docker::Mounted;
use crate::ports::instant::Instant;
use crate::ports::service::{
    CredentialTaken, CrossSeedTestFile, CrossSeedTested, CrossSeeding as _, Failure, TestFileMatch,
    CROSS_SEED_TEST_FILE,
};
use crate::storage::{test_link_into, Linked};
use crate::wiring::Filler;

/// Searching for one item the client holds, which the contract gained after its first minor
/// together with testing with a file.
const TESTING: Needed = Needed {
    capability: crossseed::CAPABILITY,
    major: crossseed::MAJOR,
    operation: "test_match",
};

/// What the file lemonfiber tests with holds, the same every time, so a torrent of it left
/// behind is known again.
const CONTENTS: &str = "lemonfiber wrote this file to test cross-seeding, and removes it again.\n";

/// What a test came to.
struct Tested {
    /// Whether it held.
    came_to: Came,
    /// Whether the client took the tool's credential.
    taken: bool,
    /// What it made of searching the indexers.
    search: Search,
}

/// What a test made of searching the indexers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Search {
    /// It asked for none, having ended before.
    None,
    /// It asked for none, having run against lemonfiber's own file.
    OwnFile,
    /// It had them searched, or it is not known that it did not.
    Made,
    /// It waits to have them searched again.
    Waits,
}

impl Tested {
    /// A test that came to `came_to` before the client was seen taking its credential.
    const fn untaken(came_to: Came) -> Self {
        Self {
            came_to,
            taken: false,
            search: Search::None,
        }
    }
}

/// Run the test against `tool` and keep what it came to, clearing halted additions where it
/// saw the client take the tool's credential. A test another run is in the middle of is left
/// to it, answering that this one did not run.
pub(super) async fn prove(
    ctx: &Ctx,
    filler: &Filler,
    tool: Option<&crossseed::Adapter>,
    asker: For,
) -> bool {
    let held = crate::app::targets::beside_env(ctx, crate::config::paths::CROSS_SEED)
        .and_then(|record| Hold::tried(&beside(&record)));
    if held.is_none() {
        return false;
    }
    let before: Kept = kept::beside(ctx, crate::config::paths::CROSS_SEED);
    let began = ctx.seconds();
    let untestable = crate::automations::untestable(filler, &TESTING);
    let tested = match (tool, untestable) {
        (Some(_), Some(came_to)) => Tested::untaken(came_to),
        (Some(tool), None) => {
            let waits = asker == For::Wake && before.tries.waiting(began);
            let last = waits.then(|| before.tries.why.clone().unwrap_or_default());
            let attempt = Attempt {
                before: &before.tries,
                asker,
                began,
            };
            tested(ctx, filler, tool, last, &attempt).await
        }
        (None, _) => Tested::untaken(Came::Unknown {
            why: super::unasked(filler),
        }),
    };
    let checked = ctx.seconds();
    let tries = counted(before.tries, &tested, asker, began);
    let came_to = said(tested.came_to, tested.search, &tries).withheld();
    kept::amend_beside(
        ctx,
        crate::config::paths::CROSS_SEED,
        move |kept: &mut Kept| {
            kept.proved = Some(Proved { checked, came_to });
            kept.own_file = tested.search == Search::OwnFile;
            kept.tries = tries;
            if tested.taken {
                kept.halted = None;
            }
        },
    );
    true
}

/// `before`, with what `tested`, begun at `began`, adds to it: none missed once a test holds,
/// none missed before a search the operator asked for, and nothing where none was made.
fn counted(before: Tries, tested: &Tested, asker: For, began: u64) -> Tries {
    let made = tested.search == Search::Made;
    let searched = before.searched.wrapping_add(u32::from(made));
    let missed = match asker {
        For::Operator => 0,
        For::Wiring | For::Wake => before.missed,
    };
    match &tested.came_to {
        Came::Working => Tries {
            searched,
            ..Tries::default()
        },
        Came::Unproven { why } | Came::Unknown { why } if made => Tries {
            searched,
            missed: missed.saturating_add(1),
            last: began,
            why: Some(why.clone()),
        },
        Came::Unproven { .. } | Came::Unknown { .. } => before,
    }
}

/// `came_to`, saying until when the next search of the indexers waits where `search` missed
/// or waits.
fn said(came_to: Came, search: Search, tries: &Tries) -> Came {
    if matches!(search, Search::None | Search::OwnFile) {
        return came_to;
    }
    let waiting = |why: String| {
        let until = Instant::from_seconds(tries.until()).said();
        format!("{why}; lemonfiber searches the indexers again by itself from {until}")
    };
    match came_to {
        Came::Working => Came::Working,
        Came::Unproven { why } => Came::Unproven { why: waiting(why) },
        Came::Unknown { why } => Came::Unknown { why: waiting(why) },
    }
}

/// What could not be asked, said as unknown.
fn unknown(failure: &Failure) -> Came {
    Came::Unknown {
        why: failure.to_string(),
    }
}

/// A search of the indexers about to be made.
struct Attempt<'a> {
    /// The searches before it.
    before: &'a Tries,
    /// Who the test runs for.
    asker: For,
    /// When it began, in whole Unix seconds.
    began: u64,
}

impl Attempt<'_> {
    /// Keep it as one that did not hold, which it stays where the run ends before it does.
    ///
    /// # Errors
    ///
    /// Where it cannot be kept.
    fn kept(&self, ctx: &Ctx) -> Result<(), Box<Problem>> {
        let cut_short = Tested {
            came_to: Came::Unknown {
                why: "the last search of the indexers was cut short".to_owned(),
            },
            taken: false,
            search: Search::Made,
        };
        let tries = counted(self.before.clone(), &cut_short, self.asker, self.began);
        kept::amended_beside(
            ctx,
            crate::config::paths::CROSS_SEED,
            move |kept: &mut Kept| kept.tries = tries,
        )
    }
}

/// What the test comes to against `tool`, searching the indexers as `attempt`: none where
/// `last` says why the last did not hold and is waited on.
async fn tested(
    ctx: &Ctx,
    filler: &Filler,
    tool: &crossseed::Adapter,
    last: Option<String>,
    attempt: &Attempt<'_>,
) -> Tested {
    match tool.0.ready().await {
        Err(failure) => return Tested::untaken(unknown(&failure)),
        Ok(false) => {
            return Tested::untaken(Came::Unproven {
                why: "it does not answer ready".to_owned(),
            })
        }
        Ok(true) => {}
    }
    let credentials = match tool.credentials().await {
        Ok(credentials) => credentials,
        Err(failure) => return Tested::untaken(unknown(&failure)),
    };
    if let CredentialTaken::Refused { why } = &credentials.client {
        return Tested::untaken(Came::Unproven {
            why: format!("the torrent client refuses its credential: {why}"),
        });
    }
    if let Some((name, why)) = credentials
        .indexers
        .iter()
        .find_map(|one| match &one.credential {
            CredentialTaken::Refused { why } => Some((&one.name, why)),
            CredentialTaken::Accepted => None,
        })
    {
        return Tested {
            came_to: Came::Unproven {
                why: format!("the indexer {name} refuses its credential: {why}"),
            },
            taken: true,
            search: Search::None,
        };
    }
    if let Some(why) = last {
        return Tested {
            came_to: Came::Unproven { why },
            taken: true,
            search: Search::Waits,
        };
    }
    let (came_to, search) = matched(ctx, filler, tool, attempt).await;
    Tested {
        came_to,
        taken: true,
        search,
    }
}

/// Whether an item is matched and links, and what that made of searching the indexers.
async fn matched(
    ctx: &Ctx,
    filler: &Filler,
    tool: &crossseed::Adapter,
    attempt: &Attempt<'_>,
) -> (Came, Search) {
    let paths = match tool.paths().await {
        Err(failure) => return (unknown(&failure), Search::None),
        Ok(paths) => paths,
    };
    let links = Path::new(&paths.link_directory);
    let mounts = match mounts(ctx, filler).await {
        Err(why) => return (Came::Unknown { why }, Search::None),
        Ok(mounts) => mounts,
    };
    tidied(ctx, &mounts, links).await;
    if let Err(problem) = attempt.kept(ctx) {
        let why = format!(
            "that the indexers are searched could not be kept, so they were not: {}",
            problem.summary
        );
        return (Came::Unknown { why }, Search::None);
    }
    let directory = match tool.test_match(attempt.before.searched).await {
        Err(failure) => return (unknown(&failure), Search::Made),
        Ok(CrossSeedTested::Unsearched { why }) => return (Came::Unknown { why }, Search::None),
        Ok(CrossSeedTested::Unmatched { item }) => {
            let why = format!("no indexer answered a torrent of {item}, which the client holds");
            return (Came::Unproven { why }, Search::Made);
        }
        Ok(CrossSeedTested::Matched { directory, .. }) => Some(directory),
        Ok(CrossSeedTested::NothingHeld) => None,
    };
    let search = if directory.is_some() {
        Search::Made
    } else {
        Search::OwnFile
    };
    let came_to = match directory {
        Some(directory) => linked(ctx, &mounts, Path::new(&directory), links).await,
        None => with_own_file(ctx, &mounts, tool, links).await,
    };
    (
        came_to.map_or_else(|why| Came::Unproven { why }, |()| Came::Working),
        search,
    )
}

/// A file made in `directory` and linked into `links`, each as the tool sees it, or why it
/// does not link.
async fn linked(
    ctx: &Ctx,
    mounts: &[Mounted],
    directory: &Path,
    links: &Path,
) -> Result<(), String> {
    let filesystem = ctx.seams.filesystem.as_ref();
    let Some((from, true)) = nearest_existing(filesystem, &placed(mounts, directory)?).await else {
        return Err(format!(
            "{} is where the files to match are said to be, and there is no such directory",
            directory.display()
        ));
    };
    let into = existing(ctx, &placed(mounts, links)?).await;
    let (directory, links) = (directory.display(), links.display());
    let (linked, left) = test_link_into(filesystem, &from, &into).await;
    if !left.is_empty() {
        let left = left.iter().map(|at| still_there(ctx.environment, at));
        return Err(left.collect::<Vec<_>>().join("; "));
    }
    match linked {
        Linked::Yes { .. } => Ok(()),
        Linked::No => Err(format!(
            "a file in {directory} cannot be linked into {links}"
        )),
        Linked::Unwritable { message } => Err(format!(
            "no file could be made in {directory} to link: {message}"
        )),
        Linked::Unconfirmed => Err(format!(
            "a file linked from {directory} into {links} could not be told to be the same file"
        )),
    }
}

/// Where `path`, as the tool sees it, is on this machine.
fn placed(mounts: &[Mounted], path: &Path) -> Result<PathBuf, String> {
    on_host(mounts, path).ok_or_else(|| {
        format!(
            "{} is on no mount, so it is on the container's own filesystem",
            path.display()
        )
    })
}

/// `path`, or the nearest directory above it that is there.
async fn existing(ctx: &Ctx, path: &Path) -> PathBuf {
    let nearest = nearest_existing(ctx.seams.filesystem.as_ref(), path).await;
    nearest.map_or(path.to_owned(), |(real, _)| real)
}

/// That the test's torrent `name` `may` still be in the client, and the command that takes it
/// out.
fn still_held(environment: Environment, name: &str, may: &str) -> String {
    let typed = if environment == Environment::Windows {
        crate::shell::powershell(name)
    } else {
        crate::shell::posix(name)
    };
    format!("the torrent {name} {may} in the torrent client: lemonfiber stop-seeding {typed}")
}

/// That the test's file at `at` is still there, and the command that removes it.
fn still_there(environment: Environment, at: &Path) -> String {
    let path = at.display().to_string();
    let command = if environment == Environment::Windows {
        format!(
            "Remove-Item -LiteralPath {}",
            crate::shell::powershell(&path)
        )
    } else {
        format!("rm {}", crate::shell::posix(&path))
    };
    format!("the file {path} is still there: {command}")
}

/// Where the test's file is in `directory`, a path of the tool's container, which is written
/// with slashes whatever this machine is.
fn beneath(directory: &Path) -> String {
    let directory = directory.display().to_string();
    format!("{}/{CROSS_SEED_TEST_FILE}", directory.trim_end_matches('/'))
}

/// Take away the file a test cut short left beside `links`, where it is one of lemonfiber's.
async fn tidied(ctx: &Ctx, mounts: &[Mounted], links: &Path) {
    let inside = beneath(links.parent().unwrap_or(links));
    let Ok(file) = placed(mounts, Path::new(&inside)) else {
        return;
    };
    let filesystem = &ctx.seams.filesystem;
    let held = filesystem.read(&file).await;
    if held.is_some_and(|held| CONTENTS.starts_with(&held)) {
        filesystem.remove(&file).await;
    }
}

/// `tool` tested with a file of lemonfiber's own beside `links`, removed again whatever came
/// of it: that a torrent of it is matched, and that it links; or why not, with what could not
/// be removed.
async fn with_own_file(
    ctx: &Ctx,
    mounts: &[Mounted],
    tool: &crossseed::Adapter,
    links: &Path,
) -> Result<(), String> {
    let directory = links.parent().unwrap_or(links);
    let inside = beneath(directory);
    let file = placed(mounts, Path::new(&inside))?;
    let filesystem = &ctx.seams.filesystem;
    let beside = placed(mounts, directory)?;
    let there = nearest_existing(filesystem.as_ref(), &beside).await;
    if !there.is_some_and(|(_, exact)| exact) {
        return Err(format!(
            "there is no directory {} to make a file to test with in",
            directory.display()
        ));
    }
    if !matches!(filesystem.claim(&file, CONTENTS).await, Ok(true)) {
        return Err(format!(
            "the file to test with could not be made at {}",
            file.display()
        ));
    }
    let asked = CrossSeedTestFile { path: inside };
    let answered = tool.test_file(&asked).await;
    let (held, torrent) = match answered {
        Ok(tested) => (
            match tested.matched {
                TestFileMatch::Matched => linked(ctx, mounts, directory, links).await,
                TestFileMatch::Unmatched { why } => {
                    Err(format!("lemonfiber's own test file was not matched: {why}"))
                }
            },
            tested
                .left
                .map(|name| still_held(ctx.environment, &name, "is still")),
        ),
        Err(failure) => (
            Err(format!(
                "lemonfiber's own test file could not be tested: {failure}"
            )),
            Some(still_held(
                ctx.environment,
                CROSS_SEED_TEST_FILE,
                "may still be",
            )),
        ),
    };
    filesystem.remove(&file).await;
    let left: Vec<String> = [
        torrent,
        filesystem
            .identify(&file)
            .await
            .is_ok()
            .then(|| still_there(ctx.environment, &file)),
    ]
    .into_iter()
    .flatten()
    .collect();
    match (held, left.is_empty()) {
        (held, true) => held,
        (Ok(()), false) => Err(left.join("; ")),
        (Err(why), false) => Err(format!("{why}; {}", left.join("; "))),
    }
}
