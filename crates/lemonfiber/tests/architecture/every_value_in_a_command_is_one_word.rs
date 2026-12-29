//! Every value put into a command somebody is told to type is written as one word of it.
//!
//! A service, a plugin, a setting and a person are named by somebody else, and whoever copies
//! a line runs what stands in it. So a value in a command is a constant of this product, or
//! goes through the one function that writes a word for a shell.

use clap::Command;
use syn::visit::Visit;

use crate::a_port_is_faked_in_one_place::gated;
use crate::every_command_named_is_one::{command_line, ended, many, NAMED, PRODUCT};
use crate::source_tree::{crates_that_ship, in_a_crate_that_ships, parsed, test_only};

/// The functions that write a value as words of a command.
const WRITERS: [&str; 2] = ["word", "words"];

/// A value a message puts into a command.
#[derive(Debug, PartialEq, Eq)]
enum Value {
    /// The value of this name, captured in the message itself.
    Named(String),
    /// The argument at this place after the message.
    Placed(usize),
}

/// Each value `said` puts into a command `line` takes.
fn values(line: &Command, said: &str) -> Vec<Value> {
    let said = said.replace(PRODUCT, NAMED);
    said.match_indices(NAMED)
        .flat_map(|(at, _)| {
            let from = at + NAMED.len();
            let (before, after) = said.split_at(from);
            let after = after.split(['`', '\n']).next().unwrap_or(after);
            within(line, before, after)
        })
        .collect()
}

/// Each value `typed`, the words after the product's name, holds where `line` takes one, with
/// `before` what the message says ahead of them.
fn within(line: &Command, before: &str, typed: &str) -> Vec<Value> {
    let mut found = Vec::new();
    let mut command = line;
    let mut filled = 0;
    let mut valued = false;
    let mut passed = before.to_owned();
    for (at, written) in typed.split(' ').enumerate() {
        let word = ended(written);
        let flag = word.strip_prefix("--").filter(|_| !valued);
        if let Some(flag) = flag {
            let name = flag.split('=').next().unwrap_or(flag);
            valued = !flag.contains('=')
                && command
                    .get_arguments()
                    .find(|one| one.get_long() == Some(name))
                    .is_some_and(|one| one.get_action().takes_values());
            found.extend(held(&passed, word));
        } else if valued {
            valued = false;
            found.extend(held(&passed, word));
        } else if let Some(next) = command.find_subcommand(word) {
            command = next;
            filled = 0;
        } else if at == 0 {
            break;
        } else if let Some(argument) = command.get_positionals().nth(filled) {
            let values = held(&passed, word);
            if many(argument) {
                if values.is_empty() {
                    break;
                }
            } else {
                filled += 1;
            }
            found.extend(values);
        } else {
            break;
        }
        if word != written {
            break;
        }
        passed.push_str(written);
        passed.push(' ');
    }
    found
}

/// Each value `word` holds, `before` what the message says ahead of it.
fn held(before: &str, word: &str) -> Vec<Value> {
    let mut found = Vec::new();
    let mut placed = before.matches("{}").count() + before.matches("{:").count();
    for part in word.split('{').skip(1) {
        match part.split('}').next().unwrap_or_default() {
            "" => {
                found.push(Value::Placed(placed));
                placed += 1;
            }
            name => found.push(Value::Named(name.to_owned())),
        }
    }
    found
}

/// Whether `name` is one a constant is given.
fn constant(name: &str) -> bool {
    name.chars()
        .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_')
}

/// Whether `value` is a constant, or what one of the writers returns.
fn written(value: &syn::Expr) -> bool {
    let named = |of: &syn::Expr, is: &dyn Fn(&str) -> bool| match of {
        syn::Expr::Path(path) => path
            .path
            .segments
            .last()
            .is_some_and(|last| is(&last.ident.to_string())),
        _ => false,
    };
    match value {
        syn::Expr::Call(call) => named(&call.func, &|name| WRITERS.contains(&name)),
        other => named(other, &constant),
    }
}

