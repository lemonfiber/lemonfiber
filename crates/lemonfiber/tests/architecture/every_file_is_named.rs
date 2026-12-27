//! Every Rust file is one the compiler reads.
//!
//! A file no module names compiles nowhere: its tests never run and its code is never
//! linted, and nothing says so. Each file is named by a `mod`, by a `#[path]`, by an
//! `include!` or by a macro that writes a module for each name it is given, or it is one
//! cargo builds by where it is.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use syn::{Expr, ExprLit, Item, ItemMacro, ItemMod, Lit, Meta};

use crate::source_tree::parsed;

/// The directories of a crate each file of which cargo builds on its own.
const BUILT_ALONE: [&str; 4] = ["tests", "examples", "benches", "src/bin"];

/// `path` with each `..` taken against what stands before it.
fn plain(path: &Path) -> PathBuf {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                plain.pop();
            }
            other => plain.push(other),
        }
    }
    plain
}

/// `path`'s last part, without its extension.
fn stem(path: &Path) -> &str {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default()
}

/// Whether cargo builds `path` by where it is: a crate's root, its build script, or a file
/// or the `main.rs` of a directory in one of [`BUILT_ALONE`].
fn built_alone(path: &Path) -> bool {
    let within: PathBuf = path.components().skip(2).collect();
    let holding = within.parent().unwrap_or(&within);
    let alone = |directory: &Path| BUILT_ALONE.iter().any(|one| directory == Path::new(one));
    match stem(&within) {
        "lib" => holding == Path::new("src"),
        "build" => holding == Path::new(""),
        "main" => holding == Path::new("src") || holding.parent().is_some_and(alone),
        _ => alone(holding),
    }
}

/// The file an item's `#[path]` names, where it has one.
fn pointed(module: &ItemMod) -> Option<String> {
    module.attrs.iter().find_map(|attribute| {
        let Meta::NameValue(named) = &attribute.meta else {
            return None;
        };
        match &named.value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(at), ..
            }) if named.path.is_ident("path") => Some(at.value()),
            _ => None,
        }
    })
}

