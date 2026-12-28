//! What an operation holding the stack carries out goes with its claim.
//!
//! An operation within one that holds the stack claims nothing of its own, because the context
//! it is handed says the stack is held. One handed any other context would wait for the very
//! operation it is part of, until it was refused. So wherever the core claims the stack, the
//! same function hands on the context that says so.

use crate::source_tree::{production, sources, test_only};

/// Where the core is.
const CORE: &str = "crates/lemonfiber-core/src/";

/// What a claim is kept as, and what hands it on.
const KEPT: &str = "let claim = ";
const HANDED_ON: &str = ".holding(&claim)";

/// Each function of `text` that claims the stack, by its first line, and whether it hands the
/// claim on.
fn claiming(text: &str) -> Vec<(String, bool)> {
    text.split("\n}\n")
        .filter(|body| {
            body.lines()
                .any(|line| line.trim_start().starts_with(KEPT) && line.contains("claimed("))
        })
        .map(|body| {
            let named = body.lines().rfind(|line| line.contains("fn "));
            (
                named.unwrap_or_default().trim().to_owned(),
                body.contains(HANDED_ON),
            )
        })
        .collect()
}

#[test]
fn whatever_claims_the_stack_hands_its_claim_on() {
    let mut found = 0;
    let mut kept_back = Vec::new();
    for (path, text) in sources() {
        let at = path.to_string_lossy().replace('\\', "/");
        if !at.starts_with(CORE) || test_only(&path) {
            continue;
        }
        for (function, handed_on) in claiming(production(&text)) {
            found += 1;
            if !handed_on {
                kept_back.push(format!("{at}: {function}"));
            }
        }
    }

    assert!(found >= 10, "only {found} places that claim the stack");
    assert!(
        kept_back.is_empty(),
        "these claim the stack and do not hand it on, so an operation within them waits for \
         itself:\n{}",
        kept_back.join("\n")
    );
}

#[test]
fn a_claim_kept_back_is_found_and_one_handed_on_is_not() {
    let text = "async fn kept() {\n    let claim = claimed(ctx, IT).await?;\n    work(ctx);\n}\n\
                async fn handed() {\n    let claim = claimed(ctx, IT).await?;\n    \
                work(&ctx.holding(&claim));\n}\n";
    let found: Vec<bool> = claiming(text).into_iter().map(|(_, on)| on).collect();
    assert_eq!(found, [false, true]);
}
