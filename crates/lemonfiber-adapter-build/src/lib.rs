//! What a plugin's adapter reads, as it is built and tested, from the files that pin it:
//! the release and digest of the image it fronts, from `plugin.toml`, and whether every
//! crate of the core it takes is pinned at the core `targets.toml` names.

use std::ffi::OsString;
use std::path::Path;

use toml::{Table, Value};

/// The manifest the image an adapter fronts is pinned in, at the adapter's root.
pub const MANIFEST: &str = "plugin.toml";

/// What names the core a plugin is proved against, at the adapter's root.
const TARGETS: &str = "targets.toml";

/// The adapter crate's own manifest, at its root.
const CARGO: &str = "Cargo.toml";

/// The file the release and digest are written into, in Cargo's output directory.
const WRITTEN: &str = "fronted.rs";

/// Where every crate of the core comes from.
const CORE: &str = "https://github.com/lemonfiber/lemonfiber";

/// The dependency tables a crate of the core may be pinned in.
const SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// The release of the image fronted, by the name it is written under and what it is.
const RELEASE: (&str, &str) = (
    "RELEASE",
    "The release of the image the adapter fronts, as `plugin.toml` tags it.",
);

/// The digest of the image fronted, by the name it is written under and what it is.
const DIGEST: (&str, &str) = (
    "DIGEST",
    "The digest of the image that release was recorded from, as `plugin.toml` pins it.",
);

/// Write `RELEASE` and `DIGEST` of the image the adapter fronts, as `plugin.toml` pins it,
/// into `fronted.rs` in Cargo's output directory, for the adapter to include. Run by an
/// adapter's build script, from the adapter's root.
///
/// # Errors
///
/// Where there is no output directory, or `plugin.toml` cannot be read, pins no image
/// a service fronts, or the file cannot be written.
pub fn fronted() -> Result<(), String> {
    fronted_into(Path::new(MANIFEST), std::env::var_os("OUT_DIR"))
}

/// Write what `manifest` pins of the image fronted into `fronted.rs` in `out`.
fn fronted_into(manifest: &Path, out: Option<OsString>) -> Result<(), String> {
    let out = out.ok_or("Cargo named no output directory")?;
    let written = source(&read(manifest)?)?;
    std::fs::write(Path::new(&out).join(WRITTEN), written)
        .map_err(|why| format!("{WRITTEN} could not be written: {why}"))
}

/// The source of `fronted.rs` for the manifest `manifest`.
fn source(manifest: &Table) -> Result<String, String> {
    let services: Vec<&Table> = manifest
        .get("service")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .collect();
    let fronted = services
        .iter()
        .find_map(|service| service.get("fronts").and_then(Value::as_str))
        .ok_or_else(|| format!("no service of {MANIFEST} fronts another"))?;
    let pinned = services
        .iter()
        .find(|service| service.get("id").and_then(Value::as_str) == Some(fronted))
        .ok_or_else(|| format!("{MANIFEST} has no service {fronted}"))?;
    let text = |key: &str, missing: &str| {
        pinned
            .get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{MANIFEST} {missing} for {fronted}"))
    };
    let release = text("tag", "tags no release")?;
    let digest = text("digest", "pins no digest")?;
    Ok(format!(
        "{}\n{}",
        constant(RELEASE, release),
        constant(DIGEST, digest)
    ))
}

/// The constant `name`, said to be what `said` says, holding `value`.
fn constant((name, said): (&str, &str), value: &str) -> String {
    format!("/// {said}\npub const {name}: &str = {value:?};\n")
}

/// Whether every crate of the core the adapter at `root` takes is pinned at the core its
/// `targets.toml` names: the commit itself, or the release's tag.
///
/// # Errors
///
/// Which crates are pinned elsewhere, or why the two files could not be compared.
pub fn core_pinned_as_targets_names(root: &Path) -> Result<(), String> {
    let named = named(&read(&root.join(TARGETS))?)?;
    let pins = pins(&read(&root.join(CARGO))?);
    if pins.is_empty() {
        return Err(format!("{CARGO} pins no crate of {CORE}"));
    }
    let astray: Vec<String> = pins
        .into_iter()
        .filter(|(_, pin)| *pin != named)
        .map(|(name, pin)| format!("{name} at {pin:?}"))
        .collect();
    if astray.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{TARGETS} names {named}, and these crates of the core are pinned elsewhere: {}",
            astray.join(", ")
        ))
    }
}

/// What `targets` names, as a crate would be pinned at it.
fn named(targets: &Table) -> Result<String, String> {
    let text = |key: &str| targets.get(key).and_then(Value::as_str);
    text("commit")
        .map(str::to_owned)
        .or_else(|| text("lemonfiber").map(|release| format!("v{release}")))
        .ok_or_else(|| format!("{TARGETS} names no commit and no release"))
}

/// Each crate of the core `manifest` takes and what it is pinned at: its `rev`, else its
/// `tag`, else nothing.
fn pins(manifest: &Table) -> Vec<(String, String)> {
    SECTIONS
        .iter()
        .filter_map(|section| manifest.get(*section).and_then(Value::as_table))
        .flat_map(Table::iter)
        .filter_map(|(name, taken)| {
            let taken = taken.as_table()?;
            (taken.get("git").and_then(Value::as_str) == Some(CORE)).then(|| {
                let pin = taken
                    .get("rev")
                    .or_else(|| taken.get("tag"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                (name.clone(), pin.to_owned())
            })
        })
        .collect()
}

/// The table the file at `path` holds.
fn read(path: &Path) -> Result<Table, String> {
    let shown = path.display();
    std::fs::read_to_string(path)
        .map_err(|why| format!("{shown} could not be read: {why}"))?
        .parse()
        .map_err(|why| format!("{shown} could not be read: {why}"))
}

#[cfg(test)]
mod tests;
