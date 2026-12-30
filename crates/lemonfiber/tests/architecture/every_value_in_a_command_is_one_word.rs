//! Every value put into a command somebody is told to type is written as one word of it.
//!
//! A service, a plugin, a setting and a person are named by somebody else, and whoever copies
//! a line runs what stands in it. So a value in a command is a constant of this product, or
//! goes through the one function that writes a word for a shell.
//!
//! A command is read where a message names one of this product's, where a message begins with
//! another program's, and where a flag stands before a value, with each constant holding part
//! of one written out. What would hide one is refused: text that ends where a value would be
//! joined to it, and a command that lacks what it takes, kept anywhere but in a constant.

use std::collections::{BTreeMap, BTreeSet};

use clap::Command;
use syn::visit::Visit;

use crate::a_port_is_faked_in_one_place::gated;
use crate::every_command_named_is_one::{command_line, ended, many, NAMED};
use crate::source_tree::{crates_that_ship, in_a_crate_that_ships, parsed, test_only};

/// The functions that write a value as words of a command.
const WRITERS: [&str; 2] = ["word", "words"];

/// The other programs a line to copy begins with.
const PROGRAMS: [&str; 14] = [
    "brew ",
    "cargo ",
    "chmod ",
    "chown ",
    "curl ",
    "docker ",
    "launchctl ",
    "rm ",
    "schtasks ",
    "scoop ",
    "sudo ",
    "systemctl ",
    "winget ",
    "Remove-Item ",
];

/// The values that go into a command as they are, each with why no shell reads one.
const AS_IT_IS: [(&str, &str); 2] = [
    (
        "uid",
        "the number of a user, which its type holds to digits",
    ),
    (
        "gid",
        "the number of a group, which its type holds to digits",
    ),
];

/// Each constant this product keeps part of a command in, by its name.
type Kept = BTreeMap<String, BTreeSet<String>>;

/// What stands in a message where a value goes, by its place among them.
fn mark(at: usize) -> String {
    format!("{{{at}}}")
}

/// The places among a message's values that `word` holds.
fn marks(word: &str) -> Vec<usize> {
    word.split('{')
        .skip(1)
        .filter_map(|part| part.split('}').next()?.parse().ok())
        .collect()
}

/// A message with each value it takes marked in its place, and whether each of those is
/// written as a word.
struct Message {
    said: String,
    values: Vec<(String, bool)>,
}

impl Message {
    /// `said` and the `arguments` after it, each constant of `kept` written out.
    fn read(said: &str, arguments: &[&syn::Expr], kept: &Kept) -> Vec<Self> {
        let mut readings = vec![Self {
            said: String::new(),
            values: Vec::new(),
        }];
        let mut placed = 0;
        let mut rest = said;
        while let Some((before, after)) = rest.split_once('{') {
            for reading in &mut readings {
                reading.said.push_str(before);
            }
            let Some((inside, after)) = after.split_once('}') else {
                rest = "";
                break;
            };
            rest = after;
            let name = inside.split(':').next().unwrap_or(inside);
            let (value, safe, constant) = if name.is_empty() {
                let argument = arguments.get(placed).copied();
                placed += 1;
                (
                    format!("argument {placed}"),
                    argument.is_some_and(written),
                    argument.and_then(last),
                )
            } else {
                let safe = is_constant(name) || AS_IT_IS.iter().any(|(is, _)| *is == name);
                (name.to_owned(), safe, Some(name.to_owned()))
            };
            let texts = constant.and_then(|constant| kept.get(&constant));
            readings = readings
                .into_iter()
                .flat_map(|reading| reading.and(texts, &value, safe))
                .collect();
        }
        for reading in &mut readings {
            reading.said.push_str(rest);
        }
        readings
    }

