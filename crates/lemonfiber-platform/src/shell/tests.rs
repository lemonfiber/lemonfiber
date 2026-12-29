use super::{here, line, posix, powershell, quoted, typed, word, words};
use crate::host::{HostOs, HOST_OS};

/// A quote inside the word closes nothing, so what follows it stays part of the word.
#[test]
fn a_quote_inside_the_word_stays_in_the_word() {
    assert_eq!(posix("it's; rm -rf ~"), r"'it'\''s; rm -rf ~'");
    assert_eq!(powershell("it's; Remove-Item ~"), "'it''s; Remove-Item ~'");
}

/// A word with a space or a command separator in it is one word.
#[test]
fn a_space_or_a_separator_is_one_word() {
    assert_eq!(posix("/srv/my media/$(id)"), "'/srv/my media/$(id)'");
    assert_eq!(powershell("C:\\my media\\$env:x"), "'C:\\my media\\$env:x'");
}

/// `PowerShell` ends a word at a curly single quote as at a straight one, so each is written
/// twice.
#[test]
fn a_curly_quote_is_written_twice_for_powershell() {
    for quote in ['\u{2018}', '\u{2019}', '\u{201a}', '\u{201b}'] {
        assert_eq!(
            powershell(&format!("a{quote}b")),
            format!("'a{quote}{quote}b'")
        );
    }
}

/// What a shell would read as anything but itself is handed back in single quotes, in which
/// it reads nothing but the quote that ends them.
#[test]
fn what_a_posix_shell_would_read_is_handed_back_as_text() {
    for (said, held) in [
        ("two words", r#""two words""#),
        ("it's", r#""it's""#),
        ("/srv/$(id)", "'/srv/$(id)'"),
        ("`id`", "'`id`'"),
        (r#"a "b""#, r#"'a "b"'"#),
        (r"a\b", r"'a\b'"),
        ("go!", "'go!'"),
        ("it's $5", r"'it'\''s $5'"),
    ] {
        assert_eq!(quoted(said, HostOs::Linux), held);
    }
}

/// `PowerShell` keeps a backslash and an exclamation mark, reads curly quotes as straight
/// ones, and takes a quote inside single quotes written twice.
#[test]
fn what_powershell_would_read_is_handed_back_as_text() {
    for (said, held) in [
        (r"C:\my media", r#""C:\my media""#),
        ("go!", r#""go!""#),
        (r"C:\$(id)", r"'C:\$(id)'"),
        ("a`b", "'a`b'"),
        ("it's $5", "'it''s $5'"),
        ("\u{201d};id", "'\u{201d};id'"),
        ("\u{2019}$5", "'\u{2019}\u{2019}$5'"),
    ] {
        assert_eq!(quoted(said, HostOs::Windows), held);
    }
}

/// A word no shell reads anything into is typed as it is, and any other in quotes.
#[test]
fn a_plain_word_is_typed_without_quotes() {
    for plain in ["tv", "render@jellyfin", "/srv/media", "https://host:80/a=b"] {
        assert_eq!(typed(plain, HostOs::MacOs), plain);
    }
    for other in ["", "two words", "@splatted", "=command", "a,b", "~/media"] {
        assert_eq!(typed(other, HostOs::MacOs), format!("\"{other}\""));
    }
    let path = r"C:\media";
    assert_eq!(typed(path, HostOs::Windows), path);
    assert_eq!(typed(path, HostOs::Linux), format!("'{path}'"));
}

/// A command is copied as the words it runs: one holding a space stays one, and the rest are
/// as they were.
#[test]
fn a_word_holding_a_space_stays_one_word_of_the_command_shown() {
    let words = ["docker", "compose", "-f", "/srv/my media/compose.yml", "up"];
    assert_eq!(here(&words), line(&words, HOST_OS));
    assert_eq!(
        line(&words, HostOs::Linux),
        r#"docker compose -f "/srv/my media/compose.yml" up"#
    );
    assert_eq!(
        line(&[r"C:\Program Files\lemonfiber.exe", "up"], HostOs::Windows),
        r#"& "C:\Program Files\lemonfiber.exe" up"#
    );
    assert_eq!(
        line(&["lemonfiber", "up"], HostOs::Windows),
        "lemonfiber up"
    );
}

/// A value put into a sentence is written as it is in a whole command.
#[test]
fn a_value_in_a_sentence_is_written_as_in_a_command() {
    for said in ["tv", "two words", "it's $(id)", "a;id", "a | b", ""] {
        assert_eq!(format!("run {}", word(said)), here(&["run", said]));
        assert_eq!(
            format!("run {}", words(&[said, "tv"])),
            here(&["run", said, "tv"])
        );
    }
}
