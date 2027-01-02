//! Which file may name the outside world.
//!
//! Apart from the manifest rules beside it because this reads the code itself: the
//! crate graph settles whether a dependency may be reached at all, and this settles
//! where inside a crate it may be reached *from*. One home per dependency.
//!
//! That is not provable from a manifest — both crates already carry what this
//! confines — so the corpus has to be the files, and a rule of this shape is only as
//! honest as the corpus it swept. It says what it read before what it found.

use std::collections::BTreeSet;
use std::path::Path;

use syn::visit::Visit;

use crate::source_tree::{parsed, test_only};

/// Every path a file names — in a `use`, a type or an expression — as its segments
/// joined with `::`.
#[derive(Default)]
struct Named {
    paths: BTreeSet<String>,
}

impl Named {
    fn of(file: &syn::File) -> Self {
        let mut named = Self::default();
        named.visit_file(file);
        named
    }

    /// Whether any path the file names starts with `prefix`.
    fn reaches(&self, prefix: &str) -> bool {
        self.paths
            .iter()
            .any(|path| path == prefix || path.starts_with(&format!("{prefix}::")))
    }

    fn used(&mut self, tree: &syn::UseTree, above: &str) {
        let joined = |name: &syn::Ident| {
            if above.is_empty() {
                name.to_string()
            } else {
                format!("{above}::{name}")
            }
        };
        match tree {
            syn::UseTree::Path(path) => self.used(&path.tree, &joined(&path.ident)),
            syn::UseTree::Name(name) => {
                self.paths.insert(joined(&name.ident));
            }
            syn::UseTree::Rename(rename) => {
                self.paths.insert(joined(&rename.ident));
            }
            syn::UseTree::Glob(_) => {
                self.paths.insert(above.to_owned());
            }
            syn::UseTree::Group(group) => {
                for item in &group.items {
                    self.used(item, above);
                }
            }
        }
    }
}

impl<'ast> Visit<'ast> for Named {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.used(&item.tree, "");
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let joined: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        self.paths.insert(joined.join("::"));
        syn::visit::visit_path(self, path);
    }
}

/// Files whose path contains any of `segments`.
fn outside(path: &Path, segments: &[&str]) -> bool {
    let text = path.to_string_lossy().replace('\\', "/");
    !segments.iter().any(|segment| text.contains(segment))
}
/// Each external dependency has exactly one legitimate home.
///
/// Without this, "compose invocation and engine access live in separate modules"
/// is a sentence in a document. With it, a subsystem that grows its own way out
/// to the network fails the build.
///
/// Both crates are read, and it matters which: the strong half of this rule is now
/// the crate graph rather than this scan — the core cannot reach the network because
/// it does not depend on anything that can, which the rule below states. What is left
/// here is the narrow half, that each dependency has one home inside the crate that is
/// allowed to hold it, and the scan must follow the files to keep saying so.
#[test]
fn talking_to_the_outside_world_only_happens_in_adapters() {
    let confined: [(&str, &[&str]); 10] = [
        ("tokio::process", &["lemonfiber-adapters/src/process.rs"]),
        (
            "std::process::Command",
            &["lemonfiber-adapters/src/process.rs"],
        ),
        (
            "bollard",
            &[
                "lemonfiber-adapters/src/docker.rs",
                "lemonfiber-adapters/src/docker/exec.rs",
                "lemonfiber-adapters/src/docker/translate.rs",
                "lemonfiber-adapters/src/docker/images.rs",
                "lemonfiber-adapters/src/docker/networks.rs",
                "lemonfiber-adapters/src/docker/volumes.rs",
                "lemonfiber-adapters/src/docker/presence.rs",
                "lemonfiber-adapters/src/docker/mounts.rs",
                "lemonfiber-adapters/src/docker/program.rs",
                "lemonfiber-adapters/src/docker/serving.rs",
                "lemonfiber-adapters/src/docker/serving/checking.rs",
                "lemonfiber-adapters/src/docker/ssh.rs",
                "lemonfiber-adapters/src/docker/standing_in.rs",
                "lemonfiber-adapters/src/docker/trees.rs",
            ],
        ),
        ("reqwest", &["lemonfiber-adapters/src/http.rs"]),
        ("sysinfo", &["lemonfiber-adapters/src/filesystem.rs"]),
        // The TLS the HTTP and NNTP adapters both wrap a connection in, and the
        // reason a static Linux build carries no system TLS.
        ("rustls", &["lemonfiber-adapters/src/tls.rs"]),
        ("webpki_roots", &["lemonfiber-adapters/src/tls.rs"]),
        // Not an adapter — YAML is a format, and reading or writing one is pure.
        // Confined for the same reason the rest are: the operator's overlay is read in
        // one file and every generated document is written in another, and the day
        // something else wants either, it asks the module that already knows how.
        (
            "serde_norway",
            &["project/overlay.rs", "project/document.rs"],
        ),
        // Nor is this one. Hashing a password is pure, and it is confined for a
        // sharper reason than the rest: a second place that hashed one its own way
        // would be a second set of parameters, and the weaker of the two would be
        // invisible in everything it produced.
        (
            "lunarlight_crypto::password",
            &["lemonfiber-core/src/admission.rs"],
        ),
        ("argon2", &[]),
    ];

    let read: Vec<(std::path::PathBuf, Named)> = parsed("crates/lemonfiber-core")
        .into_iter()
        .chain(parsed("crates/lemonfiber-adapters"))
        .filter(|(path, _)| !test_only(path))
        .map(|(path, file)| (path, Named::of(&file)))
        .collect();
    assert!(
        read.iter().any(|(_, named)| named.reaches("bollard")),
        "no file names the engine client, so this is reading the wrong tree"
    );
    for (crate_name, permitted) in confined {
        for (path, named) in &read {
            assert!(
                !(named.reaches(crate_name) && outside(path, permitted)),
                "`{crate_name}` is reached from {} — it belongs only in {permitted:?}",
                path.display()
            );
        }
    }
}
