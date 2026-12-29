use super::{posix, powershell, reissue, remove};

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

/// A name is quoted only where a shell would read it as more than one word or as an option.
#[test]
fn a_name_is_quoted_where_a_shell_would_read_more_than_a_name() {
    for plain in ["ana", "ana-2", "ana_b.c", "ana@home.example"] {
        assert_eq!(reissue(plain), format!("lemonfiber reissue {plain}"));
    }
    for (name, quoted) in [("ana b", "'ana b'"), ("-ana", "'-ana'"), ("", "''")] {
        assert_eq!(reissue(name), format!("lemonfiber reissue {quoted}"));
        assert_eq!(remove(name), format!("lemonfiber remove {quoted}"));
    }
}
