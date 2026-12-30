//! What an archive holds of lemonfiber's own files, read without unpacking it.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use super::RECORDS;
use crate::archive::Fault;
use crate::held::Opening;

/// The part of an archive lemonfiber's own configuration is in.
const CONFIGURATION: &str = "config";

/// The most bytes of one file that are read: none of these comes near it.
const MOST: u64 = 16 * 1024 * 1024;

/// What each of the files compared holds in the backup, by its name beneath the configuration
/// directory; one it does not hold is left out.
pub(in crate::app::restore) type Files = BTreeMap<String, Vec<u8>>;

/// What the archive `opening` reads holds of the files compared.
///
/// # Errors
///
/// Where it cannot be read, or one of them is larger than any of them is.
pub(in crate::app::restore) async fn archived(opening: Opening) -> Result<Files, Fault> {
    let read = tokio::task::spawn_blocking(move || files(&opening)).await;
    let read = read.map_err(std::io::Error::other).and_then(|read| read);
    read.map_err(|why| Fault::new(why.to_string()))
}

/// The same, on a thread that may block. An archive holds the configuration in one piece, so
/// reading ends where it does.
fn files(opening: &Opening) -> std::io::Result<Files> {
    let mut files = Files::new();
    let mut is_within = false;
    for entry in tar::Archive::new(opening()?).entries()? {
        let mut entry = entry?;
        let name = entry.path()?.into_owned();
        let Ok(name) = name.strip_prefix(CONFIGURATION) else {
            if is_within {
                break;
            }
            continue;
        };
        is_within = true;
        let is_file = entry.header().entry_type().is_file();
        let Some(record) = RECORDS
            .iter()
            .find(|record| is_file && name == Path::new(record.file))
        else {
            continue;
        };
        if entry.size() > MOST {
            return Err(std::io::Error::other(format!(
                "{} in it is larger than such a file is",
                name.display()
            )));
        }
        let mut held = Vec::new();
        entry.read_to_end(&mut held)?;
        files.insert(record.file.to_owned(), held);
    }
    Ok(files)
}

#[cfg(test)]
mod tests;
