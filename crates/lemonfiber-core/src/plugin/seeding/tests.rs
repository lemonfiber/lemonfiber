use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use base64::Engine as _;
use lemonfiber_fixtures::ports::Chance;

use lemonfiber_manifest::container::Minted;

use super::{MINTED_BYTES, Shipped, mint, minted_as, shapes, starting, upstream, written};
use crate::plugin::Lands;

/// The value the store holds as `api-key`.
const HELD: &str = "0123456789abcdef0123456789abcdef";

/// What the store holds: `api-key` alone.
fn held(secret: &str) -> Option<String> {
    (secret == "api-key").then(|| HELD.to_owned())
}

#[test]
fn a_minted_secret_is_32_lowercase_hexadecimal_digits_and_none_without_random_bytes() {
    let minted = mint(&Chance::exactly(Some(vec![0xab; MINTED_BYTES])));
    assert_eq!(minted.as_deref(), Some("abababababababababababababababab"));
    assert_eq!(mint(&Chance::exactly(None)), None);
}

#[test]
fn a_starting_file_is_written_with_the_value_where_it_names_a_secret() {
    let written = written(
        b"[misc]\napi_key = {{secret:api-key}}\n",
        &held,
        &Chance::cycling(),
    );
    assert_eq!(
        written.as_deref(),
        Ok(format!("[misc]\napi_key = {HELD}\n").as_bytes())
    );
}

#[test]
fn a_file_naming_no_secret_is_written_as_shipped_whatever_it_holds() {
    let binary = [0xff, 0x00, 0x7b, 0x7b];
    assert_eq!(
        written(&binary, &held, &Chance::cycling()),
        Ok(binary.to_vec())
    );
}

#[test]
fn the_hashed_form_is_a_salted_pbkdf2_of_the_value_that_verifies() {
    let salt = vec![7_u8; 16];
    let written = written(
        b"WebUI\\Password_PBKDF2=\"{{secret:api-key|pbkdf2}}\"",
        &held,
        &Chance::exactly(Some(salt.clone())),
    )
    .ok()
    .and_then(|bytes| String::from_utf8(bytes).ok())
    .unwrap_or_default();
    let inner = written
        .split_once("@ByteArray(")
        .and_then(|(_, rest)| rest.split_once(")\""))
        .map(|(inner, _)| inner)
        .unwrap_or_default();
    let (salted, hash) = inner.split_once(':').unwrap_or_default();
    let encoded = base64::engine::general_purpose::STANDARD;
    assert_eq!(encoded.decode(salted).ok(), Some(salt.clone()));
    let hash = encoded.decode(hash).unwrap_or_default();
    let verified = ring::pbkdf2::verify(
        ring::pbkdf2::PBKDF2_HMAC_SHA512,
        super::ROUNDS,
        &salt,
        HELD.as_bytes(),
        &hash,
    );
    assert!(verified.is_ok(), "{written}");
    assert!(!written.contains("0123456789abcdef"));
}

#[test]
fn a_secret_nothing_holds_is_named_by_its_placeholder_and_never_by_a_value() {
    let refused = written(b"key = {{secret:other}}", &held, &Chance::cycling());
    assert_eq!(
        refused,
        Err(
            "the placeholder for secret other in the plain form, whose secret nothing holds"
                .to_owned()
        )
    );
}