    /// This message going on with each of `texts`, or with `value` where there are none.
    fn and(self, texts: Option<&BTreeSet<String>>, value: &str, safe: bool) -> Vec<Self> {
        let Some(texts) = texts else {
            let mut said = self.said;
            let mut values = self.values;
            said.push_str(&mark(values.len()));
            values.push((value.to_owned(), safe));
            return vec![Self { said, values }];
        };
        texts
            .iter()
            .map(|text| Self {
                said: format!("{}{text}", self.said),
                values: self.values.clone(),
            })
            .collect()
    }

    /// The places of the values this message puts into a command.
    fn commanded(&self, line: &Command) -> BTreeSet<usize> {
        let named = self
            .said
            .match_indices(NAMED)
            .filter_map(|(at, _)| self.said.get(at + NAMED.len()..))
            .flat_map(|after| within(line, after.split(['`', '\n']).next().unwrap_or(after)));
        named
            .chain(self.programmed())
            .chain(self.flagged())
            .collect()
    }

    /// The places of the values in another program's command.
    fn programmed(&self) -> Vec<usize> {
        self.said
            .split('`')
            .map(str::trim_start)
            .filter(|part| PROGRAMS.iter().any(|program| part.starts_with(program)))
            .flat_map(|part| marks(part.split(" — ").next().unwrap_or(part)))
            .collect()
    }

    /// The places of the values that stand after a flag.
    fn flagged(&self) -> Vec<usize> {
        let words: Vec<&str> = self.said.split([' ', '`']).collect();
        let after = words
            .windows(2)
            .filter(|pair| pair.first().is_some_and(|word| is_flag(word)))
            .filter_map(|pair| pair.get(1).copied());
        let joined = words
            .iter()
            .filter(|word| word.split_once('=').is_some_and(|(flag, _)| is_flag(flag)))
            .copied();
        after.chain(joined).flat_map(marks).collect()
    }
}

/// Whether `word` is a flag as it is typed.
fn is_flag(word: &str) -> bool {
    word.strip_prefix("--").is_some_and(|name| {
        name.starts_with(|letter: char| letter.is_ascii_lowercase())
            && name
                .chars()
                .all(|letter| letter.is_ascii_lowercase() || letter == '-')
    })
}

/// Whether the command that `written` ends on takes a value after the flag `word`.
fn takes_a_value(command: &Command, word: &str) -> bool {
    let name = word.trim_start_matches("--");
    command
        .get_arguments()
        .find(|one| one.get_long() == Some(name))
        .is_some_and(|one| one.get_action().takes_values())
}

/// The places of the values `typed`, the words after the product's name, holds where `line`
/// takes one.
fn within(line: &Command, typed: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut command = line;
    let mut filled = 0;
    let mut valued = false;
    for (at, written) in typed.split(' ').enumerate() {
        let word = ended(written);
        if valued || word.starts_with("--") {
            valued = !valued && takes_a_value(command, word);
            found.extend(marks(word));
        } else if let Some(next) = command.find_subcommand(word) {
            command = next;
            filled = 0;
        } else if at == 0 {
            break;
        } else if let Some(argument) = command.get_positionals().nth(filled) {
            let places = marks(word);
            if many(argument) && places.is_empty() {
                break;
            }
            filled += usize::from(!many(argument));
            found.extend(places);
        } else {
            break;
        }
        if word != written {
            break;
        }
    }
    found
}

/// Whether `said` is a whole command of `line` but for what it must be given.
fn unfinished(line: &Command, said: &str) -> bool {
    let Some(typed) = said.strip_prefix(NAMED) else {
        return false;
    };
    let mut command = line;
    let mut words = typed.split(' ').peekable();
    while let Some(word) = words.next() {
        if let Some(next) = command.find_subcommand(word) {
            command = next;
        } else {
            return word.starts_with("--")
                && words.peek().is_none()
                && takes_a_value(command, word);
        }
    }
    command.get_positionals().any(clap::Arg::is_required_set)
}

