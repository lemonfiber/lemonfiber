//! What became of the files services kept in volumes nobody named.

use serde::Serialize;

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
    /// Each service left out of the start since it runs inside the network of one of those,
    /// waiting for that one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<super::Waiting>,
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
}

impl CarriedOver {
    /// Whether there is nothing to say.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.carried.is_empty()
            && self.uncarried.is_empty()
            && self.waiting.is_empty()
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
        self.waiting.extend(other.waiting);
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
}
