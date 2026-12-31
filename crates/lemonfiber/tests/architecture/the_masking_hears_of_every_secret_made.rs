//! The masking hears of every secret the core makes.
//!
//! A service often complains about a new secret before anything has stored it. So the core makes
//! one through its context, which tells the masking before the secret goes anywhere.

use crate::source_tree::{production, sources, test_only};

/// Where the core lives.
const CORE: &str = "crates/lemonfiber-core/src/";

/// What makes a secret.
const MAKERS: &[&str] = &[
    "Claim::mint",
    "Secret::mint",
    "secret::generate",
    "seeding::mint(",
    "seeding::minted_as",
    "seeding::shapes(",
];

/// How the context is asked for one.
const THROUGH_THE_CONTEXT: &[&str] = &[".minting(", ".minting(|random|", ".minting(|random|{"];

/// Each file that makes one otherwise, and why the masking needs not hear of it there.
const BESIDE: &[(&str, &str)] = &[
    (
        "plugin/program/throwaway.rs",
        "what it makes lives as long as a container nobody keeps",
    ),
    (
        "plugin/recording/fronted/filling.rs",
        "a recording scrubs what it made",
    ),
    (
        "plugin/recording/fronted/preparing.rs",
        "a recording scrubs what it made",
    ),
    (
        "seed/services/administering.rs",
        "whoever asks for it tells the masking as it is kept, before it is handed over",
    ),
];

/// `text` without its comments, its white space and the modules its names are written with.
fn condensed(text: &str) -> String {
    let code: String = text
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .flat_map(str::chars)
        .filter(|one| !one.is_whitespace())
        .collect();
    ["crate::", "keys::", "plugin::"]
        .iter()
        .fold(code, |code, module| code.replace(module, ""))
}

/// Each maker `text` names past the context.
fn past_the_context(text: &str) -> Vec<&'static str> {
    let code = condensed(text);
    MAKERS
        .iter()
        .copied()
        .filter(|maker| {
            code.match_indices(maker).any(|(at, _)| {
                let before = code.get(..at).unwrap_or_default();
                !THROUGH_THE_CONTEXT
                    .iter()
                    .any(|asked| before.ends_with(asked))
            })
        })
        .collect()
}

#[test]
fn every_secret_the_core_makes_is_made_through_its_context() {
    let mut beside = Vec::new();
    for (path, text) in sources() {
        let path = path.to_string_lossy().replace('\\', "/");
        let Some(within) = path.strip_prefix(CORE) else {
            continue;
        };
        if test_only(std::path::Path::new(&path)) {
            continue;
        }
        let past = past_the_context(production(&text));
        if BESIDE.iter().any(|(named, _)| *named == within) {
            beside.extend((!past.is_empty()).then(|| within.to_owned()));
            continue;
        }
        assert!(
            past.is_empty(),
            "{path} makes a secret with {past:?}: make it through `ctx.minting`, so the masking \
             hears of it"
        );
    }
    let named: Vec<&str> = BESIDE.iter().map(|(named, _)| *named).collect();
    beside.sort();
    assert_eq!(beside, named, "a file in BESIDE makes no secret");
}

#[test]
fn a_secret_made_past_the_context_is_seen() {
    for made in [
        "let key = crate::secret::generate(ctx.seams.random.as_ref());",
        "let key = Secret::mint(random);",
        "ctx.other(crate::secret::generate)",
        "crate::plugin::seeding::shapes(&kept).minted(random, secret)",
    ] {
        assert_eq!(past_the_context(made).len(), 1, "{made}");
    }
    for made in [
        "ctx.minting(crate::secret::generate)",
        "self.ctx\n    .minting(\n        |random| { crate::plugin::seeding::shapes(&kept).minted(random, one) })",
        "/// As [`crate::secret::generate`] makes one.",
    ] {
        assert!(past_the_context(made).is_empty(), "{made}");
    }
}
