//! Authenticator metadata is verified against the root this build ships, and nothing
//! that ships chooses another.
//!
//! `import_under` takes the root to verify against, so the contract's examples can import
//! a file signed under a root of their own. The core's `testing` feature exposes it, and a
//! build of the whole workspace unifies that feature into every crate that depends on the
//! core, so the function is compiled into any such build. That is safe only while nothing
//! that ships names it and no shipped crate enables the feature.

use std::fs;

use crate::source_tree::{crates_that_ship, shipped, workspace_root};

/// The function that verifies against a root it is handed.
const CHOOSING: &str = "import_under";

/// The module that defines it and the import that calls it with the shipped root.
const DEFINED_IN: &str = "crates/lemonfiber-core/src/device_keys/run";

/// The core's feature that exposes it.
const FEATURE: &str = "testing";

/// The one crate that enables it: the examples, which ship nothing.
const EXAMPLES: &str = "lemonfiber-examples";

/// Every dependency table of `manifest` that is built into what a crate ships: its own,
/// and each target's.
fn shipped_tables(manifest: &toml::Table) -> Vec<&toml::Table> {
    let own = ["dependencies", "build-dependencies"]
        .into_iter()
        .filter_map(|table| manifest.get(table).and_then(toml::Value::as_table));
    let targeted = manifest
        .get("target")
        .and_then(toml::Value::as_table)
        .into_iter()
        .flat_map(toml::Table::values)
        .filter_map(toml::Value::as_table)
        .flat_map(|target| {
            ["dependencies", "build-dependencies"]
                .into_iter()
                .filter_map(|table| target.get(table).and_then(toml::Value::as_table))
        });
    own.chain(targeted).collect()
}

/// Whether `table` enables the core's [`FEATURE`].
fn enables(table: &toml::Table) -> bool {
    table
        .get("lemonfiber-core")
        .and_then(|core| core.get("features"))
        .and_then(toml::Value::as_array)
        .is_some_and(|features| features.iter().any(|one| one.as_str() == Some(FEATURE)))
}

#[test]
fn nothing_that_ships_names_the_import_that_takes_its_root() {
    let ships = crates_that_ship();
    let naming: Vec<String> = shipped()
        .into_iter()
        .filter(|(path, _)| {
            ships
                .iter()
                .any(|name| path.starts_with(&format!("crates/{name}/")))
        })
        .filter(|(path, _)| !path.starts_with(DEFINED_IN))
        .filter(|(_, text)| text.contains(CHOOSING))
        .map(|(path, _)| path)
        .collect();
    assert!(
        naming.is_empty(),
        "these ship and name `{CHOOSING}`, which verifies authenticator metadata against a \
         root its caller hands it — import through `import`, which verifies against the \
         root this build ships: {naming:?}"
    );
}

#[test]
fn only_the_examples_enable_the_feature_that_exposes_it() {
    let root = workspace_root();
    let Ok(entries) = fs::read_dir(root.join("crates")) else {
        unreachable!("the workspace keeps its crates under crates/");
    };
    let mut enabling: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let text = fs::read_to_string(entry.path().join("Cargo.toml")).ok()?;
            let Ok(manifest) = text.parse::<toml::Table>() else {
                unreachable!("every crate manifest in the workspace parses");
            };
            (name != EXAMPLES && shipped_tables(&manifest).into_iter().any(enables)).then_some(name)
        })
        .collect();
    let Ok(workspace) = fs::read_to_string(root.join("Cargo.toml")) else {
        unreachable!("the workspace has a manifest");
    };
    let Ok(workspace) = workspace.parse::<toml::Table>() else {
        unreachable!("the workspace manifest parses");
    };
    if workspace
        .get("workspace")
        .and_then(|table| table.get("dependencies"))
        .and_then(toml::Value::as_table)
        .is_some_and(enables)
    {
        enabling.push("the workspace's own dependency table".to_owned());
    }
    assert!(
        enabling.is_empty(),
        "these enable the core's `{FEATURE}` feature, which exposes `{CHOOSING}`; only \
         {EXAMPLES} may, and every other crate takes it as a dev-dependency or not at all: \
         {enabling:?}"
    );
}
