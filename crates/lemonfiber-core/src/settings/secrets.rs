use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::undoing::Undone;
use crate::config::env::is_one_line;
use crate::config::store::Failure;
use crate::ports::random::Random;

pub(crate) mod keyed;

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Secrets {
    #[serde(default)]
    held: BTreeMap<String, Kept>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    waking: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Kept {
    value: String,
    from: Source,
    at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous: Option<String>,
    /// When the service it is for refused it, in seconds: for a replacement, when it took
    /// neither it nor the one it replaces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    refused: Option<u64>,
    /// When it replaced another without its service having said yet whether it takes it, in
    /// seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    unproven: Option<u64>,
    /// Whether it replaced another and is not written yet everywhere it is read.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    unwritten: bool,
    /// When a replacement of it was put back since its service did not take that one, in
    /// seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    untaken: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Source {
    Operator,
    Recipe,
    Minted,
}

impl Source {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Operator => "operator",
            Self::Recipe => "recipe",
            Self::Minted => "minted",
        }
    }
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_set().entries(self.held.keys()).finish()
    }
}

impl Secrets {
    pub(crate) fn at(path: &Path) -> Result<Self, Failure> {
        super::kept::read(path)
    }

    pub(crate) fn value(&self, name: &str) -> Option<&str> {
        self.held.get(name).map(|kept| kept.value.as_str())
    }

    /// The value the one held under `name` replaced, where it replaced one.
    pub(crate) fn replaced(&self, name: &str) -> Option<&str> {
        self.held.get(name)?.previous.as_deref()
    }

