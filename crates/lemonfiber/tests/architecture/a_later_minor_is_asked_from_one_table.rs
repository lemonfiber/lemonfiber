//! What the core asks of a contract that came after its first minor stands in one table, and
//! every act that weighs an entry of it refuses or says what it goes without.
//!
//! A minor compared where it is needed is a need nothing lists, so a plugin is never told of
//! it. Only the table, and what it reads a filler's minor through, may ask for a minor.

use crate::source_tree::{production, sources, test_only};

/// Where the core lives.
const CORE: &str = "crates/lemonfiber-core/src/";

/// Each way a filler's declared minor is read.
const READ: [&str; 3] = [".declares(", "declared_minor(", "targets::declared("];

/// The files that may read one: the table, and what it reads one through.
const MAY: [&str; 3] = [
    "crates/lemonfiber-core/src/app/needing.rs",
    "crates/lemonfiber-core/src/app/targets/filled.rs",
    "crates/lemonfiber-core/src/wiring/fillers.rs",
];

/// What an entry of the table is made as, by name.
const ENTRY: &str = "needing::Needed";

/// How often `text` reads a filler's minor, or makes an entry of its own.
fn read(text: &str) -> usize {
    READ.iter()
        .chain(std::iter::once(&ENTRY))
        .map(|way| text.matches(way).count())
        .sum()
}

#[test]
fn a_fillers_minor_is_read_by_the_table_alone() {
    let mut through = 0;
    for (path, text) in sources() {
        let path = path.to_string_lossy().replace('\\', "/");
        if !path.starts_with(CORE) || test_only(std::path::Path::new(&path)) {
            continue;
        }
        let here = read(production(&text));
        if MAY.contains(&path.as_str()) {
            through += here;
        } else {
            assert_eq!(
                here, 0,
                "{path} reads the minor a filler declares: name what it needs in the table of \
                 app/needing.rs, and ask that entry"
            );
        }
    }
    assert!(through > 0, "the table reads no filler's minor");
}

#[test]
fn a_minor_read_beside_the_table_is_seen() {
    let beside =
        "filler\n    .declares(source::CAPABILITY, source::MAJOR)\n    .is_some_and(|m| m < 3)";
    assert_eq!(read(beside), 1);
    assert_eq!(read("use crate::app::needing::Needed;"), 1);
    assert_eq!(read("PASSWORDS.before_it(filler)"), 0);
}

/// Where an entry of the table is weighed, and what is said there of a service not reaching it.
struct Weighed {
    /// The entry.
    entry: &'static str,
    /// What it is weighed through where a function of its own answers for it, as it is called.
    through: Option<&'static str>,
    /// Each file that weighs it so, the file that says so, and words of that sentence or the
    /// refusal it is.
    said: &'static [(&'static str, &'static str, &'static str)],
}

/// What is said of a tool that cannot be tested.
const UNTESTABLE: &str = "it cannot be tested: ";

/// Every entry of the table, with every act that weighs it.
const WEIGHED: [Weighed; 17] = [
    Weighed {
        entry: "PASSWORDS",
        through: None,
        said: &[(
            "app/invite.rs",
            "app/invite.rs",
            "declining::before_links(filler)",
        )],
    },
    Weighed {
        entry: "LINKS",
        through: Some("from_before_links"),
        said: &[
            (
                "app/invite/declining.rs",
                "app/invite/declining.rs",
                "is from before personal links",
            ),
            (
                "seed/run/decline.rs",
                "seed/run/decline.rs",
                "which media server it acts on",
            ),
        ],
    },
    Weighed {
        entry: "TOLD_WHOSE",
        through: Some("from_before_whose"),
        said: &[
            (
                "app/invite/declining.rs",
                "app/invite/declining.rs",
                "before_keeping(filler)",
            ),
            (
                "seed/run/decline.rs",
                "seed/run/decline.rs",
                "whose locks it may take over",
            ),
        ],
    },
    Weighed {
        entry: "ENDS_SESSIONS",
        through: None,
        said: &[(
            "app/invite/reissuing/losing.rs",
            "app/invite/reissuing/losing.rs",
            "cannot be told to sign anybody out",
        )],
    },
    Weighed {
        entry: "TEXT_IDS",
        through: Some("takes(watching.asker"),
        said: &[
            (
                "seed/run/subtitles/fetching.rs",
                "seed/run/subtitles/fetching.rs",
                "which takes only an",
            ),
            (
                "seed/run/subtitles/flagging.rs",
                "seed/run/subtitles/flagging.rs",
                "return Err(Unflagged)",
            ),
            (
                "seed/run/subtitles/forgetting.rs",
                "seed/run/subtitles/forgetting.rs",
                "still holds the subtitles of item",
            ),
        ],
    },
    Weighed {
        entry: "COMPLETED",
        through: Some("takes_completed"),
        said: &[(
            "seed/run/curating.rs",
            "seed/run/curating.rs",
            "it is not told the folder its downloads complete into",
        )],
    },
    Weighed {
        entry: "FEEDS",
        through: None,
        said: &[(
            "seed/run/automating.rs",
            "seed/run/automating.rs",
            "so no indexer is handed over",
        )],
    },
    Weighed {
        entry: "ADDING",
        through: None,
        said: &[(
            "seed/run/sourcing.rs",
            "seed/run/sourcing.rs",
            "is not registered with it",
        )],
    },
    Weighed {
        entry: "REKEYS",
        through: None,
        said: &[(
            "seed/run/sourcing.rs",
            "seed/run/sourcing.rs",
            "declares no minor that takes a changed key",
        )],
    },
    Weighed {
        entry: "PROTOCOL",
        through: None,
        said: &[(
            "seed/run/sourcing.rs",
            "seed/run/sourcing.rs",
            "declares no minor that holds a Usenet indexer",
        )],
    },
    Weighed {
        entry: "REMOVING",
        through: None,
        said: &[(
            "seed/run/sourcing/removing.rs",
            "seed/run/sourcing/removing.rs",
            "it does not declare",
        )],
    },
    Weighed {
        entry: "OPTING",
        through: Some("opts(claimable.speaker)"),
        said: &[
            (
                "seed/run/owning.rs",
                "seed/run/owning.rs",
                "it could not be asked to opt its outside account out",
            ),
            (
                "app/engine/diagnosis/deferring.rs",
                "doctor/owned.rs",
                "is from before it could be asked to opt its account out",
            ),
        ],
    },
    Weighed {
        entry: "APPROVING",
        through: None,
        said: &[("app/needing.rs", "screening/approving.rs", "CANNOT_APPROVE")],
    },
    Weighed {
        entry: "SESSIONS",
        through: None,
        said: &[
            (
                "automations/playback.rs",
                "automations/playback.rs",
                "PlaybackState::Unconfigured",
            ),
            (
                "automations/cleanup.rs",
                "automations/cleanup.rs",
                "{} at minor {}",
            ),
        ],
    },
    Weighed {
        entry: "LAST_PLAYED",
        through: None,
        said: &[(
            "automations/cleanup/asking.rs",
            "automations/cleanup/asking.rs",
            "is from before it could be asked when a title",
        )],
    },
    Weighed {
        entry: "TESTS_MATCHES",
        through: None,
        said: &[(
            "automations/crossseeding/proving.rs",
            "automations.rs",
            UNTESTABLE,
        )],
    },
    Weighed {
        entry: "TESTS_LINES",
        through: None,
        said: &[(
            "automations/announcing/proving.rs",
            "automations.rs",
            UNTESTABLE,
        )],
    },
];

