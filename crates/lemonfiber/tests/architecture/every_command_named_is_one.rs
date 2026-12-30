//! Every `lemonfiber …` the product tells somebody to type is one the command line takes.
//!
//! A remedy naming a command nobody can type is worse than none: it is followed, and
//! refused. So each command named in the words this product ships, in the contract it
//! publishes and in the pages kept beside it, is walked through the declarations the binary parses with: each word a
//! subcommand, a value its argument takes or a flag it declares.
//!
//! Prose names the product too, and prose is not judged. A command is one where it stands in
//! backticks, where it is a remedy's detail, where `run`, `Run` or `with` introduces it, or
//! where its first word is a command's.

use std::fs;
use std::path::Path;

use clap::{Arg, Command, CommandFactory as _};
use lemonfiber::cli::Cli;
use serde_json::Value;

use crate::plain_language::shipped_prose;
use crate::source_tree::{sources, workspace_root};

/// What a command begins with.
pub(crate) const NAMED: &str = "lemonfiber ";

/// How a message writes the same in a literal that names the product by its constant.
const PRODUCT: &str = "{PRODUCT} ";

/// What introduces a command in a sentence.
const INTRODUCED: [&str; 3] = ["run ", "Run ", "with "];

/// What names a service's first run, and introduces no command.
const FIRST_RUN: &str = "first run ";

/// What a remedy's detail is given by, which is a command where it begins as one.
const DETAIL: &str = "with_detail(";

/// The words a sentence goes on with after a command that has commands of its own.
const GOING_ON: [&str; 3] = ["and", "lists", "to"];

/// The pages naming commands, beside the sources, relative to the workspace root. What each
/// release changed names the commands of its day, and is not among them.
const PAGES: [&str; 6] = [
    "README.md",
    "reference/commands.md",
    "reference/commands",
    "reference/error-codes.md",
    ".docs",
    "packaging",
];

/// Where the contract is kept, and what of it was published with a release, which names the
/// commands of its day.
const CONTRACT: &str = "contract";
const RELEASED: &str = "contract/released";

/// The command line as the binary parses with it.
pub(crate) fn command_line() -> Command {
    let mut command = Cli::command();
    command.build();
    command
}

/// Why `said`, the words after the product's name, is no command `line` takes; nothing where
/// it is one, or where a sentence goes on after one, unless `whole` says every word is typed.
fn refused(line: &Command, said: &str, whole: bool) -> Option<String> {
    let mut command = line;
    let mut filled = 0;
    let mut words = said.split_whitespace();
    while let Some(written) = words.next() {
        let word = ended(written);
        if word.is_empty() {
            return None;
        }
        if let Some(flag) = word.strip_prefix("--") {
            let name = flag.split('=').next().unwrap_or(flag);
            let Some(argument) = command
                .get_arguments()
                .find(|one| one.get_long() == Some(name))
            else {
                return Some(format!("{} has no --{name}", command.get_name()));
            };
            if argument.get_action().takes_values() && !flag.contains('=') {
                let ends = words.next().is_none_or(|value| ended(value) != value);
                if ends {
                    return None;
                }
            }
        } else if let Some(within) = command.find_subcommand(word) {
            command = within;
            filled = 0;
        } else if let Some(argument) = command.get_positionals().nth(filled) {
            if let Some(why) = untaken(argument, word) {
                return Some(why);
            }
            if !many(argument) {
                filled += 1;
            }
        } else if stands_for_another(word) {
            return None;
        } else if whole || (command.has_subcommands() && !GOING_ON.contains(&word)) {
            return Some(format!("{} takes no {word}", command.get_name()));
        } else {
            return None;
        }
        if word != written {
            return None;
        }
    }
    None
}

/// Why `argument` does not take `word`, where it takes only values it names.
fn untaken(argument: &Arg, word: &str) -> Option<String> {
    let values = argument.get_possible_values();
    let taken = values.is_empty()
        || stands_for_another(word)
        || values.iter().any(|one| one.matches(word, false));
    (!taken).then(|| format!("{} takes no {word}", argument.get_id()))
}

/// Whether `argument` takes more than one value.
pub(crate) fn many(argument: &Arg) -> bool {
    argument
        .get_num_args()
        .is_some_and(|range| range.max_values() > 1)
        || matches!(argument.get_action(), clap::ArgAction::Append)
}

/// `word` without what ends a sentence or a part of one after it.
pub(crate) fn ended(word: &str) -> &str {
    word.trim_end_matches([',', '.', ';', ':', ')'])
}