    /// The name of every secret held.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.held.keys().map(String::as_str)
    }

    /// Every value held and every value each replaced, each with the name it is held under.
    pub(crate) fn values(&self) -> impl Iterator<Item = (&str, &str)> {
        self.held.iter().flat_map(|(name, kept)| {
            std::iter::once(kept.value.as_str())
                .chain(kept.previous.as_deref())
                .map(move |value| (name.as_str(), value))
        })
    }

    pub(crate) fn source(&self, name: &str) -> Option<Source> {
        self.held.get(name).map(|kept| kept.from)
    }

    /// The keyed fingerprint of what the store holds under `name`.
    pub(crate) fn fingerprint(&self, name: &str) -> Option<String> {
        self.value(name).and_then(|value| self.keyed(value))
    }

    /// The keyed fingerprint of `value` under this store's key, or nothing where the store
    /// has no key yet.
    pub(crate) fn keyed(&self, value: &str) -> Option<String> {
        self.key
            .as_deref()
            .map(|key| keyed::fingerprint(key, value))
    }

    /// `message` signed for `purpose` under this store's key, or nothing where the store has
    /// no key yet.
    pub(crate) fn signed(&self, purpose: &str, message: &str) -> Option<String> {
        self.key
            .as_deref()
            .map(|key| keyed::signed(key, purpose, message))
    }

    /// `recorded`, a fingerprint an earlier release wrote unkeyed for `name`, keyed from
    /// the value or the earlier value the store holds that it fingerprints, or the mark no
    /// value matches where neither does.
    pub(crate) fn rekeyed(&self, name: &str, recorded: &str) -> String {
        if keyed::is_keyed(recorded) {
            return recorded.to_owned();
        }
        self.held
            .get(name)
            .and_then(|kept| {
                std::iter::once(kept.value.as_str())
                    .chain(kept.previous.as_deref())
                    .find(|held| crate::credential::fingerprint(held) == recorded)
            })
            .and_then(|held| self.keyed(held))
            .unwrap_or_else(|| keyed::UNMATCHED.to_owned())
    }

    /// `value` kept under `name` in memory, from `from` at `at`, where nothing is kept
    /// under it yet.
    pub(crate) fn planned(&mut self, name: &str, value: &str, from: Source, at: u64) {
        if !self.held.contains_key(name) {
            self.keep(name, value, from, at);
        }
    }

    /// Whether `name` was marked refused, and what is held under `beside` was not
    /// recorded after that.
    pub(crate) fn refused_since(&self, name: &str, beside: &str) -> bool {
        self.held
            .get(name)
            .and_then(|kept| kept.refused)
            .is_some_and(|at| self.entered_at(beside).is_none_or(|entered| entered <= at))
    }

    /// Whether what is held under `name` was refused less than `within` seconds after it was
    /// recorded, and that is `within` seconds ago or more at `now`.
    pub(crate) fn refused_early(&self, name: &str, within: u64, now: u64) -> bool {
        self.held.get(name).is_some_and(|kept| {
            kept.refused.is_some_and(|refused| {
                refused.saturating_sub(kept.at) < within && now.saturating_sub(refused) >= within
            })
        })
    }

    /// Whether what is held under `name` was marked refused.
    pub(crate) fn is_refused(&self, name: &str) -> bool {
        self.held
            .get(name)
            .is_some_and(|kept| kept.refused.is_some())
    }

    /// The name of every secret [`Self::is_unsettled`] says is.
    pub(crate) fn unsettled(&self) -> Vec<String> {
        self.names()
            .filter(|name| self.is_unsettled(name))
            .map(str::to_owned)
            .collect()
    }

    /// Whether what is held under `name` replaced another and is not written everywhere yet,
    /// or not known to be taken.
    pub(crate) fn is_unsettled(&self, name: &str) -> bool {
        self.held
            .get(name)
            .is_some_and(|kept| kept.unproven.is_some() || kept.unwritten)
    }

    /// Whether what is held under `name` is not written yet everywhere it is read.
    pub(crate) fn is_unwritten(&self, name: &str) -> bool {
        self.held.get(name).is_some_and(|kept| kept.unwritten)
    }

    /// Whether a replacement of what is held under `name` was put back since its service did
    /// not take it.
    pub(crate) fn was_untaken(&self, name: &str) -> bool {
        self.held
            .get(name)
            .is_some_and(|kept| kept.untaken.is_some())
    }

    pub(crate) fn entered_at(&self, name: &str) -> Option<u64> {
        self.held.get(name).map(|kept| kept.at)
    }

    fn keep(&mut self, name: &str, value: &str, from: Source, at: u64) {
        let previous = self.held.remove(name).map(|kept| kept.value);
        self.held.insert(
            name.to_owned(),
            Kept {
                value: value.to_owned(),
                from,
                at,
                previous,
                refused: None,
                unproven: None,
                unwritten: false,
                untaken: None,
            },
        );
    }

    fn reheld(&mut self, name: &str, previous: Option<&str>, wrote: Option<&str>) -> Undone {
        let holds = self.fingerprint(name);
        if holds.as_deref() == previous {
            return Undone::Done;
        }
        if holds.as_deref() != wrote {
            return Undone::TheirsNow;
        }
        let Some(previous) = previous else {
            self.held.remove(name);
            return Undone::Done;
        };
        let earlier = self
            .held
            .get(name)
            .and_then(|kept| kept.previous.as_deref())
            .and_then(|held| self.keyed(held));
        match self.held.get_mut(name) {
            Some(kept) if earlier.as_deref() == Some(previous) => {
                let earlier = kept.previous.take().unwrap_or_default();
                kept.previous = Some(std::mem::replace(&mut kept.value, earlier));
                kept.refused = None;
                kept.unproven = None;
                kept.unwritten = false;
                Undone::Done
            }
            _ => Undone::Unkept,
        }
    }
}

/// The secret store at `path`, given a key where it has none yet, so every fingerprint
/// taken of what it holds or will hold is keyed.
///
/// # Errors
///
/// Where the store cannot be read, or the key cannot be written into it.
pub(crate) fn keyed_at(path: &Path, random: &dyn Random) -> Result<Secrets, Failure> {
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        if secrets.key.is_none() {
            secrets.key = keyed::minted(random);
        }
        Ok(())
    })?;
    Secrets::at(path)
}