#[test]
fn an_adapter_is_handed_each_field_with_its_secrets_value() {
    let fields = BTreeMap::from([("api_key".to_owned(), "api-key".to_owned())]);
    assert_eq!(
        upstream(&fields, &BTreeSet::new(), &held),
        Ok(format!(r#"{{"api_key":"{HELD}"}}"#))
    );
    let missing = BTreeMap::from([("api_key".to_owned(), "other".to_owned())]);
    assert!(
        upstream(&missing, &BTreeSet::new(), &held)
            .is_err_and(|why| why.contains("api_key names the secret other"))
    );
}

#[test]
fn a_code_that_lapses_is_handed_while_it_is_held_and_left_out_once_it_is_not() {
    let fields = BTreeMap::from([
        ("api_key".to_owned(), "api-key".to_owned()),
        ("claim_code".to_owned(), "other".to_owned()),
    ]);
    let lapsing = BTreeSet::from(["other".to_owned()]);
    assert_eq!(
        upstream(&fields, &lapsing, &held),
        Ok(format!(r#"{{"api_key":"{HELD}"}}"#))
    );
    let entered = |secret: &str| Some(format!("{secret}-value"));
    assert_eq!(
        upstream(&fields, &lapsing, &entered),
        Ok(r#"{"api_key":"api-key-value","claim_code":"other-value"}"#.to_owned())
    );
}

#[test]
fn a_starting_file_is_planned_only_where_the_service_holds_none_yet() {
    let shipped = |path: &str, bytes: &[u8]| Shipped {
        service: "sabnzbd".to_owned(),
        path: path.to_owned(),
        bytes: bytes.to_vec(),
    };
    let stack = Path::new("/opt/stack");
    let planned = starting(
        vec![
            shipped("sabnzbd.ini", b"api_key = {{secret:api-key}}"),
            shipped("theme.css", b"body {}"),
            shipped("kept.ini", b"kept"),
        ],
        stack,
        &|at| at.ends_with("kept.ini"),
    );
    let read: Vec<(String, bool)> = planned
        .iter()
        .map(|one| {
            (
                one.path.display().to_string(),
                matches!(one.lands, Lands::Starting { seeded: true, .. }),
            )
        })
        .collect();
    assert_eq!(
        read,
        vec![
            ("/opt/stack/config/sabnzbd/sabnzbd.ini".to_owned(), true),
            ("/opt/stack/config/sabnzbd/theme.css".to_owned(), false),
        ]
    );
}

#[test]
fn a_services_starting_files_hold_no_more_placeholders_in_all_than_it_may() {
    let text = "{{secret:api-key}}\n".repeat(9);
    let shipped = |service: &str, path: &str| Shipped {
        service: service.to_owned(),
        path: path.to_owned(),
        bytes: text.clone().into_bytes(),
    };
    let said = super::refusing::crowded(&[
        shipped("kiosk", "a.ini"),
        shipped("kiosk", "b.ini"),
        shipped("adapter", "c.ini"),
    ]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said.iter().all(|one| one.location == "config/kiosk"
        && one.message.contains("holds 18 placeholders, past the 16")));
}

#[test]
fn the_hashed_form_is_refused_without_random_bytes_to_salt_it() {
    let refused = written(
        b"WebUI\\Password_PBKDF2=\"{{secret:api-key|pbkdf2}}\"",
        &held,
        &Chance::exactly(None),
    );
    assert_eq!(refused, Err(super::UNMINTED.to_owned()));
}

#[test]
fn a_replaced_value_is_written_where_the_old_one_stands_and_nothing_else_moves() {
    let template = b"[misc]\napi_key = {{secret:api-key}}\nport = 8080\n";
    let current = b"[misc]\nhost = 0.0.0.0\napi_key = was\nport = 8080\n# written by the service\n";
    let replaced = super::replaced(template, current, "api-key", "fedcba", &Chance::cycling());
    assert_eq!(
        replaced,
        Ok(Some(
            b"[misc]\nhost = 0.0.0.0\napi_key = fedcba\nport = 8080\n# written by the service\n"
                .to_vec()
        ))
    );
    assert_eq!(
        super::replaced(template, current, "other", "fedcba", &Chance::cycling()),
        Ok(None)
    );
}

#[test]
fn a_file_holding_nothing_but_a_secret_holds_it_on_its_one_line_that_is_not_blank() {
    for (template, current, replaced) in [
        ("{{secret:api-key}}", "0123", "fedcba"),
        ("{{secret:api-key}}\n", "0123\n", "fedcba\n"),
        ("{{secret:api-key}}", "\n0123\n\n", "\nfedcba\n\n"),
    ] {
        assert_eq!(
            super::replaced(
                template.as_bytes(),
                current.as_bytes(),
                "api-key",
                "fedcba",
                &Chance::cycling()
            ),
            Ok(Some(replaced.as_bytes().to_vec())),
            "{current:?}"
        );
    }
}

#[test]
fn a_replacement_whose_line_is_gone_twice_there_or_unanchored_is_refused() {
    let random = Chance::cycling();
    let template = b"api_key = {{secret:api-key}}\n";
    for (template, current, says) in [
        (
            &template[..],
            &b"apikey = 0123\n"[..],
            "is not where the service keeps it now",
        ),
        (
            &template[..],
            &b"api_key = 01\napi_key = 23\n"[..],
            "is not where the service keeps it now",
        ),
        (
            &b"[misc]\n{{secret:api-key}}\n"[..],
            &b"[misc]\n0123\n"[..],
            "stands alone on its line",
        ),
        (
            &b"{{secret:api-key}}"[..],
            &b"0123\n4567\n"[..],
            "is not where the service keeps it now",
        ),
        (
            &b"{{secret:api-key}}"[..],
            &b"\n"[..],
            "is not where the service keeps it now",
        ),
        (&template[..], &[0xff, 0xfe][..], "it is not text"),
        (
            &[0xff, 0xfe][..],
            &b"api_key = 0123\n"[..],
            "it is not text",
        ),
        (
            &b"api_key = {{secret:api-key\n"[..],
            &b"api_key = 0123\n"[..],
            "never closes",
        ),
    ] {
        let refused = super::replaced(template, current, "api-key", "fedcba", &random);
        assert!(
            refused.as_ref().is_err_and(|why| why.contains(says)),
            "{says}: {refused:?}"
        );
    }
}

#[test]
fn a_replaced_hash_is_derived_afresh_for_the_new_value() {
    let hashing = |random: &Chance| {
        super::replaced(
            b"WebUI\\Password_PBKDF2=\"{{secret:api-key|pbkdf2}}\"\n",
            b"WebUI\\Port=8080\nWebUI\\Password_PBKDF2=\"@ByteArray(old:old)\"\n",
            "api-key",
            "fedcba",
            random,
        )
    };
    assert_eq!(
        hashing(&Chance::exactly(None)),
        Err(super::UNMINTED.to_owned())
    );
    let replaced = hashing(&Chance::exactly(Some(vec![9_u8; 16])))
        .ok()
        .flatten()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default();
    assert!(replaced.starts_with("WebUI\\Port=8080\nWebUI\\Password_PBKDF2=\"@ByteArray("));
    assert!(!replaced.contains("old:old"), "{replaced}");
}

#[test]
fn the_bcrypt_form_is_a_salted_cost_ten_hash_of_the_value_that_verifies() {
    let written = written(
        b"auth-users: [\"lemonfiber:{{secret:api-key|bcrypt}}:admin\"]",
        &held,
        &Chance::exactly(Some(vec![7_u8; 16])),
    )
    .ok()
    .and_then(|bytes| String::from_utf8(bytes).ok())
    .unwrap_or_default();
    let hash = written
        .split_once("lemonfiber:")
        .and_then(|(_, rest)| rest.split_once(":admin"))
        .map(|(hash, _)| hash)
        .unwrap_or_default();

    assert!(hash.starts_with("$2b$10$"), "{written}");
    assert!(bcrypt::verify(HELD, hash).unwrap_or(false), "{written}");
    assert!(!written.contains(HELD));
    assert_eq!(
        super::written(b"{{secret:api-key|bcrypt}}", &held, &Chance::exactly(None)),
        Err(super::UNMINTED.to_owned())
    );
}

#[test]
fn a_secret_with_no_value_is_written_as_nothing_in_every_form_and_never_hashed() {
    let none = |_: &str| Some(String::new());
    assert_eq!(
        super::written(
            b"plain=<{{secret:api-key}}> pbkdf2=<{{secret:api-key|pbkdf2}}> \
              bcrypt=<{{secret:api-key|bcrypt}}>",
            &none,
            &Chance::cycling(),
        ),
        Ok(b"plain=<> pbkdf2=<> bcrypt=<>".to_vec())
    );
}

/// A value bcrypt would not hash whole is refused rather than cut short, whether the file
/// is written or one line of it replaced, and the refusal never quotes the value.
#[test]
fn a_value_bcrypt_would_cut_short_is_refused_and_one_byte_less_is_hashed() {
    let longest = "a".repeat(71);
    let too_long = "b".repeat(72);
    let salt = || Chance::exactly(Some(vec![3_u8; 16]));
    let template = b"auth-users: [\"lemonfiber:{{secret:api-key|bcrypt}}:admin\"]\n";
    let current = b"auth-users: [\"lemonfiber:old:admin\"]\n";

    let whole = super::written(
        b"{{secret:api-key|bcrypt}}",
        &|_| Some(longest.clone()),
        &salt(),
    )
    .ok()
    .and_then(|bytes| String::from_utf8(bytes).ok())
    .unwrap_or_default();
    assert!(bcrypt::verify(&longest, &whole).unwrap_or(false));

    let refused = [
        super::written(
            b"{{secret:api-key|bcrypt}}",
            &|_| Some(too_long.clone()),
            &salt(),
        )
        .err(),
        super::replaced(template, current, "api-key", &too_long, &salt()).err(),
    ];
    for refusal in refused {
        let said = refusal.unwrap_or_default();
        assert!(said.contains("secret api-key in the bcrypt form") && said.contains("72 bytes"));
        assert!(!said.contains(&too_long));
    }
}

#[test]
fn a_replaced_bcrypt_hash_is_made_afresh_and_none_without_random_bytes() {
    let crypting = |random: &Chance| {
        super::replaced(
            b"auth-users: [\"lemonfiber:{{secret:api-key|bcrypt}}:admin\"]\n",
            b"base-url: x\nauth-users: [\"lemonfiber:old:admin\"]\n",
            "api-key",
            "fedcba",
            random,
        )
    };
    assert_eq!(
        crypting(&Chance::exactly(None)),
        Err(super::UNMINTED.to_owned())
    );
    let replaced = crypting(&Chance::exactly(Some(vec![9_u8; 16])))
        .ok()
        .flatten()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_default();
    assert!(
        replaced.starts_with("base-url: x\nauth-users: [\"lemonfiber:$2b$10$"),
        "{replaced}"
    );
    assert!(!replaced.contains(":old:"), "{replaced}");
}

/// Whether `value` holds 32 characters, every one of them a letter, a digit or `-_.~`, and
/// at least one of each class.
fn a_password(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|one| one.is_ascii_alphanumeric() || b"-_.~".contains(&one))
        && value.bytes().any(|one| one.is_ascii_uppercase())
        && value.bytes().any(|one| one.is_ascii_lowercase())
        && value.bytes().any(|one| one.is_ascii_digit())
        && value.bytes().any(|one| b"-_.~".contains(&one))
}

#[test]
fn a_minted_password_holds_every_class_however_alike_its_random_bytes() {
    for random in [
        Chance::cycling(),
        Chance::exactly(Some(vec![0x00; 80])),
        Chance::exactly(Some(vec![0xff; 80])),
        Chance::exactly(Some(vec![0xcd; 80])),
    ] {
        let value = minted_as(&random, Minted::Password, "plugin").unwrap_or_default();
        assert!(a_password(&value));
    }
}

#[test]
fn a_minted_password_is_nothing_without_enough_random_bytes() {
    assert_eq!(
        minted_as(&Chance::exactly(None), Minted::Password, "plugin"),
        None
    );
    assert_eq!(
        minted_as(
            &Chance::exactly(Some(vec![0x10; 79])),
            Minted::Password,
            "plugin"
        ),
        None
    );
}

#[test]
fn a_key_is_minted_as_before_and_an_unminted_secret_is_minted_nothing() {
    let random = Chance::exactly(Some(vec![0xab; MINTED_BYTES]));
    assert_eq!(minted_as(&random, Minted::Key, "plugin"), mint(&random));
    assert_eq!(minted_as(&random, Minted::Not, "plugin"), None);
}

#[test]
fn a_minted_email_is_a_key_at_the_plugins_own_invalid_domain() {
    let random = Chance::exactly(Some(vec![0xab; MINTED_BYTES]));
    assert_eq!(
        minted_as(&random, Minted::Email, "kiosk"),
        Some(format!("{}@kiosk.invalid", "ab".repeat(MINTED_BYTES)))
    );
    assert_eq!(
        minted_as(&Chance::exactly(None), Minted::Email, "kiosk"),
        None
    );
}

#[test]
fn a_minted_name_is_sixteen_hexadecimal_characters() {
    assert_eq!(
        minted_as(
            &Chance::exactly(Some(vec![0xab; 8])),
            Minted::Name,
            "trackarr"
        ),
        Some("ab".repeat(8))
    );
    assert_eq!(
        minted_as(&Chance::exactly(None), Minted::Name, "trackarr"),
        None
    );
}

#[test]
fn a_minted_email_is_one_an_adapter_reads_from_its_upstream() {
    for plugin in ["kiosk", "plugin-2"] {
        let random = Chance::exactly(Some(
            (0..MINTED_BYTES)
                .filter_map(|at| u8::try_from(at * 17).ok())
                .collect(),
        ));
        let minted = minted_as(&random, Minted::Email, plugin).unwrap_or_default();
        assert!(
            lemonfiber_contract::adapter::minted_email(&minted),
            "{plugin}"
        );
    }
}

#[test]
fn the_shapes_a_manifest_declares_are_read_beside_it_and_a_key_is_the_default() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("minted-shapes");
    let _ = std::fs::write(
        dir.join(lemonfiber_bundle::MANIFEST),
        crate::plugin::program::tests::declaring_a_password(),
    );

    let read = shapes(&dir);

    assert_eq!(read.of("admin-password"), Minted::Password);
    assert_eq!(read.of("never-declared"), Minted::Key);
    assert_eq!(
        shapes(Path::new("/lemonfiber/no/such/plugin")),
        super::Shapes::default()
    );
}

#[test]
fn a_starting_file_where_a_declared_certificate_is_written_is_refused() {
    let declaring = crate::plugin::program::tests::RUNNING.replace(
        "user_mode     = \"uid\"\n",
        "user_mode     = \"uid\"\ncertificate   = { key = \"tls/key.pem\", certificate = \"tls/certificate.pem\", names = [\"qualitysync\"] }\n",
    );
    let manifest = lemonfiber_plugin::Manifest::from_toml(&declaring);
    assert!(manifest.is_ok(), "{manifest:?}");
    let shipped = |service: &str, path: &str| Shipped {
        service: service.to_owned(),
        path: path.to_owned(),
        bytes: b"x".to_vec(),
    };
    let said = manifest
        .map(|manifest| {
            super::refusing::covered(
                &manifest,
                &[
                    shipped("qualitysync", "tls/key.pem"),
                    shipped("qualitysync", "recyclarr.yml"),
                    shipped("other", "tls/certificate.pem"),
                ],
            )
        })
        .unwrap_or_default();
    assert_eq!(
        said.iter()
            .map(|one| (one.location.as_str(), one.message.as_str()))
            .collect::<Vec<_>>(),
        vec![(
            "service qualitysync.certificate",
            "tls/key.pem is a starting file, where lemonfiber writes the certificate it declares"
        )]
    );
}

#[test]
fn only_a_declared_services_directory_may_hold_starting_files() {
    let source = lemonfiber_fixtures::scratch::Scratch::new("seeding-strays");
    for (path, bytes) in [
        ("config/kiosk/settings.yml", "a: 1"),
        ("config/kavita/settings.yml", "b: 2"),
        ("config/loose.yml", "c: 3"),
    ] {
        let file = source.join(path);
        assert!(
            file.parent()
                .is_some_and(|dir| std::fs::create_dir_all(dir).is_ok())
        );
        assert!(std::fs::write(file, bytes).is_ok());
    }
    let found: Vec<String> = super::refusing::strays(["kiosk"], &source)
        .into_iter()
        .map(|refused| refused.location)
        .collect();
    assert_eq!(found, ["config/kavita", "config/loose.yml"]);
    let nowhere = lemonfiber_fixtures::scratch::Scratch::new("seeding-no-tree");
    assert!(super::refusing::strays(["kiosk"], &nowhere).is_empty());
}

/// What the line of a file shipped as `key = <placeholder>` is said of where it now holds
/// `held`, asked whether that is `value`.
fn judged_line(form: &str, held: &str, value: &str) -> Result<(), String> {
    super::holding(
        format!("[a]\nkey = {{{{secret:one{form}}}}}\n").as_bytes(),
        &format!("[a]\nkey = {held}\nport = 1\n"),
        "one",
        value,
    )
}

#[test]
fn a_line_holds_a_value_in_the_form_asked_for_under_whatever_salt() {
    let salted = |byte: u8| lemonfiber_fixtures::ports::Chance::turning(byte);
    for byte in [1, 9] {
        let derived = super::hashed("new", &salted(byte)).unwrap_or_default();
        assert_eq!(judged_line("|pbkdf2", &derived, "new"), Ok(()));
        assert!(judged_line("|pbkdf2", &derived, "other").is_err());
        let hash = super::bcrypt_hashed("new", &salted(byte), "one").unwrap_or_default();
        assert_eq!(judged_line("|bcrypt", &hash, "new"), Ok(()));
        assert!(judged_line("|bcrypt", &hash, "other").is_err());
    }
    assert_eq!(judged_line("", "new", "new"), Ok(()));
    for (form, holds) in [
        ("", "other"),
        ("|pbkdf2", "new"),
        ("|pbkdf2", "@ByteArray(!:!)"),
        ("|bcrypt", "new"),
    ] {
        assert!(
            judged_line(form, holds, "new").is_err_and(|why| why.contains("something other than")),
            "{form} {holds}"
        );
    }
}

#[test]
fn a_line_that_is_gone_stands_twice_or_was_never_findable_holds_nothing() {
    let shipped = b"key = {{secret:one}}\n";
    for now in ["port = 1\n", "key = new\nkey = new\n"] {
        assert!(
            super::holding(shipped, now, "one", "new")
                .is_err_and(|why| why.contains("is not where the service keeps it"))
        );
    }
    assert!(
        super::holding(b"[a]\n{{secret:one}}\n", "[a]\nnew\n", "one", "new")
            .is_err_and(|why| why.contains("stands alone on its line"))
    );
    assert!(super::holding(b"\xff", "new\n", "one", "new").is_err());
}

#[test]
fn a_file_that_is_nothing_but_a_secret_holds_the_value_its_one_line_does() {
    let holding = |now: &str| super::holding(b"{{secret:one}}", now, "one", "new");
    assert_eq!(holding("new"), Ok(()));
    assert_eq!(holding("\nnew\n"), Ok(()));
    assert!(holding("other").is_err_and(|why| why.contains("something other than")));
    for now in ["", "\n", "new\nnew\n"] {
        assert!(holding(now).is_err_and(|why| why.contains("is not where the service keeps it")));
    }
}