/// The values one file puts into commands: how many, and each that is not written as a word.
struct Commands<'a> {
    line: &'a Command,
    read: usize,
    raw: Vec<String>,
}

impl Commands<'_> {
    fn judge(&mut self, said: &str, arguments: &[&syn::Expr]) {
        for value in values(self.line, said) {
            self.read += 1;
            let kept = match &value {
                Value::Named(name) => constant(name),
                Value::Placed(at) => arguments.get(*at).is_some_and(|one| written(one)),
            };
            if !kept {
                self.raw.push(format!("{value:?} in {said:?}"));
            }
        }
    }
}

impl<'ast> Visit<'ast> for Commands<'_> {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if !gated(&item.attrs) {
            syn::visit::visit_item_mod(self, item);
        }
    }

    fn visit_macro(&mut self, called: &'ast syn::Macro) {
        let Ok(given) = called.parse_body_with(
            syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated,
        ) else {
            return;
        };
        let given: Vec<&syn::Expr> = given.iter().collect();
        for (at, one) in given.iter().enumerate() {
            if let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(said),
                ..
            }) = one
            {
                self.judge(&said.value(), given.get(at + 1..).unwrap_or_default());
            }
            let mut inside = Commands {
                line: self.line,
                read: 0,
                raw: Vec::new(),
            };
            inside.visit_expr(one);
            self.read += inside.read;
            self.raw.append(&mut inside.raw);
        }
    }
}

/// How many values `file` puts into commands, and each not written as a word.
fn judged(line: &Command, file: &syn::File) -> (usize, Vec<String>) {
    let mut commands = Commands {
        line,
        read: 0,
        raw: Vec::new(),
    };
    commands.visit_file(file);
    (commands.read, commands.raw)
}

#[test]
fn a_value_in_a_command_is_a_constant_or_written_as_a_word() {
    let line = command_line();
    let ships = crates_that_ship();
    let mut read = 0;
    let mut raw = Vec::new();
    for (path, file) in parsed("crates") {
        let at = path.to_string_lossy().replace('\\', "/");
        if test_only(&path) || !in_a_crate_that_ships(&at, &ships) {
            continue;
        }
        let (count, found) = judged(&line, &file);
        read += count;
        raw.extend(found.into_iter().map(|one| format!("{at}: {one}")));
    }
    assert!(read > 40, "{read} values were found in every command");
    assert_eq!(raw, Vec::<String>::new(), "values a shell would read");
}

#[test]
fn a_raw_value_in_a_command_is_found_and_one_in_prose_is_not() {
    let line = command_line();
    for (written, count) in [
        (r#"format!("lemonfiber logs {service}")"#, 1),
        (r#"format!("lemonfiber logs {}", one.id)"#, 1),
        (
            r#"format!("{why}; {PRODUCT} up --service {} starts it", id)"#,
            1,
        ),
        (
            r#"format!("{} is held: `lemonfiber logs {}`", word(a), b)"#,
            1,
        ),
        (r#"format!("lemonfiber settings set {}=<value>", held)"#, 1),
        (r#"put(format!("lemonfiber down {} {}", word(a), b))"#, 1),
        (
            r#"format!("lemonfiber logs {}", crate::shell::word(&one.id))"#,
            0,
        ),
        (r#"format!("lemonfiber down {}", words(&forms))"#, 0),
        (
            r#"format!("lemonfiber config set {KEY} {}", crate::config::ON)"#,
            0,
        ),
        (r#"format!("lemonfiber seed to claim {name}")"#, 0),
        (
            r#"format!("lemonfiber up starts it once {host} is ready")"#,
            0,
        ),
        (r#"format!("lemonfiber {release} moved {service}")"#, 0),
        (
            r#"format!("Run lemonfiber status, then look at {name}")"#,
            0,
        ),
    ] {
        let Ok(file) = syn::parse_file(&format!("fn said() {{ {written}; }}")) else {
            unreachable!("{written} is Rust");
        };
        assert_eq!(judged(&line, &file).1.len(), count, "{written}");
    }
}
