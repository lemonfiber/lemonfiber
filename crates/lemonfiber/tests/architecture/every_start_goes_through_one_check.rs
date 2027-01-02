//! Whatever starts a service of the project first takes away each stopped container whose
//! network went, since the engine refuses to start one.
//!
//! The act a start is, is named in code by building `Action::Up`, `Action::Start` or
//! `Action::Restart`. Each function building one is listed here: with the function that
//! carries it out and the check that one makes, or with why nothing is started by it. One
//! that is not listed fails, and so does one whose check is no longer made there.

use std::collections::{BTreeMap, BTreeSet};

use syn::visit::Visit;

use crate::source_tree::{parsed, test_only};

/// Where the core lives.
const CORE: &str = "crates/lemonfiber-core/src/";

/// The acts that start a container already there.
const STARTS: [&str; 3] = ["Up", "Start", "Restart"];

/// One function of the core, by its file and its name.
type At = (&'static str, &'static str);

/// Each function carrying out a start it builds or is handed, by its file and its name, with
/// the check it makes before it runs one.
const CARRIED: [(At, At, &str); 19] = [
    (("app.rs", "routed"), WORKED, "carried_out"),
    (("app/boot.rs", "tried"), WORKED, "carried_out"),
    (("app/engine/offered.rs", "restarted"), WORKED, "restarting"),
    (
        ("app/engine/offered.rs", "restarted"),
        ("app/engine/recreated.rs", "restarting"),
        "created_anew",
    ),
    (
        ("app/project/carrying/again.rs", "started_again"),
        ("app/project/carrying/again.rs", "started_again"),
        "created_anew",
    ),
    (("app/engine/offered.rs", "up"), WORKED, "carried_out"),
    (
        ("app/engine/invoking.rs", "started_alone"),
        ("app/engine/invoking.rs", "started_alone"),
        "carried_out",
    ),
    (
        ("app/engine/parting.rs", "ran"),
        ("app/engine/parting.rs", "ran"),
        "let_go",
    ),
    (
        ("app/engine/switch.rs", "moving"),
        ("app/engine/switch.rs", "moving"),
        "carried_out",
    ),
    (
        ("app/plugins/proving.rs", "started"),
        ("app/plugins/proving/readying.rs", "readied"),
        "renewed",
    ),
    (
        ("app/plugins/proving/bringing.rs", "up_from"),
        ("app/plugins/proving/readying.rs", "readied"),
        "renewed",
    ),
    (
        ("app/plugins/updating/swapping/closed.rs", "withdrawn"),
        ("app/plugins/updating/swapping/closed.rs", "withdrawn"),
        "let_go",
    ),
    (
        ("app/plugins/proving/restarting.rs", "restarted"),
        ("app/plugins/proving/restarting.rs", "restarted"),
        "created_anew",
    ),
    (
        ("seed/run/restarting.rs", "restart_as"),
        ("seed/run/restarting.rs", "restart_as"),
        "created_anew",
    ),
    (
        ("settings/restarting.rs", "ran"),
        ("settings/restarting.rs", "ran"),
        "carried_out",
    ),
    (
        ("update/run/resting.rs", "captured"),
        ("update/run/staging.rs", "whole"),
        "carried_out",
    ),
    (
        ("update/run/staging.rs", "moved"),
        ("update/run/staging.rs", "whole"),
        "carried_out",
    ),
    (
        ("update/run/staging/one.rs", "readied"),
        ("update/run/staging/one.rs", "readied"),
        "carried_out",
    ),
    (
        ("update/run/staging.rs", "steps"),
        ("update/run/staging/one.rs", "readied"),
        "carried_out",
    ),
];

/// The function every start, stop and restart of named forms is carried out by.
const WORKED: At = ("app/engine.rs", "worked");

/// Each function building one that starts nothing with it, with why.
const STARTING_NOTHING: [(At, &str); 11] = [
    (
        ("app/at_work.rs", "locks"),
        "asks which locks a command holds while it runs",
    ),
    (
        ("app/engine/accompanied.rs", "carried"),
        "widens the act it is handed, which its caller carries out",
    ),
    (
        ("app/engine/accompanied.rs", "joined"),
        "widens the act it is handed, which its caller carries out",
    ),
    (
        ("app/engine/egressed.rs", "carried"),
        "widens the act it is handed, which its caller carries out",
    ),
    (
        ("app/engine/holding.rs", "leaving_held"),
        "narrows the act it is handed, which its caller carries out",
    ),
    (
        ("app/engine/switch.rs", "answered"),
        "asks whether a fence can be held for one",
    ),
    (
        ("app/engine/switch.rs", "noted"),
        "keeps on record what one its caller carried out came to",
    ),
    (
        ("app/plugins/planned.rs", "fenced"),
        "asks what a fence would hold back of one",
    ),
    (
        ("app/putting_back.rs", "carried_out"),
        "asks whether the data location is there for one",
    ),
    (
        ("app/underneath.rs", "stack"),
        "reads what one would run, on a rehearsal",
    ),
    (
        ("seed/run/restarting.rs", "restarted"),
        "asks whether the gate would admit one",
    ),
];