/// The key pair this stack signs every wake it sends with, as PKCS #8 in base64url, made by
/// `made` where none is kept yet. It is never a named secret, so nothing lists, reveals or
/// answers with it.
///
/// # Errors
///
/// Where the store cannot be read, or the pair made cannot be written into it.
pub(crate) fn waking_key(
    path: &Path,
    made: &dyn Fn() -> Option<String>,
) -> Result<Option<String>, Failure> {
    let mut waking = None;
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        secrets.waking = secrets.waking.take().or_else(made);
        waking.clone_from(&secrets.waking);
        Ok(())
    })?;
    Ok(waking)
}

pub(crate) struct Keeping<'a> {
    pub(crate) name: &'a str,
    pub(crate) value: &'a str,
    pub(crate) from: Source,
    pub(crate) at: u64,
}

/// A secret about to be kept, by its name and the keyed fingerprints of the value it
/// replaces and of itself.
pub(crate) struct Replacing {
    pub(crate) name: String,
    pub(crate) previous: Option<String>,
    pub(crate) current: Option<String>,
}

pub(crate) fn kept(
    path: &Path,
    keeping: &[Keeping<'_>],
    random: &dyn Random,
    journalled: &dyn Fn(&[Replacing]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    replaced(path, keeping, random, (Marking::default(), journalled))
}

/// [`kept`], each marked in the same write as not written yet where it is read, until
/// [`everywhere`] says it is, and where it is `provable` as not known to be taken by its
/// service, until [`proven`] says so.
///
/// # Errors
///
/// As [`kept`].
pub(crate) fn kept_unsettled(
    path: &Path,
    keeping: &[Keeping<'_>],
    random: &dyn Random,
    (provable, journalled): (bool, Journalling<'_>),
) -> Result<(), Failure> {
    let marking = Marking {
        unwritten: true,
        unproven: provable,
    };
    replaced(path, keeping, random, (marking, journalled))
}

/// What puts each secret about to be kept on record before it is.
type Journalling<'a> = &'a dyn Fn(&[Replacing]) -> Result<(), Failure>;

/// What a replacement is marked with in the write that records it.
#[derive(Clone, Copy, Default)]
struct Marking {
    unwritten: bool,
    unproven: bool,
}

/// `keeping` held at `path` once `journalled` has it on record, marked as `marking` says.
fn replaced(
    path: &Path,
    keeping: &[Keeping<'_>],
    random: &dyn Random,
    (marking, journalled): (Marking, Journalling<'_>),
) -> Result<(), Failure> {
    if let Some(spanning) = keeping.iter().find(|one| !is_one_line(one.value)) {
        return Err(spans(path, spanning.name));
    }
    keyed_at(path, random)?;
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        let replaced: Vec<Replacing> = keeping
            .iter()
            .map(|one| Replacing {
                name: one.name.to_owned(),
                previous: secrets.fingerprint(one.name),
                current: secrets.keyed(one.value),
            })
            .collect();
        journalled(&replaced)?;
        for one in keeping {
            secrets.keep(one.name, one.value, one.from, one.at);
            if let Some(kept) = secrets.held.get_mut(one.name) {
                kept.unwritten = marking.unwritten;
                kept.unproven = marking.unproven.then_some(one.at);
            }
        }
        Ok(())
    })
}

/// A secret about to be filed, with the keyed fingerprint of its value.
pub(crate) type Filing<'a, 'b> = (&'a Keeping<'b>, Option<String>);

pub(crate) fn filed(
    path: &Path,
    keeping: &[Keeping<'_>],
    random: &dyn Random,
    journalled: &dyn Fn(&[Filing<'_, '_>]) -> Result<(), Failure>,
) -> Result<(), Failure> {
    keyed_at(path, random)?;
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        let absent: Vec<Filing<'_, '_>> = keeping
            .iter()
            .filter(|one| secrets.value(one.name).is_none() && is_one_line(one.value))
            .map(|one| (one, secrets.keyed(one.value)))
            .collect();
        journalled(&absent)?;
        for (one, _) in absent {
            secrets.keep(one.name, one.value, one.from, one.at);
        }
        Ok(())
    })
}

pub(crate) fn lapsing(path: &Path, name: &str, value: &str, at: u64) -> Result<(), Failure> {
    if !is_one_line(value) {
        return Err(spans(path, name));
    }
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        secrets.held.insert(
            name.to_owned(),
            Kept {
                value: value.to_owned(),
                from: Source::Operator,
                at,
                previous: None,
                refused: None,
                unproven: None,
                unwritten: false,
                untaken: None,
            },
        );
        Ok(())
    })
}

fn spans(path: &Path, name: &str) -> Failure {
    Failure::SpansLines {
        path: path.to_path_buf(),
        key: name.to_owned(),
    }
}

/// Mark what is held under `name` as refused at `at`, until it is recorded again.
///
/// # Errors
///
/// Where the store cannot be read or written.
pub(crate) fn refused(path: &Path, name: &str, at: u64) -> Result<(), Failure> {
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        if let Some(kept) = secrets.held.get_mut(name) {
            kept.refused = Some(at);
        }
        Ok(())
    })
}

