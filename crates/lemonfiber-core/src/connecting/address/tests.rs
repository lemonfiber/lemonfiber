use super::{Address, Unusable};

#[test]
fn an_address_is_kept_as_it_was_given_but_for_the_space_and_the_slash_around_it() {
    for (given, kept, encrypted) in [
        (
            "http://192.168.1.20:8096",
            "http://192.168.1.20:8096",
            false,
        ),
        (
            "  http://Living-Room.local:8096/  ",
            "http://Living-Room.local:8096",
            false,
        ),
        (
            "https://films.example.org/player/",
            "https://films.example.org/player",
            true,
        ),
        ("https://[fd00::20]:8920", "https://[fd00::20]:8920", true),
        ("HTTP://192.168.1.20:80", "HTTP://192.168.1.20:80", false),
    ] {
        let read = Address::read(given);
        assert_eq!(
            read.as_ref()
                .map(|one| (one.as_str(), one.encrypted(), one.beneath("/about"))),
            Ok((kept, encrypted, format!("{kept}/about"))),
            "{given}"
        );
    }
}

#[test]
fn what_is_no_whole_address_and_nothing_more_is_refused() {
    for given in [
        "",
        "192.168.1.20",
        "192.168.1.20:8096",
        "living-room.local",
        "ftp://192.168.1.20",
        "http://",
        "http://ana:hers@192.168.1.20:8096",
        "http://ana@192.168.1.20:8096",
        "http://192.168.1.20:8096/?key=1",
        "http://192.168.1.20:8096/#top",
        "http://192.168.1.20:8096/a/../b",
        "http://192.168.1.20:8096/%2E%2e/b",
        "http://192.168.1.20:8096/./b",
        "http://192.168.1.20:8096\\b",
        "http://192.168.1.20:80 96",
        "http://192.168.1.20:8096/a\tb",
        "http:192.168.1.20:8096",
        "http:/192.168.1.20:8096",
        "http://192.168.1:8096",
        "http://0xC0A80114:8096",
        "http://192.168.1.20:08096",
        "http://192.168.1.20:",
        "http://fïlms.example.org",
        "http://192.168.1.20:8096/fïlms",
        "http://169.254.169.254",
        "http://[::ffff:169.254.169.254]",
        "http://[fe80::1]:8096",
        "http://224.0.0.1:8096",
        "http://255.255.255.255:8096",
    ] {
        assert_eq!(Address::read(given), Err(Unusable::NotOne), "{given:?}");
    }
}

#[test]
fn an_address_only_this_computer_knows_itself_by_is_refused_as_that() {
    for given in [
        "http://localhost:8096",
        "http://LOCALHOST:8096",
        "http://localhost.:8096",
        "http://films.localhost",
        "http://127.0.0.1:8096",
        "http://127.8.8.8:8096",
        "http://0.0.0.0:8096",
        "http://[::1]:8096",
        "http://[::]:8096",
        "http://[::ffff:127.0.0.1]:8096",
        "http://2130706433:8096",
    ] {
        assert_eq!(Address::read(given), Err(Unusable::ItselfAlone), "{given}");
    }
    assert!(Address::read("http://notlocalhost:8096").is_ok());
}
