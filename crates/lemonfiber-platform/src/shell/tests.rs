use super::{
    at, here, in_order, is_by_hand, is_unfinished, offer, posix, powershell, reading, settle, word,
    words, Shell, ANY, LEFT_OUT, POSIX, WINDOWS,
};
use crate::host::HostOs;

/// A value of each kind a shell reads something in, ahead of what it would run.
const HOSTILE: [&str; 9] = [
    "a' b", r#"a" b"#, "a$(id)", "a`id`", "a;id", "a|id", "a&id", "a\nid", r"a\'; id",
];

/// What a test writes where a word has no safe form.
const UNTYPED: &str = "no form";

/// How `value` is written for `shells`.
fn typed(value: &str, shells: &[Shell]) -> String {
    super::typed(value, shells).unwrap_or_else(|| UNTYPED.to_owned())
}

/// The line `words` are for `shells`.
fn line(words: &[&str], shells: &[Shell]) -> String {
    offer(words, shells).line.unwrap_or_default()
}

/// Each of [`HOSTILE`] with how it is written for `shells`.
fn written(shells: &[Shell]) -> Vec<String> {
    HOSTILE.iter().map(|value| typed(value, shells)).collect()
}

/// A POSIX shell takes any of them: in double quotes where it reads nothing there, and
/// otherwise in single ones, a quote and a backslash outside them.
#[test]
fn a_posix_shell_is_handed_each_value_whole() {
    assert_eq!(
        written(POSIX),
        [
            r#""a' b""#,
            r#"'a" b'"#,
            "'a$(id)'",
            "'a`id`'",
            r#""a;id""#,
            r#""a|id""#,
            r#""a&id""#,
            "\"a\nid\"",
            r"'a'\\''\''; id'",
        ]
    );
}

/// `PowerShell` alone takes any of them, a quote written twice between single ones.
#[test]
fn powershell_is_handed_each_value_whole() {
    assert_eq!(
        written(&[Shell::PowerShell]),
        [
            r#""a' b""#,
            r#"'a" b'"#,
            "'a$(id)'",
            "'a`id`'",
            r#""a;id""#,
            r#""a|id""#,
            r#""a&id""#,
            "\"a\nid\"",
            r#""a\'; id""#,
        ]
    );
}

/// The command prompt has double quotes alone: a value it reads something in there is left for
/// whoever types the line.
#[test]
fn the_command_prompt_is_handed_only_what_double_quotes_hold() {
    assert_eq!(
        written(&[Shell::Cmd]),
        [
            r#""a' b""#,
            UNTYPED,
            r#""a$(id)""#,
            r#""a`id`""#,
            r#""a;id""#,
            r#""a|id""#,
            r#""a&id""#,
            UNTYPED,
            r#""a\'; id""#,
        ]
    );
    assert_eq!(typed("%PATH%", &[Shell::Cmd]), UNTYPED);
}

/// A Windows line may reach either of its shells, so what only one of them reads as text is
/// left out: the command prompt runs what follows `&` between single quotes.
#[test]
fn a_windows_line_is_safe_in_both_of_its_shells() {
    assert_eq!(
        written(WINDOWS),
        [
            r#""a' b""#,
            UNTYPED,
            "'a$(id)'",
            "'a`id`'",
            r#""a;id""#,
            r#""a|id""#,
            r#""a&id""#,
            UNTYPED,
            r#""a\'; id""#,
        ]
    );
    assert_eq!(typed("$5 & calc", WINDOWS), UNTYPED);
    assert_eq!(typed("100% legal", WINDOWS), UNTYPED);
}

/// Single quotes mean nothing to the command prompt, which ends a word at a space inside them
/// all the same: a name holding what only they would keep as text, and a letter that ends a
/// word, is left for whoever types the line, so that no name adds a flag of its own.
#[test]
fn no_name_adds_a_flag_where_the_command_prompt_may_read_it() {
    let torrent = r"x --config-dir=C:\evil$";
    for shells in [WINDOWS, ANY] {
        for name in [torrent, "a $(id)", "a`b,c", "a$b;c", "a$b=c", "=$b"] {
            assert_eq!(typed(name, shells), UNTYPED, "{name}");
        }
        let line = offer(&["lemonfiber", "stop-seeding", torrent], shells);
        assert_eq!((line.line, line.by_hand), (None, vec![torrent.to_owned()]));
    }
    assert_eq!(typed(torrent, &[Shell::PowerShell]), format!("'{torrent}'"));
}