/// Whether `word` stands where whoever types it writes a value of their own.
fn stands_for_another(word: &str) -> bool {
    word.starts_with(['{', '<', '[', '"', '\\'])
}

/// Every command `said` names, with whether every word of it is typed, `detail` saying it is
/// a remedy's.
fn named_in<'a>(line: &Command, said: &'a str, detail: bool) -> Vec<(&'a str, bool)> {
    said.match_indices(NAMED)
        .filter_map(|(at, _)| {
            let before = said.get(..at)?;
            let after = said.get(at + NAMED.len()..)?;
            let after = after.split(NAMED).next().unwrap_or(after);
            let last = before.split_whitespace().next_back();
            if before.ends_with(' ') && last.is_some_and(|word| word.starts_with("--")) {
                return None;
            }
            if before.ends_with('`') {
                return Some((after.split('`').next().unwrap_or(after), true));
            }
            let first = ended(after.split_whitespace().next()?);
            let introduced = INTRODUCED.iter().any(|word| before.ends_with(word))
                && !before.ends_with(FIRST_RUN);
            let begins = before.is_empty() || before.ends_with(' ');
            let commanded = first.starts_with("--") || line.find_subcommand(first).is_some();
            (introduced || (detail && before.is_empty()) || (begins && commanded))
                .then_some((after, false))
        })
        .collect()
}

/// Every command `said` names that `line` does not take, each with why, and how many it
/// names.
fn judged(line: &Command, said: &str, detail: bool) -> (usize, Vec<String>) {
    let said = said.replace(PRODUCT, NAMED);
    let named = named_in(line, &said, detail);
    let wrong = named
        .iter()
        .filter_map(|(command, whole)| {
            refused(line, command, *whole).map(|why| format!("{NAMED}{command} ({why})"))
        })
        .collect();
    (named.len(), wrong)
}

/// Each file of the `kind` its extension names at `path` or beneath it, by its path, passing
/// over what is at `aside`.
fn kept(path: &Path, kind: &str, aside: &Path, found: &mut Vec<(String, String)>) {
    if path == aside {
        return;
    }
    if path.is_dir() {
        for entry in fs::read_dir(path).into_iter().flatten().flatten() {
            kept(&entry.path(), kind, aside, found);
        }
    } else if path.extension().is_some_and(|extension| extension == kind) {
        let Ok(text) = fs::read_to_string(path) else {
            unreachable!("{} was just listed", path.display());
        };
        found.push((path.display().to_string(), text));
    }
}

/// Every text `value` holds, each on one line.
fn texts(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.replace('\n', " ")],
        Value::Array(values) => values.iter().flat_map(texts).collect(),
        Value::Object(fields) => fields.values().flat_map(texts).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    }
}

#[test]
fn every_command_a_message_names_is_one_the_command_line_takes() {
    let line = command_line();
    let sources = sources();
    let mut named = 0;
    let mut wrong = Vec::new();
    for (path, number, said) in shipped_prose() {
        let detail = sources
            .get(Path::new(&path))
            .into_iter()
            .flat_map(|text| text.lines().skip(number.saturating_sub(2)).take(2))
            .any(|written| written.contains(DETAIL));
        let (count, found) = judged(&line, &said, detail);
        named += count;
        wrong.extend(
            found
                .into_iter()
                .map(|one| format!("{path}:{number}: {one}")),
        );
    }
    assert!(named > 200, "{named} commands were found in every message");
    assert_eq!(wrong, Vec::<String>::new(), "commands nobody can type");
}

#[test]
fn every_command_a_page_names_is_one_the_command_line_takes() {
    let line = command_line();
    let mut read = Vec::new();
    for page in PAGES {
        kept(
            &workspace_root().join(page),
            "md",
            &workspace_root().join(RELEASED),
            &mut read,
        );
    }
    let mut named = 0;
    let mut wrong = Vec::new();
    for (path, text) in &read {
        for (at, written) in text.lines().enumerate() {
            for quoted in written.split('`').skip(1).step_by(2) {
                if let Some(command) = quoted.strip_prefix(NAMED) {
                    named += 1;
                    if let Some(why) = refused(&line, command, true) {
                        wrong.push(format!("{path}:{}: {NAMED}{command} ({why})", at + 1));
                    }
                }
            }
        }
    }
    assert!(
        named > 100,
        "{named} commands were found in {} pages",
        read.len()
    );
    assert_eq!(wrong, Vec::<String>::new(), "commands nobody can type");
}