/// Whether `said` ends where a value would be joined to a command or a flag.
fn left_open(line: &Command, said: &str) -> bool {
    let Some(whole) = said.strip_suffix([' ', '=']) else {
        return false;
    };
    let last = whole.rsplit([' ', '`']).next().unwrap_or(whole);
    let program = PROGRAMS.iter().any(|program| said.starts_with(program));
    let named = said
        .strip_prefix(NAMED)
        .and_then(|typed| typed.split(' ').next())
        .is_some_and(|first| line.find_subcommand(first).is_some());
    is_flag(last) || program || named
}

/// Whether `name` is one a constant is given.
fn is_constant(name: &str) -> bool {
    name.chars()
        .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_')
}

/// The last name of the path `value` is.
fn last(value: &syn::Expr) -> Option<String> {
    match value {
        syn::Expr::Path(path) => Some(path.path.segments.last()?.ident.to_string()),
        syn::Expr::Field(field) => match &field.member {
            syn::Member::Named(name) => Some(name.to_string()),
            syn::Member::Unnamed(_) => None,
        },
        _ => None,
    }
}

/// Whether `value` is a constant, a value that goes in as it is, or what one of the writers
/// returns.
fn written(value: &syn::Expr) -> bool {
    match value {
        syn::Expr::Call(call) => {
            last(&call.func).is_some_and(|name| WRITERS.contains(&name.as_str()))
        }
        other => last(other)
            .is_some_and(|name| is_constant(&name) || AS_IT_IS.iter().any(|(is, _)| *is == name)),
    }
}

/// The text a string literal holds, where `value` is one.
fn text(value: &syn::Expr) -> Option<String> {
    match value {
        syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(said),
            ..
        }) => Some(said.value()),
        _ => None,
    }
}

/// Each constant that begins as a command does.
struct Constants(Kept);

impl<'ast> Visit<'ast> for Constants {
    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        let Some(said) = text(&item.expr) else {
            return;
        };
        if said.starts_with(NAMED) || PROGRAMS.iter().any(|program| said.starts_with(program)) {
            self.0
                .entry(item.ident.to_string())
                .or_default()
                .insert(said);
        }
    }
}

/// The values one file puts into commands: how many, and what is not written as a word or
/// would hide one.
struct Commands<'a> {
    line: &'a Command,
    kept: &'a Kept,
    read: usize,
    raw: Vec<String>,
}

impl<'a> Commands<'a> {
    const fn new(line: &'a Command, kept: &'a Kept) -> Self {
        Self {
            line,
            kept,
            read: 0,
            raw: Vec::new(),
        }
    }

