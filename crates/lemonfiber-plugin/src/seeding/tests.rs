use super::{Form, filled, placeholders, refused};
use crate::Manifest;
use crate::refusing::tests::INSTALLABLE;

/// The fixture with a secret of its own service and one of another's.
fn manifest() -> Option<Manifest> {
    let text = INSTALLABLE.to_owned()
        + "\n[[secret]]\nid     = \"api-key\"\nof     = \"kiosk\"\nminted = true\nwhy    = \"Sign \
           in\"\n\n[[secret]]\nid  = \"curator\"\nof  = \"sonarr\"\nwhy = \"Ask the curator\"\n";
    Manifest::from_toml(&text).ok()
}

#[test]
fn every_placeholder_is_read_in_order_with_its_form() {
    let text = "a = {{secret:one}}\nb = {{secret:two|pbkdf2}}\nc = {{other}}\nd = {{secret:three|bcrypt}}\n";
    let named = placeholders(text).unwrap_or_default();
    let read: Vec<(&str, Form)> = named.iter().map(|one| (one.secret, one.form)).collect();
    assert_eq!(
        read,
        vec![
            ("one", Form::Plain),
            ("two", Form::Pbkdf2),
            ("three", Form::Bcrypt)
        ]
    );
    assert_eq!(Form::Bcrypt.word(), "bcrypt");
    assert_eq!(
        named.first().and_then(|one| text.get(one.span.clone())),
        Some("{{secret:one}}")
    );
}

#[test]
fn a_placeholder_that_never_closes_names_no_secret_or_asks_another_form_is_refused() {
    for (text, says) in [
        ("key = {{secret:one", "never closes"),
        ("key = {{secret:}}", "names no secret"),
        (
            "key = {{secret:one|sha1}}",
            "the placeholder for secret one asking for the form sha1",
        ),
    ] {
        let refused = placeholders(text).err().unwrap_or_default();
        assert!(refused.contains(says), "{text}: {refused}");
    }
}

#[test]
fn filling_writes_each_placeholder_and_leaves_everything_else_as_it_was() {
    let filled = filled(
        "[a]\nkey = {{secret:one}} # {{secret:two|pbkdf2}}\n",
        |one| {
            Ok(match one.form {
                Form::Plain => format!("<{}>", one.secret),
                Form::Pbkdf2 | Form::Bcrypt => format!("<hash of {}>", one.secret),
            })
        },
    );
    assert_eq!(filled.as_deref(), Ok("[a]\nkey = <one> # <hash of two>\n"));
}

#[test]
fn a_starting_file_names_only_secrets_its_own_service_holds() {
    let read = manifest();
    assert!(read.is_some(), "the fixture is not a manifest");
    let Some(manifest) = read else {
        return;
    };
    assert!(refused(&manifest, "kiosk", "app.ini", b"key = {{secret:api-key}}\n").is_empty());
    assert!(refused(&manifest, "kiosk", "image.bin", &[0xff, 0xfe, 0x00]).is_empty());
    for (bytes, says) in [
        (
            &b"key = {{secret:missing}}"[..],
            "the placeholder for secret missing in the plain form, whose secret no [[secret]] of \
             this manifest declares",
        ),
        (
            &b"key = {{secret:curator|pbkdf2}}"[..],
            "the placeholder for secret curator in the pbkdf2 form, whose secret is sonarr's",
        ),
        (&b"key = {{secret:api-key|md5}}"[..], "the form md5"),
        (
            &b"\xff{{secret:api-key|pbkdf2}}"[..],
            "has the placeholder for secret api-key in the pbkdf2 form and is not UTF-8",
        ),
        (
            &b"\xff{{secret:api\xffkey}}"[..],
            "names a secret and is not UTF-8",
        ),
    ] {
        let said = refused(&manifest, "kiosk", "app.ini", bytes);
        assert!(
            said.iter()
                .any(|one| one.location == "config/kiosk/app.ini" && one.message.contains(says)),
            "{says}: {said:?}"
        );
    }
    let beside = refused(
        &manifest,
        "kiosk-adapter",
        "app.ini",
        b"key = {{secret:api-key}}\n",
    );
    assert!(
        beside
            .iter()
            .any(|one| one.location == "config/kiosk-adapter/app.ini"
                && one.message.contains(
                    "in the plain form, whose secret is kiosk's rather than kiosk-adapter's"
                )),
        "{beside:?}"
    );
}

#[test]
fn a_file_holding_more_placeholders_than_a_service_may_is_refused() {
    let text = "k = {{secret:one}}\n".repeat(super::MOST_PLACEHOLDERS + 1);
    assert!(placeholders(&text).is_err_and(|why| why.contains("more than 16 placeholders")));
    let most = "k = {{secret:one}}\n".repeat(super::MOST_PLACEHOLDERS);
    assert!(placeholders(&most).is_ok_and(|named| named.len() == super::MOST_PLACEHOLDERS));
}

/// The fixture as an adapter `fronting` its service, with a rehearsal of that service and an
/// unrelated sibling beside it, each of the four holding a secret of its own.
fn rehearsed(fronting: &str) -> Option<Manifest> {
    let service = |id: &str, added: &str| {
        format!(
            "\n[[service]]\nid          = \"{id}\"\nname        = \"{id}\"\n\
             image       = \"docker.io/example/kiosk\"\n\
             digest      = \"sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945\"\n\
             tag         = \"1.11.0\"\ncriticality = \"optional\"\n{added}"
        )
    };
    let secret = |of: &str| {
        format!(
            "\n[[secret]]\nid     = \"{of}-key\"\nof     = \"{of}\"\nminted = true\nwhy    = \
             \"Sign in\"\n"
        )
    };
    let adapter = format!(
        "{fronting}shares_config = \"/upstream\"\n\
         rehearsal   = {{ service = \"kiosk-rehearsal\", at = \"/rehearsal\" }}\n"
    );
    let text = [
        INSTALLABLE.to_owned(),
        service("kiosk-adapter", &adapter),
        service("kiosk-rehearsal", ""),
        service("kiosk-metrics", ""),
        secret("kiosk"),
        secret("kiosk-adapter"),
        secret("kiosk-rehearsal"),
        secret("kiosk-metrics"),
    ]
    .concat();
    Manifest::from_toml(&text).ok()
}

/// Whether a starting file of `service` may name the secret of `of` in `manifest`.
fn may_name(manifest: &Manifest, service: &str, of: &str) -> bool {
    let file = format!("key = {{{{secret:{of}-key}}}}\n");
    refused(manifest, service, "app.ini", file.as_bytes()).is_empty()
}

#[test]
fn a_rehearsals_starting_file_names_its_own_secrets_and_those_of_the_service_it_stands_in_for() {
    let read = rehearsed("fronts      = \"kiosk\"\n");
    assert!(read.is_some(), "the fixture is not a manifest");
    let Some(manifest) = read else {
        return;
    };
    let services = ["kiosk", "kiosk-adapter", "kiosk-rehearsal", "kiosk-metrics"];
    for service in services {
        for of in services {
            let allowed = service == of || (service, of) == ("kiosk-rehearsal", "kiosk");
            assert_eq!(
                may_name(&manifest, service, of),
                allowed,
                "{service} naming the secret of {of}"
            );
        }
    }
}

#[test]
fn a_rehearsal_whose_adapter_fronts_nothing_stands_in_for_nothing() {
    let read = rehearsed("");
    assert!(
        read.is_some_and(|manifest| !may_name(&manifest, "kiosk-rehearsal", "kiosk")),
        "a rehearsal of nothing may name another service's secret"
    );
}
