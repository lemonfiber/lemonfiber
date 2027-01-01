//! The pictures the dashboard shows, `bundle/icons/` in `lemonfiber-plugins`, each held to
//! the digest `icons.toml` there names it by.
//!
//! The catalogue's own checks hold each to its source and its licence. What is held here is
//! what this build would compile in: every picture the index names, no other, and each the
//! bytes its digest was taken of.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use lemonfiber_manifest::container::is_picture;
use serde::Deserialize;

use crate::{Refused, copies, hex};

/// The directory they are held in, from the root of `lemonfiber-plugins`.
pub const PICTURES: &str = "bundle/icons";

/// The file naming each of them, in that directory.
const INDEX: &str = "icons.toml";

/// The schema version of that file this crate reads.
const SCHEMA: u32 = 1;

/// The picture shown for a service that has none.
pub const GENERIC: &str = "generic.png";

/// The index as far as it names a picture: where each was copied from and why a service has
/// none are the catalogue's to check.
#[derive(Debug, Deserialize)]
struct Index {
    /// The schema version the file is written in.
    schema: u32,
    /// The one picture drawn for lemonfiber.
    drawn: Named,
    /// Every picture copied from elsewhere.
    #[serde(default)]
    picture: Vec<Named>,
    /// Every place pictures were copied from.
    #[serde(default)]
    source: Vec<Source>,
}

/// One picture, as the index names it.
#[derive(Debug, Deserialize)]
struct Named {
    /// Its file's name.
    file: String,
    /// The SHA-256 of its bytes, in lower-case hexadecimal.
    sha256: String,
}

/// One place pictures were copied from.
#[derive(Debug, Deserialize)]
struct Source {
    /// The file holding its licence, from the directory.
    text: String,
}

/// What a build carries of the pictures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pictures {
    /// Each picture's bytes, by its file's name.
    pub files: BTreeMap<String, Vec<u8>>,
    /// Each licence they are shipped under and the index naming what is under which, by its
    /// path from the directory.
    pub notices: BTreeMap<String, Vec<u8>>,
}

/// The pictures in the catalogue checked out at `root`.
///
/// # Errors
///
/// [`Refused`] where a file cannot be read or is reached through a symbolic link, where the
/// index is not TOML of this shape or of another schema, and where a picture is named twice,
/// by no picture's name, or is not what its digest says, where one is held and not named, or
/// where the one drawn is not [`GENERIC`].
pub fn pictures(root: &Path) -> Result<Pictures, Refused> {
    let directory = root.join(PICTURES);
    if let Some(at) = copies::linked(root, PICTURES) {
        return Err(broken(vec![format!("{at} is a symbolic link")]));
    }
    let (held, links) = copies::found(&directory)?;
    if !links.is_empty() {
        return Err(broken(
            links
                .iter()
                .map(|link| format!("{link} is a symbolic link"))
                .collect(),
        ));
    }
    let text = copies::text(&directory.join(INDEX))?;
    let index: Index =
        toml::from_str(&text).map_err(|why| broken(vec![format!("{INDEX}: {why}")]))?;
    let mut said = shaped(&index);
    let mut files = BTreeMap::new();
    let named: BTreeSet<&str> = every(&index).map(|one| one.file.as_str()).collect();
    said.extend(
        held.iter()
            .filter(|path| is_png(path) && !named.contains(path.as_str()))
            .map(|path| format!("{path} is held and {INDEX} does not name it")),
    );
    for one in every(&index).filter(|one| is_picture(&one.file)) {
        let bytes = copies::bytes(&directory.join(&one.file))?;
        if hex(&bytes) != one.sha256 {
            said.push(format!(
                "{} is not the picture its digest in {INDEX} names",
                one.file
            ));
        }
        files.insert(one.file.clone(), bytes);
    }
    let mut notices = BTreeMap::from([(INDEX.to_owned(), text.into_bytes())]);
    for source in &index.source {
        if held.contains(&source.text) {
            notices.insert(
                source.text.clone(),
                copies::bytes(&directory.join(&source.text))?,
            );
        } else {
            said.push(format!(
                "{} is named as a licence and not held",
                source.text
            ));
        }
    }
    if said.is_empty() {
        Ok(Pictures { files, notices })
    } else {
        Err(broken(said))
    }
}

/// Whether the file at `path` is one a picture's name ends as.
fn is_png(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|kind| kind == "png")
}

/// Every picture the index names, the drawn one first.
fn every(index: &Index) -> impl Iterator<Item = &Named> {
    std::iter::once(&index.drawn).chain(&index.picture)
}

/// What is wrong with the index before any picture is read.
fn shaped(index: &Index) -> Vec<String> {
    let mut said = Vec::new();
    if index.schema != SCHEMA {
        said.push(format!(
            "{INDEX} is written in schema {}, and this build reads {SCHEMA}",
            index.schema
        ));
    }
    if index.drawn.file != GENERIC {
        said.push(format!(
            "{} is named as the one drawn, which is {GENERIC}",
            index.drawn.file
        ));
    }
    let mut seen = BTreeSet::new();
    for one in every(index) {
        if !is_picture(&one.file) {
            said.push(format!("{:?} is not a picture's name", one.file));
        }
        if !seen.insert(&one.file) {
            said.push(format!("{} is named twice", one.file));
        }
    }
    said
}

/// The refusal saying every line of `said`, naming the directory in each.
fn broken(said: Vec<String>) -> Refused {
    Refused::Pictures(said)
}

#[cfg(test)]
mod tests;