    fn judge(&mut self, said: &str, arguments: &[&syn::Expr]) {
        for message in Message::read(said, arguments, self.kept) {
            for at in message.commanded(self.line) {
                let Some((value, safe)) = message.values.get(at) else {
                    continue;
                };
                self.read += 1;
                if !safe {
                    self.raw.push(format!("{value} in {said:?}"));
                }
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

    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        if text(&item.expr).is_none() {
            syn::visit::visit_item_const(self, item);
        }
    }

    fn visit_attribute(&mut self, _: &'ast syn::Attribute) {}

    fn visit_lit_str(&mut self, said: &'ast syn::LitStr) {
        let said = said.value();
        if left_open(self.line, &said) || unfinished(self.line, &said) {
            self.raw.push(format!("a value is joined to {said:?}"));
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
            if let Some(said) = text(one) {
                self.judge(&said, given.get(at + 1..).unwrap_or_default());
            }
            let mut inside = Commands::new(self.line, self.kept);
            inside.visit_expr(one);
            self.read += inside.read;
            self.raw.append(&mut inside.raw);
        }
    }
}

/// How many values `file` puts into commands, and what in it is refused.
fn judged(line: &Command, kept: &Kept, file: &syn::File) -> (usize, Vec<String>) {
    let mut commands = Commands::new(line, kept);
    commands.visit_file(file);
    (commands.read, commands.raw)
}

#[test]
fn a_value_in_a_command_is_a_constant_or_written_as_a_word() {
    let line = command_line();
    let ships = crates_that_ship();
    let shipped: Vec<(String, syn::File)> = parsed("crates")
        .into_iter()
        .filter(|(path, _)| !test_only(path))
        .map(|(path, file)| (path.to_string_lossy().replace('\\', "/"), file))
        .filter(|(at, _)| in_a_crate_that_ships(at, &ships))
        .collect();
    let mut constants = Constants(Kept::from([(
        "PRODUCT".to_owned(),
        BTreeSet::from([lemonfiber_core::PRODUCT.to_owned()]),
    )]));
    for (_, file) in &shipped {
        constants.visit_file(file);
    }
    let mut read = 0;
    let mut raw = Vec::new();
    for (at, file) in &shipped {
        let (count, found) = judged(&line, &constants.0, file);
        read += count;
        raw.extend(found.into_iter().map(|one| format!("{at}: {one}")));
    }
    assert!(read > 60, "{read} values were found in every command");
    assert_eq!(raw, Vec::<String>::new(), "values a shell would read");
}

#[test]
fn a_raw_value_in_a_command_is_found_and_one_in_prose_is_not() {
    let line = command_line();
    let kept = Kept::from([
        (
            "PRODUCT".to_owned(),
            BTreeSet::from([lemonfiber_core::PRODUCT.to_owned()]),
        ),
        (
            "ROTATING".to_owned(),
            BTreeSet::from(["lemonfiber credentials --rotate".to_owned()]),
        ),
    ]);
    for (written, count) in [
        (r#"format!("lemonfiber logs {service}")"#, 1),
        (r#"format!("lemonfiber logs {}", one.id)"#, 1),
        (
            r#"format!("{why}; {PRODUCT} up --service {} starts it", id)"#,
            1,
        ),
        (
            r#"format!("{:?} is held: `lemonfiber logs {}`", word(a), b)"#,
            1,
        ),
        (r#"format!("lemonfiber settings set {}=<value>", held)"#, 1),
        (r#"put(format!("lemonfiber down {} {}", word(a), b))"#, 1),
        (r#"format!("{ROTATING} {secret}")"#, 1),
        (r#"format!("{} {}", crate::plugin::ROTATING, secret)"#, 1),
        (r#"format!("  --offer {offer}")"#, 1),
        (r#"format!("approve with `--approve={}`", pair)"#, 1),
        (r#"format!("docker stop {}", run.id)"#, 1),
        (r#"format!("sudo chown -R {uid}:{gid} {}", path)"#, 1),
        (r#"line.push_str(" --approve ")"#, 1),
        (r#"line.push_str("lemonfiber logs ")"#, 1),
        (r#"taken(name, "lemonfiber config set")"#, 1),
        (r#"taken(name, "lemonfiber credentials --rotate")"#, 1),
        (
            r#"format!("lemonfiber logs {}", crate::shell::word(&one.id))"#,
            0,
        ),
        (r#"format!("lemonfiber down {}", words(&forms))"#, 0),
        (
            r#"format!("lemonfiber config set {KEY} {}", crate::config::ON)"#,
            0,
        ),
        (r#"format!("{ROTATING} {}", word(secret))"#, 0),
        (
            r#"format!("sudo chown -R {uid}:{} {}", one.gid, word(path))"#,
            0,
        ),
        (r#"format!("  {}", words(&["--offer", offer]))"#, 0),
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
        (r#"put("lemonfiber doctor")"#, 0),
    ] {
        let Ok(file) = syn::parse_file(&format!("fn said() {{ {written}; }}")) else {
            unreachable!("{written} is Rust");
        };
        let found = judged(&line, &kept, &file).1;
        assert_eq!(found.len(), count, "{written}: {found:?}");
    }
}
