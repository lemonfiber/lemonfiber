use super::{
    at, here, line, posix, powershell, reading, settle, typed, word, words, Shell, ANY, POSIX,
    UNTYPED, WINDOWS,
};
use crate::host::HostOs;

/// A value of each kind a shell reads something in, ahead of what it would run.
const HOSTILE: [&str; 9] = [
    "a' b", r#"a" b"#, "a$(id)", "a`id`", "a;id", "a|id", "a&id", "a\nid", r"a\'; id",
];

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

/// A word no shell is safe for is one word that names nothing, in every shell.
#[test]
fn what_stands_for_an_unsafe_word_is_a_word_itself() {
    let inside = UNTYPED.trim_matches('"');
    for shells in [POSIX, WINDOWS, ANY, &[Shell::PowerShell], &[Shell::Cmd]] {
        assert_eq!(typed(inside, shells), UNTYPED);
    }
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
    assert_eq!(typed("\u{201d};id", WINDOWS), "'\u{201d};id'");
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
    for said in ["tv", "two words", "it's $(id)", "a;id", "a | b", ""] {
        assert_eq!(word(said), typed(said, settled));
        assert_eq!(here(&["run", said]), format!("run {}", word(said)));
        assert_eq!(
            here(&["run", said, "tv"]),
            format!("run {}", words(&[said, "tv"]))
        );
    }
}
