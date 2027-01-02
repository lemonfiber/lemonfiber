//! What became of the files services kept in volumes nobody named.

use serde::{Deserialize, Serialize};

/// What an act that takes containers away, or a start, did with the files services kept in
/// volumes nobody named.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CarriedOver")]
pub struct CarriedOver {
    /// Each volume whose files were carried into a directory of the service's own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carried: Vec<Carried>,
    /// Each service whose files could not be carried over, left as it was.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uncarried: Vec<Uncarried>,
    /// Each service a start did not start, or left running without its change, and what it
    /// waits for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<LeftOut>,
    /// Each volume whose files were not carried over because their place holds others.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outside: Vec<Outside>,
    /// Each volume on record that the engine keeps no longer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<Outside>,
    /// Each volume with files no container has, where a directory people put things in is
    /// empty yet. Whose it was nothing says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adrift: Vec<Adrift>,
    /// Each volume whose files stay in it, as the operator said, with a directory they can be
    /// copied to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<Outside>,
    /// Whether the engine could not be reached to say which volumes there are.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unasked: bool,
}

/// A volume nobody named that no container has and no record tells of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "VolumeAdrift")]
pub struct Adrift {
    /// The volume, by the engine's name.
    pub volume: String,
    /// How many files it holds.
    pub files: usize,
    /// The bytes they hold.
    pub bytes: u64,
    /// Each directory people put things in that is empty yet, so its files may belong there.
    pub empty: Vec<String>,
}

impl Adrift {
    /// The command that copies the files out of the volume to `to`, which it only reads.
    #[must_use]
    pub fn copying(&self, to: &str) -> String {
        copying(&self.volume, to)
    }
}

/// A volume whose files were carried over. The volume still holds them too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "CarriedVolume")]
pub struct Carried {
    /// The service they are of.
    pub service: String,
    /// The volume, by the engine's name.
    pub volume: String,
    /// The directory they are in now.
    pub to: String,
    /// How many files there are.
    pub files: usize,
    /// The bytes they hold.
    pub bytes: u64,
    /// Each link in the volume, which was left out, by its path in it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<String>,
    /// Where an earlier copy was set aside, where the service went on in the volume after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aside: Option<String>,
    /// The file the service finds the others by, where it is not among them: it does not list
    /// them then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lacks: Option<String>,
    /// Whether the version that is to run mounts nothing from there, so it does not read them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
}

/// A service whose files could not be carried over: its container and its volume are as they
/// were.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "UncarriedService")]
pub struct Uncarried {
    /// The service.
    pub service: String,
    /// Why its files could not be carried over.
    pub why: String,
    /// What to do about it.
    pub remedy: String,
}

/// A volume whose files are in no directory of the service's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "VolumeOutside")]
pub struct Outside {
    /// The service that kept its files in it.
    pub service: String,
    /// The volume, by the engine's name.
    pub volume: String,
    /// The directory the service has in its place.
    pub to: String,
    /// The directory they can be copied out to by hand.
    pub beside: String,
}

impl Outside {
    /// The command that copies the files out of the volume, which it only reads.
    #[must_use]
    pub fn copying(&self) -> String {
        copying(&self.volume, &self.beside)
    }

    /// The command that removes that one volume.
    #[must_use]
    pub fn clearing(&self) -> String {
        format!("docker volume rm {}", self.volume)
    }
}

/// The command that copies what `volume` holds to the directory `to`, only reading the volume.
fn copying(volume: &str, to: &str) -> String {
    format!(
        "docker run --rm -v {volume}:/from:ro -v {}:/to alpine cp -a /from/. /to/",
        crate::shell::typed(to, crate::platform::HOST_OS)
    )
}

/// Whether nothing stands at `at`; not where that cannot be told.
pub(crate) fn is_missing(at: &std::path::Path) -> bool {
    let found = at.symlink_metadata();
    found.is_err_and(|why| why.kind() == std::io::ErrorKind::NotFound)
}

impl CarriedOver {
    /// Say of each directory files were carried into that the file `indexes` names for it is not
    /// among them, where it is not.
    pub(crate) fn lacking(&mut self, indexes: &std::collections::BTreeMap<String, String>) {
        for one in &mut self.carried {
            let index = indexes.get(&one.to);
            let at = |index: &&String| std::path::Path::new(&one.to).join(index);
            let lacks = index.filter(|index| is_missing(&at(index)));
            one.lacks = lacks.cloned();
        }
    }

    /// Whether there is nothing to say.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.carried.is_empty()
            && self.uncarried.is_empty()
            && self.left_out.is_empty()
            && self.outside.is_empty()
            && self.lost.is_empty()
            && self.adrift.is_empty()
            && self.left.is_empty()
            && !self.unasked
    }

    /// Whether the files of `service` could not be carried over.
    #[must_use]
    pub fn refuses(&self, service: &str) -> bool {
        self.uncarried.iter().any(|one| one.service == service)
    }

    /// This with everything `other` says.
    #[must_use]
    pub fn and(mut self, other: Self) -> Self {
        self.carried.extend(other.carried);
        self.uncarried.extend(other.uncarried);
        self.left_out.extend(other.left_out);
        self.outside.extend(other.outside);
        self.lost.extend(other.lost);
        self.adrift.extend(other.adrift);
        self.left.extend(other.left);
        self.unasked |= other.unasked;
        self
    }
}

/// A directory people put things in, which what takes everything beside it away leaves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "SparedDirectory")]
pub struct Spared {
    /// The service it is of.
    pub service: String,
    /// Where it is.
    pub at: String,
    /// How many files it holds.
    pub files: usize,
    /// The bytes they hold.
    pub bytes: u64,
    /// Whether it could not be looked into, so that neither is known.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
}

/// A service a start refused, or left out for one it refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "ServiceLeftOut")]
pub struct LeftOut {
    /// The service.
    pub service: String,
    /// Whether it keeps the container it has, running or not, so that what changed for it is
    /// not in.
    pub runs_on: bool,
    /// What it waits for.
    pub wants: super::Wanted,
}

impl LeftOut {
    /// What became of it and what it waits for, as one sentence.
    #[must_use]
    pub fn said(&self) -> String {
        let stands = if self.runs_on {
            "stays as it was, and what changed for it is not in"
        } else {
            "is not started"
        };
        format!(
            "{} {stands}: it waits for {}",
            self.service,
            self.wants.said()
        )
    }
}
