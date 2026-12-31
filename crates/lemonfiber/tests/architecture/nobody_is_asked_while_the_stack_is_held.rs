//! Nobody is asked anything at a keyboard while the stack is held, since whoever types keeps
//! every other operation waiting for as long as they take.
//!
//! Each function that holds the stack and each that reads the keyboard is listed here, and none
//! does both. What runs while the stack is held and could come to a question is listed with it,
//! and gives what it runs nobody to ask.

use std::collections::{BTreeMap, BTreeSet};

use syn::visit::Visit;

use crate::source_tree::{parsed, test_only};

/// Where the core lives.
const CORE: &str = "crates/lemonfiber-core/src/";

/// One function of the core, by its file and its name.
type At = (&'static str, &'static str);

/// Each function that holds the stack.
const HOLDING: [At; 8] = [
    ("app/engine/offered.rs", "answering"),
    ("app/engine/switch.rs", "switch"),
    ("app/restore.rs", "run"),
    ("backup/run.rs", "backup"),
    ("backup/run.rs", "existing"),
    ("stored/run.rs", "forget"),
    ("uninstall/run/removing.rs", "remove"),
    ("update/run/staging.rs", "apply"),
];

/// Each function that reads the keyboard.
const ASKING: [At; 9] = [
    ("app/admitting/signing_in.rs", "operator_proven"),
    ("app/admitting/signing_in.rs", "signed_in"),
    ("app/password.rs", "set"),
    ("app/plugins/demanding.rs", "run"),
    ("app/plugins/following.rs", "consented"),
    ("app/plugins/uncoded.rs", "asking"),
    ("app/plugins/uncoded.rs", "still"),
    ("keys/run/proving.rs", "proved"),
    ("seed/run/owning/coded.rs", "entered"),
];

/// The function that asks about a repair, through the context it wraps.
const ASKING_OF_A_REPAIR: At = ("repair/run.rs", "agreed");

/// Each function run while the stack is held that could come to a question: what a start claims,
/// what an install proves, and what a start installs.
const ASKING_NOBODY: [At; 3] = [
    ("app/engine/first.rs", "judged"),
    ("app/engine/installing.rs", "answer"),
    ("app/plugins/proving.rs", "claiming"),
];

/// What one function does about the stack and the keyboard.
#[derive(Default)]
struct Function {
    /// Whether it holds the stack.
    holds: bool,
    /// Whether it reads the keyboard of a context.
    asks: bool,
    /// Whether it gives what it runs nobody to ask.
    nobody: bool,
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

/// Whether `called` names the claim of the stack, through its module.
fn holding(called: &syn::Path) -> bool {
    let named: Vec<String> = called
        .segments
        .iter()
        .map(|one| one.ident.to_string())
        .collect();
    matches!(named.as_slice(), [.., module, last]
        if last == "claimed" && (module == "lock" || module == "engine"))
}

/// Whether `base` is a context, or the first field of what wraps one.
fn a_context(base: &syn::Expr) -> bool {
    match base {
        syn::Expr::Path(named) => named.path.is_ident("ctx"),
        syn::Expr::Field(field) => matches!(field.member, syn::Member::Unnamed(_)),
        _ => false,
    }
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

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let syn::Expr::Path(called) = call.func.as_ref() {
            if holding(&called.path) {
                self.here().holds = true;
            }
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        if call.method == "asking_nobody" {
            self.here().nobody = true;
        }
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_field(&mut self, field: &'ast syn::ExprField) {
        let named = matches!(&field.member, syn::Member::Named(name) if name == "asking");
        if named && a_context(&field.base) {
            self.here().asks = true;
        }
        syn::visit::visit_expr_field(self, field);
    }
}

/// Each function of the core that ships and that is `held`, by its file and its name.
fn those(held: impl Fn(&Function) -> bool) -> BTreeSet<(String, String)> {
    let mut every = BTreeSet::new();
    for (path, file) in parsed(CORE) {
        if test_only(&path) {
            continue;
        }
        let at = path.to_string_lossy().replace('\\', "/");
        let at = at.strip_prefix(CORE).unwrap_or(&at).to_owned();
        let mut read = Functions::default();
        read.visit_file(&file);
        for (name, function) in read.found {
            if held(&function) {
                every.insert((at.clone(), name));
            }
        }
    }
    every
}

fn listed(all: &[At]) -> BTreeSet<(String, String)> {
    all.iter()
        .map(|(file, name)| ((*file).to_owned(), (*name).to_owned()))
        .collect()
}

#[test]
fn no_function_that_holds_the_stack_reads_the_keyboard() {
    let holding = those(|function| function.holds);
    let mut every = ASKING.to_vec();
    every.push(ASKING_OF_A_REPAIR);

    assert_eq!(holding, listed(&HOLDING));
    assert_eq!(those(|function| function.asks), listed(&every));
    assert!(holding.is_disjoint(&listed(&every)));
}

#[test]
fn what_runs_while_the_stack_is_held_has_nobody_to_ask() {
    assert_eq!(those(|function| function.nobody), listed(&ASKING_NOBODY));
}
