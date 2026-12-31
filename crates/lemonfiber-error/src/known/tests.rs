use super::{is_known, know};
use crate::problem::Remedy;
use crate::shell::{here, is_by_hand};
use crate::withheld::{withheld_text, REDACTED};

/// The setting of a plugin whose own name sounds like a secret, a secret that does and one that
/// does not, and a setting that is none, learnt from what declares each.
fn learnt() {
    know(
        [
            ("authelia:totp-issuer", false),
            ("x:user-times", false),
            ("x:quality", false),
            ("x:token-lifetime", false),
            ("sonarr:api-key", true),
            ("tracker:address", true),
        ]
        .map(|(name, secret)| (name.to_owned(), secret)),
    );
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

/// What stands after a known name and a separator is withheld as what stands after a name nobody
/// knows is, however the name is quoted or bracketed, and for a declared secret whatever it is
/// called; what a setting that is no secret is set to is shown, unless its name sounds like one:
/// that it is declared as none vouches for its name and not for what it holds.
#[test]
fn what_follows_a_known_secrets_name_is_withheld_however_it_is_written() {
    learnt();
    for line in [
        "sonarr:api-key: abc123",
        "refused sonarr:api-key: abc123 today",
        "rejected (sonarr:api-key): abc123",
        "refused \"sonarr:api-key\": \"abc123\"",
        "refused \"sonarr:api-key:\" abc123",
        "refused sonarr:api-key= abc123",
        "sonarr:api-key=abc123",
        "refused authelia:totp-issuer: abc123",
        "refused x:token-lifetime: abc123",
        "x:token-lifetime=abc123",
        "refused tracker:address: abc123",
        "tracker:address=abc123",
        "refused 'tracker:address=abc123'",
        "sonarr:api-key:abc123",
        "refused {\"sonarr:api-key\":\"abc123\"}",
        "refused sonarr:api-key = abc123",
        "refused sonarr:api-key : abc123",
        "refused sonarr:api-key =abc123",
        "refused tracker:address = abc123",
        "refused authelia:totp-issuer:abc123",
    ] {
        let said = withheld_text(line);
        assert!(
            said.contains(REDACTED) && !said.contains("abc123"),
            "{said}"
        );
        assert_eq!(withheld_text(&said), said);
    }
    for line in [
        "refused x:quality: high",
        "refused x:quality=high",
        "refused x:quality = high",
        "it takes sonarr:api-key from there : high",
    ] {
        assert_eq!(withheld_text(line), line);
    }
    assert!(is_by_hand(&here(&[
        "lemonfiber",
        "settings",
        "set",
        "x:token-lifetime=3600"
    ])));
    assert!(is_known("(sonarr:api-key)") && !is_known("(sonarr:api-key):"));
}
