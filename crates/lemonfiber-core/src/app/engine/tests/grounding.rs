//! Every place that starts a container asks for the data location first.

use std::path::{Path, PathBuf};

/// What asks whether the data location is there.
const ASKED: &str = "grounded::";

/// Each action that starts what mounts the data location.
const STARTS: [&str; 4] = [
    "Action::Start(",
    "Action::Restart(",
    "Action::Once(",
    "Action::Up",
];

/// Each way a command is run.
const RUNS: [&str; 4] = ["registry::ran(", "runner.run(", ".run(&", "pulled(ctx, "];

/// Each file that runs a start and leaves the asking to one it calls, with that call.
const ASKING_THROUGH: [(&str, &str); 1] = [("app/plugins/proving.rs", "readied(")];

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
        "let written = kept_or_made(",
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
        "unaway(ctx, found",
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
        "startable(ctx, &would",
        "super::minting::minted(",
    ),
    (
        "app/plugins/updating.rs",
        "grounded::over_a_plugin(",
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

/// Every file beneath `at` that holds no tests, by its path from the source directory.
fn files(at: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" && name != "test_support" {
                files(&path, found);
            }
        } else if name != "tests.rs"
            && Path::new(&name)
                .extension()
                .is_some_and(|ends| ends == "rs")
        {
            let named = path.strip_prefix(src()).unwrap_or(&path);
            found.push(named.to_string_lossy().replace('\\', "/"));
        }
    }
}

#[test]
fn every_file_that_runs_a_start_asks_whether_the_data_location_is_there() {
    let mut found = Vec::new();
    files(&src(), &mut found);
    let starting: Vec<(String, String)> = found
        .into_iter()
        .map(|file| {
            let source = production(&src().join(&file));
            (file, source)
        })
        .filter(|(_, source)| {
            STARTS.iter().any(|start| source.contains(start))
                && RUNS.iter().any(|run| source.contains(run))
        })
        .collect();
    for known in [
        "app/engine.rs",
        "settings/restarting.rs",
        "app/scheduled.rs",
    ] {
        assert!(
            starting.iter().any(|(file, _)| file == known),
            "{known} is no longer read as starting anything: {:?}",
            starting.iter().map(|(file, _)| file).collect::<Vec<_>>()
        );
    }

    let unasked: Vec<&String> = starting
        .iter()
        .filter(|(file, source)| {
            let through = ASKING_THROUGH
                .iter()
                .any(|(leaving, call)| leaving == file && source.contains(call));
            !source.contains(ASKED) && !through
        })
        .map(|(file, _)| file)
        .collect();
    assert!(
        unasked.is_empty(),
        "each of these starts a container without asking whether the data location is \
         there, which `grounded` answers: {unasked:?}"
    );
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
