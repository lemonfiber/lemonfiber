use super::{posix, powershell};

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
