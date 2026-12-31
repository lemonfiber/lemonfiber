//! Nothing a household member may ask for takes the stack, so nothing of theirs waits for it.
//!
//! What waits for the stack is told what for, naming the operation that holds it, and a member
//! is told nothing of operations. So the places that take the stack are named here, with each
//! function that leads to one and the only files that call it. What a member may ask for lies
//! in none of them; where it comes to, whoever waits has to be answered in the household's
//! words first.

use std::collections::BTreeMap;

use crate::source_tree::{production, sources, test_only};

/// Where the core is.
const CORE: &str = "crates/lemonfiber-core/src/";

/// Where each command is carried out from.
const DISPATCH: &str = "app.rs";

/// Every file that takes the stack.
const TAKING: [&str; 13] = [
    "app/credentials.rs",
    "app/credentials/minting.rs",
    "app/engine/offered.rs",
    "app/engine/switch.rs",
    "app/putting_back/holding.rs",
    "app/reset.rs",
    "app/restore.rs",
    "backup/run.rs",
    "seed/run/holding.rs",
    "settings/run.rs",
    "stored/run.rs",
    "uninstall/run/removing.rs",
    "update/run/staging.rs",
];

/// Each call that comes to one of them, and every file that makes it.
const LEADING: [(&str, &[&str]); 23] = [
    ("engine::up(", &[DISPATCH]),
    ("engine::restarted(", &[DISPATCH]),
    ("engine::switched(", &[DISPATCH]),
    ("engine::teardown(", &[DISPATCH]),
    ("engine::halt(", &[DISPATCH]),
    (
        "lifecycle(",
        &[
            DISPATCH,
            "app/engine.rs",
            "app/engine/inflight.rs",
            "app/outcome/unquoted.rs",
            "app/watch/held.rs",
        ],
    ),
    ("supervise(", &[DISPATCH, "app/watch.rs"]),
    ("at_boot(", &[DISPATCH, "app/boot.rs", "autostart.rs"]),
    ("restore::run(", &[DISPATCH]),
    ("backup::backup(", &[DISPATCH]),
    ("backup::existing(", &["app/adopt.rs"]),
    ("adopt::adopt", &["migration/run.rs"]),
    ("migration::migrate(", &[DISPATCH]),
    ("stored::forgotten(", &[DISPATCH]),
    ("uninstall::uninstall(", &[DISPATCH]),
    ("update::update(", &[DISPATCH]),
    ("reset::reset(", &[DISPATCH]),
    ("credentials::credentials(", &[DISPATCH]),
    ("credentials::reminted(", &["seed/run/taken_back.rs"]),
    ("putting_back::undone(", &[DISPATCH]),
    ("run::settings(", &[DISPATCH]),
    ("run::seeded(", &["settings/following.rs"]),
    ("seed::seeded(", &[DISPATCH]),
];

/// Every command a member may give, as the row carrying it out begins.
const THEIRS: [&str; 10] = [
    "Command::Household ",
    "Command::Held(",
    "Command::Playing ",
    "Command::Viewing(",
    "Command::Wish(",
    "Command::FrontDoor(",
    "Command::Notify(",
    "Command::Subtitles(",
    "Command::Automations(",
    "Command::PushEndpoints(",
];

/// Every file of the core that ships, by where it is beneath it, without what is only said
/// in it.
fn core() -> BTreeMap<String, String> {
    sources()
        .into_iter()
        .filter(|(path, _)| !test_only(path))
        .filter_map(|(path, text)| {
            let at = path.to_string_lossy().replace('\\', "/");
            let kept: Vec<&str> = production(&text)
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .collect();
            Some((at.strip_prefix(CORE)?.to_owned(), kept.join("\n")))
        })
        .collect()
}

/// Whether `text` takes the stack.
fn takes(text: &str) -> bool {
    text.lines()
        .any(|line| line.trim_start().starts_with("let claim = ") && line.contains("claimed("))
}

#[test]
fn the_stack_is_taken_where_it_is_said_to_be_and_nowhere_else() {
    let taking: Vec<String> = core()
        .into_iter()
        .filter(|(_, text)| takes(text))
        .map(|(at, _)| at)
        .collect();
    assert_eq!(
        taking, TAKING,
        "name what leads to a new one below, and show that no member reaches it"
    );
}

#[test]
fn nothing_but_what_is_named_leads_to_taking_the_stack() {
    let core = core();
    for (call, callers) in LEADING {
        let calling: Vec<&str> = core
            .iter()
            .filter(|(_, text)| text.contains(call))
            .map(|(at, _)| at.as_str())
            .collect();
        assert_eq!(calling, callers, "who calls {call}");
    }
}

#[test]
fn no_command_a_member_may_give_is_carried_out_by_one_that_takes_the_stack() {
    let core = core();
    let dispatching = core.get(DISPATCH).map(String::as_str).unwrap_or_default();
    for command in THEIRS {
        let rows: Vec<&str> = dispatching
            .split("\n        Command::")
            .filter(|row| {
                command
                    .strip_prefix("Command::")
                    .is_some_and(|named| row.starts_with(named))
            })
            .collect();
        assert!(!rows.is_empty(), "{command} is carried out somewhere");
        for row in rows {
            let leads = LEADING.iter().find(|(call, _)| row.contains(call));
            assert!(leads.is_none(), "{command} comes to {leads:?}");
        }
    }
}

/// The commands named above are every one a member may be given.
#[test]
fn every_command_a_member_may_give_is_named() {
    let entitled = sources()
        .into_iter()
        .find(|(path, _)| path.ends_with("lemonfiber-api/src/entitled.rs"))
        .map(|(_, text)| text)
        .unwrap_or_default();
    let members = entitled
        .split_once("\nfn members(")
        .and_then(|(_, after)| after.split_once("\n}\n"))
        .map(|(body, _)| body)
        .unwrap_or_default();
    let granted: Vec<&str> = members
        .lines()
        .map(str::trim_start)
        .filter(|line| line.starts_with("Command::") && line.contains("=>"))
        .collect();
    assert!(granted.len() >= THEIRS.len(), "{granted:?}");
    for arm in granted {
        assert!(
            THEIRS.iter().any(|command| arm.starts_with(command)),
            "a member may give {arm}, which is not shown to take no stack"
        );
    }
}
