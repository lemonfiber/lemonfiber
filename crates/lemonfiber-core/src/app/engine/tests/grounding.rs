//! Every act that starts a container asks for the data location before it changes anything.

use std::path::{Path, PathBuf};

/// Each start that asks at a moment of its own, with what it asks and the first thing it
/// does that a refusal has to come before.
const BEFORE: [(&str, &str, &str); 23] = [
    (
        "app/project/handing.rs",
        "grounded::over(",
        "Action::Remove(",
    ),
    (
        "app/project/converging.rs",
        "grounded::over(",
        "fetched(ctx, &going",
    ),
    (
        "app/project/behind.rs",
        "grounded::over(",
        "fetched(ctx, &again",
    ),
    (
        "app/engine/switch.rs",
        "grounded::once(",
        "super::before(ctx, &Action::Up",
    ),
    (
        "update/run/staging.rs",
        "grounded::once(",
        "fetched(ctx, taking).await",
    ),
    (
        "app/putting_back.rs",
        "running::unstartable(",
        "halted(ctx, changes, run",
    ),
    (
        "settings/changing.rs",
        "grounded::over(",
        "writing::networked(",
    ),
    (
        "settings/entering.rs",
        "grounded::over(",
        "writing::networked(",
    ),
    (
        "seed/run/extraction.rs",
        ".applied(ctx, ",
        "watching.watch(curated)",
    ),
    (
        "seed/run/fronting.rs",
        ".applied(ctx, ",
        "fronting.apply(&wanted)",
    ),
    (
        "seed/run/routing_out.rs",
        ".away(ctx)",
        "journalled(ctx, service, route",
    ),
    ("seed/run/rendering.rs", ".away(ctx)", "rendering_seeded("),
    ("seed/run/securing.rs", ".applied(ctx, ", ".secure()"),
    (
        "seed/run/encrypting.rs",
        "::away(ctx",
        ".serve_tls(path, pin)",
    ),
    (
        "seed/run/plex_linking.rs",
        "::away(ctx",
        "kept_or_made(ctx.seams",
    ),
    (
        "seed/run/automating.rs",
        "tool.away(ctx)",
        "client(ctx, &tool, &one",
    ),
    (
        "seed/run/quality.rs",
        "syncer.away(ctx)",
        "reconciling::recorded(",
    ),
    ("wiring/run.rs", "grounded::over(", "writing::networked("),
    (
        "app/credentials.rs",
        "unstartable(ctx, found",
        "certifying::rotate(",
    ),
    (
        "app/credentials/minting.rs",
        "away == Away::Refuses",
        "held_anew(ctx, installed",
    ),
    (
        "app/plugins/granting.rs",
        "grounded::over(",
        "journalled(ctx, plugin, &[], std::slice",
    ),
    (
        "app/plugins/installing.rs",
        "startable::first(",
        "super::minting::minted(",
    ),
    (
        "app/plugins/updating.rs",
        "startable::again(",
        "proving::removed(",
    ),
];

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// What the file at `path` runs outside its tests, without its comments.
fn production(path: &Path) -> String {
    let source = std::fs::read_to_string(path).unwrap_or_default();
    let source = source
        .split_once("mod tests {")
        .map_or(source.as_str(), |(before, _)| before);
    source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn a_change_that_starts_something_asks_before_it_writes_or_stops_anything() {
    for (file, asks, first) in BEFORE {
        let source = production(&src().join(file));
        let (asked, acted) = (source.find(asks), source.find(first));
        assert!(
            asked.is_some() && acted.is_some() && asked < acted,
            "{file}: {asks} at {asked:?}, {first} at {acted:?}"
        );
    }
}