/// Every name in what `invoked` is given.
fn names(invoked: &ItemMacro) -> Vec<String> {
    invoked
        .mac
        .tokens
        .to_string()
        .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether `declared` is a macro writing a module file's name from what it is given.
fn writes_modules(declared: &ItemMacro) -> bool {
    declared.ident.is_some()
        && declared
            .mac
            .tokens
            .to_string()
            .split_whitespace()
            .collect::<String>()
            .contains("mod$")
}

/// Every file a `#[path]` of `items`, in a file standing in `directory`, names.
fn pointings(items: &[Item], directory: &Path) -> Vec<PathBuf> {
    items
        .iter()
        .filter_map(|item| match item {
            Item::Mod(module) => pointed(module),
            _ => None,
        })
        .map(|at| plain(&directory.join(at)))
        .collect()
}

/// Every file `items` name, in a file standing in `directory` whose modules stand in each of
/// `beneath`.
fn named(items: &[Item], directory: &Path, beneath: &[PathBuf]) -> Vec<PathBuf> {
    let writing: BTreeSet<String> = items
        .iter()
        .filter_map(|item| match item {
            Item::Macro(declared) if writes_modules(declared) => {
                declared.ident.as_ref().map(ToString::to_string)
            }
            _ => None,
        })
        .collect();
    let files = |name: &str| -> Vec<PathBuf> {
        beneath
            .iter()
            .flat_map(|at| [at.join(format!("{name}.rs")), at.join(name).join("mod.rs")])
            .collect()
    };
    items
        .iter()
        .flat_map(|item| match item {
            Item::Mod(module) => {
                let name = module.ident.to_string();
                let name = name.trim_start_matches("r#");
                if let Some((_, inside)) = &module.content {
                    let beneath: Vec<PathBuf> = beneath.iter().map(|at| at.join(name)).collect();
                    let directory = beneath.first().cloned().unwrap_or_default();
                    return named(inside, &directory, &beneath);
                }
                pointed(module).map_or_else(|| files(name), |at| vec![plain(&directory.join(at))])
            }
            Item::Macro(invoked) if invoked.mac.path.is_ident("include") => invoked
                .mac
                .parse_body::<syn::LitStr>()
                .map(|at| vec![plain(&directory.join(at.value()))])
                .unwrap_or_default(),
            Item::Macro(invoked)
                if invoked
                    .mac
                    .path
                    .get_ident()
                    .is_some_and(|name| writing.contains(&name.to_string())) =>
            {
                names(invoked).iter().flat_map(|name| files(name)).collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

/// Each of `files` nothing names and cargo does not build on its own.
fn unnamed(files: &[(PathBuf, syn::File)]) -> Vec<PathBuf> {
    let pointed: BTreeSet<PathBuf> = files
        .iter()
        .flat_map(|(path, file)| pointings(&file.items, path.parent().unwrap_or(path)))
        .collect();
    let named: BTreeSet<PathBuf> = files
        .iter()
        .flat_map(|(path, file)| {
            let directory = path.parent().unwrap_or(path);
            let mut beneath = Vec::new();
            if built_alone(path) || stem(path) == "mod" || pointed.contains(path) {
                beneath.push(directory.to_path_buf());
            }
            if !built_alone(path) && stem(path) != "mod" {
                beneath.push(directory.join(stem(path)));
            }
            named(&file.items, directory, &beneath)
        })
        .collect();
    files
        .iter()
        .map(|(path, _)| path)
        .filter(|path| !named.contains(*path) && !built_alone(path))
        .cloned()
        .collect()
}

#[test]
fn every_file_is_named_by_a_module_or_built_on_its_own() {
    let files = parsed("crates");
    assert!(files.len() > 10);

    let unnamed = unnamed(&files);

    assert!(
        unnamed.is_empty(),
        "nothing compiles these files, so name each in its module or delete it: {unnamed:?}"
    );
}

#[test]
fn a_file_nothing_names_is_the_only_one_found() {
    let files: Vec<(PathBuf, syn::File)> = [
        (
            "crates/one/src/lib.rs",
            "mod plain; mod folder; pub mod r#type; mod inline { mod within; } \
             #[path = \"../elsewhere/pointed.rs\"] mod other; \
             include!(\"written.rs\"); \
             macro_rules! families { ($($name:ident),*) => { $(pub mod $name;)* }; } \
             families! { first, second }",
        ),
        ("crates/one/build.rs", "fn main() {}"),
        ("crates/one/src/plain.rs", "mod beneath;"),
        ("crates/one/src/plain/beneath.rs", ""),
        ("crates/one/src/folder/mod.rs", ""),
        ("crates/one/src/type.rs", ""),
        ("crates/one/src/inline/within.rs", ""),
        ("crates/one/elsewhere/pointed.rs", ""),
        ("crates/one/src/written.rs", ""),
        ("crates/one/src/first.rs", ""),
        ("crates/one/src/second.rs", ""),
        ("crates/one/src/bin/tool.rs", ""),
        ("crates/one/tests/alone.rs", ""),
        ("crates/one/tests/suite/main.rs", "mod part;"),
        ("crates/one/tests/suite/part.rs", ""),
        ("crates/one/src/orphan.rs", ""),
        ("crates/one/src/plain/tests.rs", ""),
        ("crates/one/tests/suite/orphan.rs", ""),
    ]
    .into_iter()
    .map(|(path, text)| {
        let Ok(file) = syn::parse_file(text) else {
            unreachable!("{path} is Rust");
        };
        (PathBuf::from(path), file)
    })
    .collect();

    assert_eq!(
        unnamed(&files),
        [
            "crates/one/src/orphan.rs",
            "crates/one/src/plain/tests.rs",
            "crates/one/tests/suite/orphan.rs",
        ]
        .map(PathBuf::from)
    );
}
