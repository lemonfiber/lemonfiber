use super::Untried;

#[test]
fn why_an_account_was_not_tried_is_said_in_words() {
    let by = "the house directory".to_owned();
    let why = "the server did not answer".to_owned();
    let said = [
        (Untried::Off, "it is switched off"),
        (
            Untried::Locked,
            "it is locked after too many wrong passwords",
        ),
        (Untried::Closed, "it is closed, so no password opens it"),
        (
            Untried::Outside { by },
            "the house directory answers its sign-in",
        ),
        (Untried::Unclear { why }, "the server did not answer"),
    ];
    for (one, words) in said {
        assert_eq!(one.to_string(), words);
    }
}