/// Take the mark [`refused`] left on what is held under `name` away.
///
/// # Errors
///
/// Where the store cannot be read or written.
pub(crate) fn taken(path: &Path, name: &str) -> Result<(), Failure> {
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        if let Some(kept) = secrets.held.get_mut(name) {
            kept.refused = None;
        }
        Ok(())
    })
}

/// Note that what is held under `name` is written everywhere it is read.
///
/// # Errors
///
/// Where the store cannot be read or written.
pub(crate) fn everywhere(path: &Path, name: &str) -> Result<(), Failure> {
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        if let Some(kept) = secrets.held.get_mut(name) {
            kept.unwritten = false;
        }
        Ok(())
    })
}

/// Note that the service what is held under `name` is for takes it, or cannot be asked.
///
/// # Errors
///
/// Where the store cannot be read or written.
pub(crate) fn proven(path: &Path, name: &str) -> Result<(), Failure> {
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        if let Some(kept) = secrets.held.get_mut(name) {
            kept.unproven = None;
        }
        Ok(())
    })
}

/// Mark that a replacement of what is held under `name` was put back at `at`, since its
/// service did not take it.
///
/// # Errors
///
/// Where the store cannot be read or written.
pub(crate) fn untaken(path: &Path, name: &str, at: u64) -> Result<(), Failure> {
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        if let Some(kept) = secrets.held.get_mut(name) {
            kept.untaken = Some(at);
        }
        Ok(())
    })
}

pub(crate) fn dropped(path: &Path, names: &[String]) -> Result<(), Failure> {
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        secrets.held.retain(|name, _| !names.contains(name));
        Ok(())
    })
}

pub(crate) fn forgotten(path: &Path, namespace: &str) -> Result<(), Failure> {
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        secrets
            .held
            .retain(|name, _| !super::in_namespace(name, namespace));
        Ok(())
    })
}

pub(crate) fn reheld(
    path: &Path,
    name: &str,
    previous: Option<&str>,
    wrote: Option<&str>,
    filed: &dyn Fn(&str) -> Result<(), Failure>,
) -> Result<Undone, Failure> {
    let mut undone = Undone::Done;
    super::kept::changed(path, &mut |secrets: &mut Secrets| {
        let value = secrets.value(name).map(str::to_owned);
        undone = secrets.reheld(name, previous, wrote);
        if let (Undone::Done, Some(value), None) = (&undone, value, previous) {
            filed(&value)?;
        }
        Ok(())
    })?;
    Ok(undone)
}
