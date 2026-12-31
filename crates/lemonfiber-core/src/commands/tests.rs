use super::{reissue, reissue_lost, remove, remove_on};

/// A name is quoted only where a shell would read it as more than the word it is.
#[test]
fn a_name_is_quoted_where_a_shell_would_read_more_than_a_name() {
    for plain in ["ana", "ana-2", "ana_b.c", "ana@home.example"] {
        assert_eq!(reissue(plain), format!("lemonfiber reissue {plain}"));
    }
    for (name, quoted) in [
        ("ana b", "\"ana b\""),
        ("", "\"\""),
        ("ana; rm -rf $HOME", "'ana; rm -rf $HOME'"),
    ] {
        assert_eq!(reissue(name), format!("lemonfiber reissue {quoted}"));
    }
}

/// A name that starts as an option does comes last, behind the mark that ends the options.
#[test]
fn a_name_that_starts_as_an_option_does_is_read_as_a_name() {
    assert_eq!(reissue("-ana"), "lemonfiber reissue -- -ana");
    assert_eq!(
        reissue_lost("--lost", true),
        "lemonfiber reissue --lost --confirm -- --lost"
    );
    assert_eq!(
        remove_on("-ana", "7"),
        "lemonfiber remove --offer 7 -- -ana"
    );
}

/// What a command goes ahead with follows the name.
#[test]
fn what_a_command_goes_ahead_with_follows_the_name() {
    assert_eq!(reissue_lost("ana", false), "lemonfiber reissue ana --lost");
    assert_eq!(
        reissue_lost("ana", true),
        "lemonfiber reissue ana --lost --confirm"
    );
    assert_eq!(remove("ana"), "lemonfiber remove ana");
    assert_eq!(remove_on("ana", "7"), "lemonfiber remove ana --offer 7");
}
