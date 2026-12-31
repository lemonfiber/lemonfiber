//! Whatever starts a service of the project hands its command to the one place that asks for the
//! data drive right before it and looks again after it.
//!
//! What runs a program does so through the runner on the context. Each function of the core that
//! takes it is listed here, with what it runs, and none of them starts a service but the
//! launches themselves and the restart that puts a late drive right. One that is not listed
//! fails, and so does one that builds a start and runs a program beside it.

use std::collections::{BTreeMap, BTreeSet};

use syn::visit::Visit;

use crate::source_tree::{parsed, test_only};

/// Where the core lives.
const CORE: &str = "crates/lemonfiber-core/src/";

/// Where every start is launched.
const LAUNCHING: &str = "app/engine/launching.rs";

/// The acts that start a container.
const STARTS: [&str; 4] = ["Up", "Start", "Restart", "Once"];

/// Each other function that takes the runner, by its file and its name, with what it runs.
const RUNNING: [(&str, &str, &str); 21] = [
    ("app/ctx.rs", "new", "hands it to what reads this machine"),
    (
        "app/engine/declared.rs",
        "version",
        "asks Compose its version",
    ),
    (
        "app/engine/diagnosis.rs",
        "assembling",
        "hands it to the checks",
    ),
    (
        "app/engine/first.rs",
        "stopping",
        "stops a part nobody claimed",
    ),
    ("app/engine/parting.rs", "stopped", "stops one part"),
    (
        "app/engine/streaming.rs",
        "narrated",
        "runs a pull, or a start for a launch",
    ),
    ("app/engine/streaming.rs", "pull_progress", "pulls"),
    (
        "app/engine/switch.rs",
        "stopped",
        "stops what a switch leaves behind",
    ),
    ("app/plugins/git.rs", "ran", "runs git"),
    ("app/plugins/owing.rs", "stopped", "stops what owes a proof"),
    (
        "app/plugins/proving.rs",
        "removed",
        "takes a plugin's containers away",
    ),
    (
        "app/plugins/proving/waiting.rs",
        "waiting",
        "stops what waits for its form",
    ),
    (
        "app/project/handing.rs",
        "obeyed",
        "takes containers away or creates them",
    ),
    (
        "app/project/sweeping.rs",
        "taken_away",
        "takes containers away",
    ),
    ("app/replace.rs", "instead", "asks a program its version"),
    (
        "app/watch/held.rs",
        "ran",
        "stops, restarts or removes over a drive just looked at",
    ),
    (
        "settings/restarting.rs",
        "paused",
        "stops what a change is written under",
    ),
    ("uninstall/run/removing.rs", "ran", "takes the project away"),
    (
        "update/run/resting.rs",
        "told",
        "stops what the project does not hold",
    ),
    ("update/run/staging.rs", "fetched", "pulls"),
    (
        "update/run/staging.rs",
        "whole",
        "stops, and launches what it starts",
    ),
];

/// Each function that may hand a command to the one that narrates it: a launch, and a pull.
const NARRATING: [(&str, &str); 3] = [
    ("app/project/converging/fetching.rs", "fetched"),
    (LAUNCHING, "carried"),
    (LAUNCHING, "told"),
];

/// What one function takes, builds and calls.
#[derive(Default)]
struct Function {
    runs: bool,
    starts: bool,
    narrates: bool,
}

/// Every function of one file, by its name.
#[derive(Default)]
struct Functions {
    found: BTreeMap<String, Function>,
    within: Vec<String>,
}

impl Functions {
    fn here(&mut self) -> &mut Function {
        let name = self.within.last().cloned().unwrap_or_default();
        self.found.entry(name).or_default()
    }

    fn inside(&mut self, name: String, walk: impl FnOnce(&mut Self)) {
        self.within.push(name);
        walk(self);
        self.within.pop();
    }
}