/// The table.
const TABLE: &str = "app/needing.rs";

/// How often `text` holds `word` standing on its own, but where it is a function's name.
fn holds(text: &str, word: &str) -> usize {
    text.match_indices(word)
        .filter(|(at, _)| {
            let before = text.get(..*at).unwrap_or_default();
            !before.ends_with("fn ")
                && !before.ends_with(|one: char| one.is_alphanumeric() || one == '_')
        })
        .count()
}

/// Each entry `table` declares, by name.
fn entries(table: &str) -> Vec<String> {
    table
        .split("pub(crate) const ")
        .skip(1)
        .filter_map(|rest| rest.split_once(": Needed ="))
        .map(|(name, _)| name.to_owned())
        .filter(|name| {
            name.chars()
                .all(|one| one.is_ascii_uppercase() || one == '_')
        })
        .collect()
}

/// The half of `text` that ships: all of it where its tests stand in a file of their own.
fn shipped(text: &str) -> &str {
    if text.contains("mod tests {") {
        production(text)
    } else {
        text
    }
}

/// The text a file of the core ships, by its path beneath the core, its lines joined where one
/// goes on in the next.
fn shipping() -> std::collections::BTreeMap<String, String> {
    sources()
        .into_iter()
        .filter(|(path, _)| !test_only(path))
        .filter_map(|(path, text)| {
            let path = path.to_string_lossy().replace('\\', "/");
            let beneath = path.strip_prefix(CORE)?.to_owned();
            let joined: Vec<&str> = shipped(&text).split("\\\n").map(str::trim_start).collect();
            Some((beneath, joined.concat()))
        })
        .collect()
}

#[test]
fn every_entry_of_the_table_is_refused_or_said_wherever_it_is_weighed() {
    let core = shipping();
    let table = core.get(TABLE).cloned().unwrap_or_default();
    let mut declared = entries(&table);
    let mut listed: Vec<String> = WEIGHED.iter().map(|one| one.entry.to_owned()).collect();
    declared.sort();
    listed.sort();
    assert_eq!(
        declared, listed,
        "each entry of the table is listed here once"
    );

    for one in &WEIGHED {
        let word = one
            .through
            .map_or_else(|| format!("{}.", one.entry), str::to_owned);
        for (path, text) in core.iter().filter(|(path, _)| *path != TABLE) {
            assert!(
                holds(text, &word) == 0 || one.said.iter().any(|(at, _, _)| at == path),
                "{path} weighs {} and is not listed: refuse the act there, or say what it goes \
                 without and what cures it",
                one.entry
            );
        }
        for (at, by, words) in one.said {
            let weighed = core
                .get(*at)
                .is_some_and(|text| *at == TABLE || holds(text, &word) > 0);
            assert!(weighed, "{at} no longer weighs {}", one.entry);
            assert!(
                core.get(*by).is_some_and(|text| text.contains(words)),
                "{by} no longer says {words:?}, for a service not reaching {}",
                one.entry
            );
        }
    }
}

#[test]
fn a_file_declaring_its_tests_near_its_top_ships_what_follows() {
    assert_eq!(shipped("a\nmod tests;\nb"), "a\nmod tests;\nb");
    assert_eq!(shipped("a\nb\n\nmod tests {\n}"), "a\nb\n");
}

#[test]
fn an_entry_weighed_under_another_name_is_not_taken_for_it() {
    assert_eq!(holds("ENDS_SESSIONS.met_by(one)", "SESSIONS."), 0);
    assert_eq!(
        holds(
            "fn takes_completed(self) { a.takes_completed() }",
            "takes_completed"
        ),
        1
    );
    assert_eq!(
        entries("pub(crate) const ONE: Needed = whole();\npub(crate) const TWO: u32 = 3;"),
        ["ONE"]
    );
}