#[test]
fn every_command_the_contract_names_is_one_the_command_line_takes() {
    let line = command_line();
    let root = workspace_root();
    let mut read = Vec::new();
    kept(
        &root.join(CONTRACT),
        "json",
        &root.join(RELEASED),
        &mut read,
    );
    let mut named = 0;
    let mut wrong = Vec::new();
    for (path, text) in &read {
        let Ok(value) = serde_json::from_str::<Value>(text) else {
            unreachable!("{path} is JSON");
        };
        for said in texts(&value) {
            let (count, found) = judged(&line, &said, false);
            named += count;
            wrong.extend(found.into_iter().map(|one| format!("{path}: {one}")));
        }
    }
    assert!(
        named > 100,
        "{named} commands were found in {} files of the contract",
        read.len()
    );
    assert_eq!(wrong, Vec::<String>::new(), "commands nobody can type");
}

#[test]
fn a_command_that_is_none_is_found_and_prose_naming_the_product_is_not() {
    let line = command_line();
    for (said, detail) in [
        ("`lemonfiber fly`", false),
        ("Run lemonfiber fly, then ask again.", false),
        ("Check it is running with lemonfiber fly.", false),
        ("lemonfiber fly", true),
        ("lemonfiber credentials rotate", true),
        (
            "Replace it with lemonfiber credentials rotate, and look again.",
            false,
        ),
        ("lemonfiber seed --adopt keeps yours", false),
        ("`{PRODUCT} hosting install everything`", false),
        ("`lemonfiber version twice`", false),
    ] {
        assert_eq!(judged(&line, said, detail).1.len(), 1, "{said}");
    }
    for (said, detail) in [
        ("lemonfiber stops it again", false),
        ("so lemonfiber holds no key", false),
        ("`lemonfiber hosting install metrics`", false),
        ("Run lemonfiber household to see who is here.", false),
        (
            "lemonfiber status says whether it is, and lemonfiber up starts it.",
            false,
        ),
        ("lemonfiber config set {} <address>", true),
        ("`{PRODUCT} settings set lan-host=<address>`", false),
        ("`lemonfiber up --service {service}`", false),
        ("lemonfiber seed, and look again", true),
        ("docker compose --project-name lemonfiber --file one", false),
    ] {
        assert_eq!(
            judged(&line, said, detail).1,
            Vec::<String>::new(),
            "{said}"
        );
    }
}

/// Each command a remedy's detail in `text` is given as, a value put into it read as one word.
fn details(text: &str) -> Vec<String> {
    text.split(DETAIL)
        .skip(1)
        .filter_map(|given| {
            let given = given.trim_start();
            let given = given.strip_prefix("format!(").unwrap_or(given).trim_start();
            let (said, _) = given.strip_prefix('"')?.split_once('"')?;
            said.starts_with(NAMED).then(|| said.replace("{}", "x"))
        })
        .collect()
}

/// Whether the command line reads the whole of `command` as a command, a value it would refuse
/// or one still to be filled in aside.
fn is_whole(command: &str) -> bool {
    use clap::error::ErrorKind::{InvalidSubcommand, UnknownArgument};
    let read = Cli::command().try_get_matches_from(command.split_whitespace());
    !read.is_err_and(|refused| matches!(refused.kind(), InvalidSubcommand | UnknownArgument))
}

/// A detail that begins as a command is one to its end, so that copying it whole runs it: what
/// is said about it stands in the remedy's own words.
#[test]
fn a_detail_that_begins_as_a_command_is_nothing_else() {
    let past: Vec<String> = sources()
        .iter()
        .filter(|(path, _)| !crate::source_tree::test_only(path))
        .flat_map(|(path, text)| {
            details(crate::source_tree::production(text))
                .into_iter()
                .filter(|said| !is_whole(said))
                .map(move |said| format!("{}: {said}", path.display()))
        })
        .collect();

    assert!(
        past.is_empty(),
        "these go on as a sentence after the command, and copied whole they are refused: \
         {past:#?}"
    );
}

#[test]
fn a_command_that_goes_on_as_a_sentence_is_told_from_one_that_ends() {
    let said = r#".with_detail("lemonfiber seed writes what is missing").with_detail(format!(
        "lemonfiber logs {}", key))"#;

    let found = details(said);

    assert_eq!(
        found,
        [
            "lemonfiber seed writes what is missing",
            "lemonfiber logs x"
        ]
    );
    let whole: Vec<bool> = found.iter().map(|said| is_whole(said)).collect();
    assert_eq!(whole, [false, true]);
    assert!(!is_whole(
        "lemonfiber space, then answer the offer it names"
    ));
}
