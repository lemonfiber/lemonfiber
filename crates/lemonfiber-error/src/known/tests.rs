use super::{is_known, know};
use crate::problem::Remedy;
use crate::shell::{here, is_by_hand};
use crate::withheld::{withheld_text, REDACTED};

/// The setting of a plugin whose own name sounds like a secret, learnt from what declares it.
fn learnt() {
    know(["authelia:totp-issuer", "x:user-times"].map(str::to_owned));
}

#[test]
fn a_known_name_stands_whole_in_a_command_whatever_it_sounds_like() {
    learnt();
    for (words, line) in [
        (
            ["lemonfiber", "settings", "clear", "authelia:totp-issuer"],
            "lemonfiber settings clear authelia:totp-issuer",
        ),
        (
            ["lemonfiber", "settings", "set", "x:user-times=@daily"],
            "lemonfiber settings set x:user-times=@daily",
        ),
    ] {
        let said = here(&words);
        assert_eq!(said, line);
        let remedy = Remedy::new("Run it").with_detail(said);
        assert_eq!(remedy.detail.as_deref(), Some(line));
        assert!(!remedy.by_hand);
    }
}

#[test]
fn what_a_known_name_is_set_to_is_withheld_and_so_is_a_name_nobody_knows() {
    learnt();
    for line in [
        "x:user-times=hunter2",
        "authelia:totp-issuer=hunter2",
        "authelia:hunter2",
        "password: x:user-times",
    ] {
        assert!(withheld_text(line).contains(REDACTED), "{line}");
    }
    assert!(is_by_hand(&here(&[
        "lemonfiber",
        "trace",
        "authelia:typed"
    ])));
    assert!(is_known("\"authelia:totp-issuer\",") && !is_known("authelia"));
}