/// A line whose reader is not known holds only what every shell reads alike.
#[test]
fn a_line_for_an_unknown_machine_is_safe_in_every_shell() {
    assert_eq!(
        written(ANY),
        [
            r#""a' b""#,
            UNTYPED,
            "'a$(id)'",
            "'a`id`'",
            r#""a;id""#,
            r#""a|id""#,
            r#""a&id""#,
            UNTYPED,
            UNTYPED,
        ]
    );
    assert_eq!(typed("it's $5", ANY), UNTYPED);
    assert_eq!(typed(r"C:\media", ANY), UNTYPED);
}

/// A command holding a word with no safe form is no line: the safe words are said, and the
/// word stands on a line of its own as the text it is, with nothing after it there.
#[test]
fn a_word_with_no_safe_form_is_shown_beside_the_command() {
    let name = r#"it's "$(id)" & more"#;
    let offered = offer(&["lemonfiber", "trace", name, "--offer", "1a2b"], WINDOWS);
    assert_eq!(offered.line, None);
    assert_eq!(offered.by_hand, [name]);
    let said = offered.said();
    assert_eq!(
        said.lines().collect::<Vec<_>>(),
        [
            "lemonfiber trace, then by hand, as one word, the text on the next line, which is no \
             part of a command",
            r#"    it's "$(id)" & more"#,
            "then --offer 1a2b",
        ]
    );
    assert!(is_by_hand(&said));

    let twice = offer(&["a\nb", "c\u{3}d"], ANY);
    assert_eq!(twice.by_hand, ["a\nb", "c\u{3}d"]);
    assert_eq!(
        twice.said().lines().skip(1).collect::<Vec<_>>(),
        [
            r"    a\nb",
            "then by hand, as one word, the text on the next line, which is no part of a command",
            r"    c\u{3}d",
        ]
    );
}

