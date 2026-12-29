//! The program of the fence image a service inside another's network waits behind: how it is
//! asked and named, and what the engine last showed of it.

/// The argument the fence's program waits under for its network to be held, ahead of the
/// port the guard answers on and the program it then becomes.
pub const WAIT: &str = "wait";

/// What the waiting program is given as the port of a guard that answers on none.
pub const PORTLESS: &str = "-";

/// What the waiting program is given after the port of a guard that ends by refusing the
/// engine's own resolver, which it then waits for as well.
pub const LASTING: &str = "no-resolver";

/// What it is given in its place for any other.
pub const UNLASTING: &str = "-";

/// The argument the fence image answers under whether the network it runs in refuses the
/// engine's own resolver.
pub const RESOLVER: &str = "resolver";

/// What the last line a waiting program wrote starts with while its service is not started.
pub const NOT_STARTED: &str = "fence: not started";

/// The argument the fence image answers under whether the volume mounted at [`WAITING_IN`]
/// holds its very program.
pub const PROGRAM: &str = "program";

/// Where the volume holding the waiting program is mounted in each service it stands ahead
/// of, and what it fills from in the fence image.
pub const WAITING_IN: &str = lemonfiber_manifest::container::WAITING_IN;

/// The waiting program there.
pub const WAITING: &str = "/lemonfiber/fence";

/// The name the project declares that volume under.
pub const VOLUME: &str = "fence";

/// The file beneath the project directory holding the fence image whose program the engine
/// last showed the volume to hold, and nothing where it did not.
pub const PROGRAM_HELD: &str = "fence.program";

/// The file beneath the project directory holding how each image a waiting service runs
/// starts, by the image's digest, as the engine last answered.
pub const STARTS_HELD: &str = "fence.starts";

/// The file beneath the project directory holding where what is mounted in the containers of
/// each such image comes to lie, by the image's digest, as the engine last answered.
pub const LYING_HELD: &str = "fence.lying";

/// What [`PROGRAM_HELD`] holds ahead of the fence image that has no such program.
const OUTDATED: &str = "outdated ";

/// What the engine last showed of the program a service waits behind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Program {
    /// It stands whole in its volume.
    Held,
    /// It was not shown to.
    #[default]
    Unshown,
    /// The fence image this build pins is an older one, which has no such program.
    Outdated,
}

impl Program {
    /// What `held`, kept in [`PROGRAM_HELD`], says of the fence `image`.
    #[must_use]
    pub fn read(held: &str, image: Option<&str>) -> Self {
        if image.is_none() {
            Self::Unshown
        } else if Some(held) == image {
            Self::Held
        } else if held.strip_prefix(OUTDATED) == image {
            Self::Outdated
        } else {
            Self::Unshown
        }
    }

    /// It, of the fence `image`, as [`PROGRAM_HELD`] holds it.
    #[must_use]
    pub fn kept(self, image: &str) -> String {
        match self {
            Self::Held => image.to_owned(),
            Self::Unshown => String::new(),
            Self::Outdated => format!("{OUTDATED}{image}"),
        }
    }
}

/// How many characters of a digest a volume's name carries.
const TOLD_APART: usize = 12;

/// What the name of every volume holding a waiting program in `project` starts with.
#[must_use]
pub fn volumes(project: &str) -> String {
    format!("{project}_{VOLUME}-")
}

/// The volume holding the waiting program of the fence `image` in `project`, named after its
/// digest, or none where the image is pinned by none.
#[must_use]
pub fn volume(project: &str, image: &str) -> Option<String> {
    let (_, digest) = image.rsplit_once("@sha256:")?;
    let told: String = digest.chars().take(TOLD_APART).collect();
    (told.len() == TOLD_APART).then(|| format!("{}{told}", volumes(project)))
}