/// The one that takes every container away before it starts it again, so none is stopped.
const TAKEN_AWAY_FIRST: At = ("app/project/handing.rs", "recreated");

/// The one starting again only the container it stopped itself to copy the service's files, none
/// having been taken away since.
const STOPPED_ITSELF: At = ("app/project/carrying/one.rs", "carried");

/// The one function starting a container by the engine's id for it, with the check it makes.
const BY_ID: (At, &str) = (("update/run/resting.rs", "unparked"), "loose");

/// Each other function saying the word the engine starts a container with, with what it says
/// it for.
const SAYING_START: [(At, &str); 2] = [
    (
        ("app/rehearsal.rs", "described"),
        "names what a start reports",
    ),
    (
        ("update/run/resting.rs", "left_down"),
        "names the command the operator runs",
    ),
];

/// What one function builds and calls.
#[derive(Default)]
struct Function {
    /// Whether it builds an act that starts something.
    starts: bool,
    /// Whether it says the word the engine starts a container by its id with.
    says_start: bool,
    /// Every function and method it calls, by its last name.
    calls: BTreeSet<String>,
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

/// Whether `path` names an act that starts something.
fn starting(path: &syn::Path) -> bool {
    let named: Vec<String> = path
        .segments
        .iter()
        .map(|one| one.ident.to_string())
        .collect();
    matches!(named.as_slice(), [.., action, act] if action == "Action" && STARTS.contains(&act.as_str()))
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

    fn visit_expr_binary(&mut self, compared: &'ast syn::ExprBinary) {
        if !matches!(compared.op, syn::BinOp::Eq(_) | syn::BinOp::Ne(_)) {
            syn::visit::visit_expr_binary(self, compared);
        }
    }

    fn visit_expr_path(&mut self, named: &'ast syn::ExprPath) {
        if starting(&named.path) {
            self.here().starts = true;
        }
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let syn::Expr::Path(called) = call.func.as_ref()
            && let Some(last) = called.path.segments.last()
        {
            let name = last.ident.to_string();
            self.here().calls.insert(name);
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let name = call.method.to_string();
        self.here().calls.insert(name);
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_lit_str(&mut self, said: &'ast syn::LitStr) {
        if said.value() == "start" {
            self.here().says_start = true;
        }
    }

    fn visit_macro(&mut self, called: &'ast syn::Macro) {
        let told_apart = called.path.is_ident("matches");
        let tokens = called.tokens.to_string();
        let builds = STARTS.iter().any(|act| {
            tokens
                .split(&format!("Action :: {act}"))
                .skip(1)
                .any(|after| !after.starts_with(|next: char| next.is_alphanumeric() || next == '_'))
        });
        if builds && !told_apart {
            self.here().starts = true;
        }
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

fn owned((file, name): (&str, &str)) -> (String, String) {
    (file.to_owned(), name.to_owned())
}

#[test]
fn every_function_starting_a_service_makes_the_check_or_is_listed_with_why_it_starts_none() {
    let every = functions();
    let builds: BTreeSet<(String, String)> = every
        .iter()
        .filter(|(_, function)| function.starts)
        .map(|(at, _)| at.clone())
        .collect();
    let listed: BTreeSet<(String, String)> = CARRIED
        .iter()
        .map(|(builder, ..)| owned(*builder))
        .chain(STARTING_NOTHING.iter().map(|(builder, _)| owned(*builder)))
        .chain([owned(TAKEN_AWAY_FIRST), owned(STOPPED_ITSELF)])
        .collect();

    let unlisted: Vec<_> = builds.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&builds).collect();
    assert!(
        unlisted.is_empty(),
        "each of these builds a start or a restart and is not listed with the check that takes \
         away a stopped container whose network went: {unlisted:?}"
    );
    assert!(gone.is_empty(), "listed and building none now: {gone:?}");
}

#[test]
fn each_function_carrying_a_start_out_makes_its_check() {
    let every = functions();
    let makes = |at: (&str, &str), check: &str| {
        every
            .get(&owned(at))
            .is_some_and(|function| function.calls.contains(check))
    };
    let unchecked: Vec<_> = CARRIED
        .iter()
        .filter(|(_, by, check)| !makes(*by, check))
        .collect();

    assert!(unchecked.is_empty(), "{unchecked:?}");
    let (file, name) = TAKEN_AWAY_FIRST;
    assert!(makes((file, name), "Remove"), "{file}, {name}");
    let (file, name) = STOPPED_ITSELF;
    assert!(makes((file, name), "stopped"), "{file}, {name}");
}

#[test]
fn a_container_is_started_by_its_id_in_one_place_and_that_one_makes_the_check() {
    let every = functions();
    let (at, check) = BY_ID;
    let saying: BTreeSet<(String, String)> = every
        .iter()
        .filter(|(_, function)| function.says_start)
        .map(|(at, _)| at.clone())
        .collect();
    let listed: BTreeSet<(String, String)> = SAYING_START
        .iter()
        .map(|(at, _)| owned(*at))
        .chain([owned(at)])
        .collect();

    assert_eq!(saying, listed);
    assert!(
        every
            .get(&owned(at))
            .is_some_and(|function| function.calls.contains(check))
    );
}