/// Whether `field` is the runner on the context's seams.
fn runner(field: &syn::ExprField) -> bool {
    let named =
        |member: &syn::Member, name: &str| matches!(member, syn::Member::Named(one) if one == name);
    let on_seams = match field.base.as_ref() {
        syn::Expr::Field(base) => named(&base.member, "seams"),
        syn::Expr::Path(base) => base.path.is_ident("seams"),
        _ => false,
    };
    on_seams && named(&field.member, "runner")
}

impl<'ast> Visit<'ast> for Functions {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.inside(item.sig.ident.to_string(), |within| {
            syn::visit::visit_item_fn(within, item);
        });
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.inside(item.sig.ident.to_string(), |within| {
            syn::visit::visit_impl_item_fn(within, item);
        });
    }

    fn visit_pat(&mut self, _pattern: &'ast syn::Pat) {}

    fn visit_expr_field(&mut self, field: &'ast syn::ExprField) {
        if runner(field) {
            self.here().runs = true;
        }
        syn::visit::visit_expr_field(self, field);
    }

    fn visit_expr_path(&mut self, named: &'ast syn::ExprPath) {
        let segments: Vec<String> = (named.path.segments.iter())
            .map(|one| one.ident.to_string())
            .collect();
        if let [.., action, act] = segments.as_slice() {
            self.here().starts |= action == "Action" && STARTS.contains(&act.as_str());
        }
        self.here().narrates |= segments.last().is_some_and(|last| last == "narrated");
    }

    fn visit_macro(&mut self, called: &'ast syn::Macro) {
        let tokens = called.tokens.to_string();
        self.here().runs |= tokens.contains("seams . runner");
        self.here().narrates |= tokens.contains("narrated (");
    }
}

/// Every function of the core that ships, by its file and its name.
fn functions() -> BTreeMap<(String, String), Function> {
    let mut every = BTreeMap::new();
    for (path, file) in parsed(CORE) {
        if test_only(&path) {
            continue;
        }
        let at = path.to_string_lossy().replace('\\', "/");
        let at = at.strip_prefix(CORE).unwrap_or(&at).to_owned();
        let mut read = Functions::default();
        read.visit_file(&file);
        for (name, function) in read.found {
            every.insert((at.clone(), name), function);
        }
    }
    every
}

fn owned(file: &str, name: &str) -> (String, String) {
    (file.to_owned(), name.to_owned())
}

#[test]
fn a_function_runs_a_program_itself_only_where_it_is_listed_with_what_it_runs() {
    let every = functions();
    let runs: BTreeSet<(String, String)> = every
        .iter()
        .filter(|((file, _), function)| function.runs && file != LAUNCHING)
        .map(|(at, _)| at.clone())
        .collect();
    let listed: BTreeSet<(String, String)> = RUNNING
        .iter()
        .map(|(file, name, _)| owned(file, name))
        .collect();
    let unlisted: Vec<_> = runs.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&runs).collect();
    assert!(
        unlisted.is_empty(),
        "each of these runs a program itself; one that starts a service has to hand its command \
         to a launch, which asks for the data drive before it and looks after it: {unlisted:?}"
    );
    assert!(gone.is_empty(), "listed and running none now: {gone:?}");
}

#[test]
fn no_function_that_builds_a_start_runs_a_program_itself() {
    let beside: Vec<(String, String)> = functions()
        .into_iter()
        .filter(|((file, _), function)| file != LAUNCHING && function.runs && function.starts)
        .map(|(at, _)| at)
        .collect();
    assert!(
        beside.is_empty(),
        "each of these builds a start and runs a program beside it: {beside:?}"
    );
}

#[test]
fn only_a_launch_has_a_start_narrated() {
    let narrating: BTreeSet<(String, String)> = functions()
        .into_iter()
        .filter(|(_, function)| function.narrates)
        .map(|(at, _)| at)
        .collect();
    let listed: BTreeSet<(String, String)> = NARRATING
        .iter()
        .map(|(file, name)| owned(file, name))
        .collect();
    assert_eq!(narrating, listed);
}