/// A command every word of which is safe is a line, and nothing is left to type by hand.
#[test]
fn a_safe_command_is_a_line() {
    let offered = offer(&["lemonfiber", "trace", "two words"], ANY);
    assert_eq!(
        offered.line.as_deref(),
        Some(r#"lemonfiber trace "two words""#)
    );
    assert!(offered.by_hand.is_empty());
    assert_eq!(offered.clone().said(), r#"lemonfiber trace "two words""#);
    assert!(!is_by_hand(&offered.said()));
    assert!(is_by_hand(LEFT_OUT));
}

/// A command with a value to fill in is not one to copy as it is, and one without is.
#[test]
fn a_command_with_a_value_to_fill_in_is_unfinished() {
    for said in [
        "lemonfiber logs <service>",
        "lemonfiber settings set tz=<value>",
        LEFT_OUT,
    ] {
        assert!(is_unfinished(said), "{said}");
    }
    for said in ["lemonfiber logs sonarr", "lemonfiber settings set tz=UTC"] {
        assert!(!is_unfinished(said), "{said}");
    }
}

/// Commands to type in order stand in one sentence, and on lines of their own where one
/// leaves a word to type by hand.
#[test]
fn commands_in_order_keep_what_is_text_on_its_own_line() {
    let safe = offer(&["lemonfiber", "up"], ANY).said();
    assert_eq!(
        in_order(&[safe.clone(), safe.clone()]),
        "lemonfiber up; lemonfiber up. "
    );
    let left = offer(&["rm", "a\nb"], ANY).said();
    let said = in_order(&[left, safe]);
    assert_eq!(
        said.lines().skip(2).collect::<Vec<_>>(),
        [r"    a\nb", "lemonfiber up"]
    );
    assert!(said.ends_with('\n'));
}

/// A key a terminal acts on is handed to no shell.
#[test]
fn a_control_key_is_never_part_of_a_line() {
    for key in ["a\u{3}id", "a\u{1b}[201~id", "a\rid", "a\tid"] {
        for shells in [POSIX, WINDOWS, ANY] {
            assert_eq!(typed(key, shells), UNTYPED);
        }
    }
}

/// A path that holds what is no text is shown with a mark in its place, and what is shown is
/// the name of something else, so it is never part of a line.
#[test]
fn a_path_that_is_no_text_is_never_part_of_a_line() {
    let shown = "/srv/odd\u{fffd}";
    for shells in [POSIX, WINDOWS, ANY] {
        assert_eq!(typed(shown, shells), UNTYPED);
    }
    let offered = offer(&["chmod", "go-rwx", shown], POSIX);
    assert_eq!(offered.line, None);
    assert!(is_by_hand(&offered.said()));
}

/// `PowerShell` ends a word at a curly single quote as at a straight one, and reads a curly
/// double quote as a straight one.
#[test]
fn a_curly_quote_ends_no_word_for_powershell() {
    for quote in ['\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'] {
        assert_eq!(
            powershell(&format!("a{quote}b")),
            format!("'a{quote}{quote}b'")
        );
    }
    assert_eq!(typed("\u{201d}id", WINDOWS), "'\u{201d}id'");
}

/// Between single quotes `fish` reads a backslash, so it stands outside them.
#[test]
fn a_backslash_stands_outside_the_quotes() {
    assert_eq!(posix(r"a\b"), r"'a'\\'b'");
    assert_eq!(posix("it's"), r"'it'\''s'");
}

/// A word no shell reads anything into is typed as it is, and any other in quotes.
#[test]
fn a_plain_word_is_typed_without_quotes() {
    for shells in [POSIX, WINDOWS, ANY] {
        for plain in ["tv", "render@jellyfin", "/srv/media", "https://host:80/a=b"] {
            assert_eq!(typed(plain, shells), plain);
        }
        for other in ["", "two words", "@splatted", "=command", "a,b", "~/media"] {
            assert_eq!(typed(other, shells), format!("\"{other}\""));
        }
    }
    assert_eq!(typed(r"C:\media", WINDOWS), r"C:\media");
}

/// A command is copied as the words it runs: one holding a space stays one, and the rest are
/// as they were.
#[test]
fn a_word_holding_a_space_stays_one_word_of_the_command_shown() {
    let words = ["docker", "compose", "-f", "/srv/my media/compose.yml", "up"];
    assert_eq!(
        line(&words, POSIX),
        r#"docker compose -f "/srv/my media/compose.yml" up"#
    );
    assert_eq!(
        line(&[r"C:\Program Files\lemonfiber.exe", "up"], WINDOWS),
        r#"& "C:\Program Files\lemonfiber.exe" up"#
    );
    assert_eq!(
        line(&["/my programs/lemonfiber", "up"], ANY),
        r#""/my programs/lemonfiber" up"#
    );
    assert_eq!(line(&["lemonfiber", "up"], WINDOWS), "lemonfiber up");
}

/// A Windows binary cannot tell which of its shells started it, and a Linux one is in a
/// container, read from anywhere, until the run has settled that it is not.
#[test]
fn the_shells_follow_from_the_machine_and_the_container() {
    for contained in [None, Some(false), Some(true)] {
        assert_eq!(at(HostOs::Windows, contained), WINDOWS);
        assert_eq!(at(HostOs::MacOs, contained), POSIX);
    }
    assert_eq!(at(HostOs::Linux, None), ANY);
    assert_eq!(at(HostOs::Linux, Some(true)), ANY);
    assert_eq!(at(HostOs::Linux, Some(false)), POSIX);
}

/// The run settles it once, and what it writes afterwards follows it.
#[test]
fn what_the_run_settled_is_what_a_line_is_written_for() {
    settle(true);
    settle(false);
    let settled = at(crate::host::HOST_OS, Some(true));
    assert_eq!(reading(), settled);
    for said in ["tv", "two words", "a$(id)", "a;id", "a | b", ""] {
        assert_eq!(word(said), typed(said, settled));
        assert_eq!(here(&["run", said]), format!("run {}", word(said)));
        assert_eq!(
            here(&["run", said, "tv"]),
            format!("run {}", words(&[said, "tv"]))
        );
    }
    assert_eq!(word("a\u{3}b"), LEFT_OUT);
}

/// A path of Windows stands as it is on a Windows machine, and between quotes where it holds a
/// space, unless it ends in the backslash that would take the closing quote with it.
#[test]
fn a_windows_path_is_handed_back_whole_on_windows() {
    assert_eq!(typed(r"C:\Media\Films", WINDOWS), r"C:\Media\Films");
    assert_eq!(typed(r"C:\Media\", WINDOWS), r"C:\Media\");
    assert_eq!(typed(r"C:\My Media", WINDOWS), r#""C:\My Media""#);
    for shells in [WINDOWS, ANY, &[Shell::PowerShell], &[Shell::Cmd]] {
        assert_eq!(typed(r"C:\My Media\", shells), UNTYPED);
    }
}

/// What one shell of Windows reads in a bare word is never left bare for either.
#[test]
fn a_word_a_windows_shell_reads_something_in_is_never_left_bare() {
    for shells in [POSIX, WINDOWS, ANY] {
        for word in ["@args", "=5", "a,b"] {
            assert_eq!(typed(word, shells), format!("\"{word}\""), "{shells:?}");
        }
    }
    assert_eq!(typed("%NAME%", POSIX), "\"%NAME%\"");
    for shells in [WINDOWS, ANY] {
        assert_eq!(typed("%NAME%", shells), UNTYPED);
    }
}
