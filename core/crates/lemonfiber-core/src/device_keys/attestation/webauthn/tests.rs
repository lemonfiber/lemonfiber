use rcgen::PublicKeyData as _;

use super::{algorithm, at, challenge_of, cose, made, Asked, Unmade};
use crate::device_keys::browser::{
    certified, console, described, Format, Registration, CHALLENGE, CREDENTIAL, MODEL,
};
use crate::device_keys::testing::{cbor, now, Authority};
use crate::device_keys::{Backing, PublicKey};

#[test]
fn an_android_key_or_tpm_registration_from_a_listed_model_makes_its_key() {
    for kind_of in [Format::Android, Format::Tpm] {
        let registration = Registration {
            kind_of,
            ..Registration::new()
        };
        let made = registration.made().map(|made| made.model);
        assert_eq!(made, Ok(MODEL.to_owned()));
    }
}

#[test]
fn an_android_key_description_for_another_challenge_or_every_app_does_not_verify() {
    let other = Registration {
        kind_of: Format::Android,
        description: Some(described(&[0; 32], false)),
        ..Registration::new()
    };
    assert_eq!(other.made(), Err(Unmade::Unverified));
    let client = ring::digest::digest(&ring::digest::SHA256, &Registration::new().client());
    let every_app = Registration {
        kind_of: Format::Android,
        description: Some(described(client.as_ref(), true)),
        ..Registration::new()
    };
    assert_eq!(every_app.made(), Err(Unmade::Unverified));
    let undescribed = Registration {
        kind_of: Format::Android,
        description: Some(vec![0x05, 0x00]),
        ..Registration::new()
    };
    assert_eq!(undescribed.made(), Err(Unmade::Unverified));
}

#[test]
fn a_tpm_statement_that_certifies_another_area_does_not_verify() {
    let registration = Registration {
        kind_of: Format::Tpm,
        ..Registration::new()
    };
    let elsewhere = Registration {
        kind_of: Format::Tpm,
        info: Some(certified(b"another area", b"message")),
        ..Registration::new()
    };
    let another_version = Registration {
        kind_of: Format::Tpm,
        version: "1.0",
        ..Registration::new()
    };
    assert!(registration.made().is_ok());
    assert_eq!(elsewhere.made(), Err(Unmade::Unverified));
    assert_eq!(another_version.made(), Err(Unmade::Unverified));
}

#[test]
fn a_packed_registration_from_a_trusted_listed_model_makes_its_key() {
    let registration = Registration::new();
    let made = registration.made();
    let Ok(made) = made else {
        unreachable!("the registration is made: {made:?}")
    };
    let key = PublicKey::from_der(&registration.credential.subject_public_key_info());
    assert_eq!(Some(made.key), key);
    assert_eq!(made.model, MODEL);
    assert_eq!(made.credential, crate::device_keys::encoded(CREDENTIAL));
    assert_eq!(made.count, 7);
    assert_eq!(made.backing, Backing::SecurityKey);
    let platform = registration
        .made_under(
            Some(&registration.metadata(&["internal"], None)),
            &[MODEL.to_uppercase().as_str()],
        )
        .map(|made| made.backing);
    assert_eq!(platform, Ok(Backing::Platform));
    let unnamed = Registration {
        aaguid_extension: None,
        ..Registration::new()
    };
    assert!(unnamed.made().is_ok());
}

#[test]
fn a_registration_made_anywhere_but_the_console_is_refused() {
    let elsewhere = Registration {
        origin: "https://elsewhere.example",
        ..Registration::new()
    };
    assert_eq!(elsewhere.made(), Err(Unmade::NotTheConsole));
    let other_party = Registration {
        host: "elsewhere.example",
        ..Registration::new()
    };
    assert_eq!(other_party.made(), Err(Unmade::NotTheConsole));
    let framed = Registration {
        framed: true,
        ..Registration::new()
    };
    assert_eq!(framed.made(), Err(Unmade::NotTheConsole));
}

#[test]
fn client_data_of_another_kind_or_challenge_or_none_does_not_verify() {
    for registration in [
        Registration {
            kind: "webauthn.get",
            ..Registration::new()
        },
        Registration {
            challenge: "YW5vdGhlcg".to_owned(),
            ..Registration::new()
        },
    ] {
        assert_eq!(registration.made(), Err(Unmade::Unverified));
    }
    let registration = Registration::new();
    let read = made(
        &registration.object(),
        b"not json",
        Asked {
            challenge: CHALLENGE,
            console: &console(),
        },
        None,
        &[],
        now(),
    );
    assert_eq!(read, Err(Unmade::Unverified));
}

#[test]
fn the_flags_refuse_an_absent_or_unverified_user_and_a_passkey_that_syncs() {
    for (flags, refused) in [
        (0x44, Unmade::Unverified),
        (0x05, Unmade::Unverified),
        (0x41, Unmade::UserNotVerified),
        (0x4d, Unmade::Synced),
        (0x5d, Unmade::Synced),
    ] {
        let registration = Registration {
            flags,
            ..Registration::new()
        };
        assert_eq!(registration.made(), Err(refused), "{flags:#x}");
    }
}

#[test]
fn a_key_that_is_not_es256_on_p256_is_refused() {
    let rsa = [
        cbor::map(4),
        cbor::integer(1),
        cbor::integer(3),
        cbor::integer(3),
        cbor::integer(-257),
        cbor::integer(-1),
        cbor::bytes(&[1; 256]),
        cbor::integer(-2),
        cbor::bytes(&[1, 0, 1]),
    ]
    .concat();
    let short = [
        cbor::map(5),
        cbor::integer(1),
        cbor::integer(2),
        cbor::integer(3),
        cbor::integer(-7),
        cbor::integer(-1),
        cbor::integer(1),
        cbor::integer(-2),
        cbor::bytes(&[1; 31]),
        cbor::integer(-3),
        cbor::bytes(&[1; 32]),
    ]
    .concat();
    let typed_as_bytes = [cbor::map(1), cbor::integer(1), cbor::bytes(&[2])].concat();
    for key in [rsa, short, typed_as_bytes] {
        let registration = Registration {
            key: Some(key),
            ..Registration::new()
        };
        assert_eq!(registration.made(), Err(Unmade::NotEs256));
    }
}

#[test]
fn a_key_with_a_label_twice_or_one_that_is_no_integer_is_no_key() {
    let twice = [
        cbor::map(2),
        cbor::integer(1),
        cbor::integer(2),
        cbor::integer(1),
        cbor::integer(2),
    ]
    .concat();
    let unlabelled = [cbor::map(1), cbor::bytes(&[1]), cbor::integer(2)].concat();
    for key in [twice, unlabelled] {
        let registration = Registration {
            key: Some(key),
            ..Registration::new()
        };
        assert_eq!(registration.made(), Err(Unmade::Unverified));
    }
}

#[test]
fn a_statement_is_signed_under_es256_or_rs256_and_no_other_algorithm() {
    assert!(algorithm(cose::ES256).is_some());
    assert!(algorithm(cose::RS256).is_some());
    assert!(algorithm(-8).is_none());
}

#[test]
fn a_credential_longer_than_any_authenticator_writes_is_no_data() {
    let registration = Registration::new();
    let data = registration.data();
    let mut object = registration.object();
    let length = u16::try_from(at::LONGEST_CREDENTIAL.saturating_add(1)).unwrap_or_default();
    let data_at = object.len().saturating_sub(data.len());
    let field =
        data_at.saturating_add(at::CREDENTIAL_LENGTH)..data_at.saturating_add(at::CREDENTIAL);
    let Some(field) = object.get_mut(field) else {
        unreachable!("the data ends the object")
    };
    field.copy_from_slice(&length.to_be_bytes());
    let read = made(
        &object,
        &registration.client(),
        Asked {
            challenge: CHALLENGE,
            console: &console(),
        },
        Some(&registration.metadata(&["external"], None)),
        &[MODEL.to_owned()],
        now(),
    );
    assert_eq!(read, Err(Unmade::Unverified));
}

#[test]
fn a_model_untrusted_unlisted_or_unfit_is_refused_by_its_aaguid() {
    let registration = Registration::new();
    let named = || MODEL.to_owned();
    assert_eq!(
        registration.made_under(Some(&registration.metadata(&["external"], None)), &[]),
        Err(Unmade::Untrusted(named()))
    );
    assert_eq!(
        registration.made_under(None, &[MODEL]),
        Err(Unmade::NoMetadata)
    );
    let mut elsewhere = registration.metadata(&["external"], None);
    elsewhere.models.clear();
    assert_eq!(
        registration.made_under(Some(&elsewhere), &[MODEL]),
        Err(Unmade::Unlisted(named()))
    );
    assert_eq!(
        registration.made_under(Some(&registration.metadata(&["nfc"], None)), &[MODEL]),
        Err(Unmade::NoAttachment(named()))
    );
    assert_eq!(
        registration.made_under(
            Some(&registration.metadata(&["external"], Some("REVOKED"))),
            &[MODEL]
        ),
        Err(Unmade::Compromised(named()))
    );
}

#[test]
fn no_attestation_or_a_self_attestation_is_none() {
    for registration in [
        Registration {
            format: "none",
            ..Registration::new()
        },
        Registration {
            x5c: false,
            ..Registration::new()
        },
    ] {
        assert_eq!(registration.made(), Err(Unmade::NoAttestation));
    }
}

#[test]
fn an_attestation_that_does_not_verify_or_reach_the_models_roots_is_unverified() {
    let registration = Registration::new();
    let mut other_root = registration.metadata(&["external"], None);
    if let Some(model) = other_root.models.get_mut(MODEL) {
        model.roots = vec![Authority::root("Another Root").der];
    }
    assert_eq!(
        registration.made_under(Some(&other_root), &[MODEL]),
        Err(Unmade::Unverified)
    );
    for unverified in [
        Registration {
            format: "fido-u2f",
            ..Registration::new()
        },
        Registration {
            alg: -8,
            ..Registration::new()
        },
        Registration {
            aaguid_extension: Some([0; 16]),
            ..Registration::new()
        },
    ] {
        assert_eq!(unverified.made(), Err(Unmade::Unverified));
    }
    let mut tampered = registration.object();
    if let Some(last) = tampered.last_mut() {
        *last ^= 1;
    }
    let read = made(
        &tampered,
        &registration.client(),
        Asked {
            challenge: CHALLENGE,
            console: &console(),
        },
        Some(&registration.metadata(&["external"], None)),
        &[MODEL.to_owned()],
        now(),
    );
    assert_eq!(read, Err(Unmade::Unverified));
}

#[test]
fn authenticator_data_with_anything_unannounced_after_the_key_is_no_data() {
    let trailing = Registration {
        after_the_key: vec![0xa0],
        ..Registration::new()
    };
    assert_eq!(trailing.made(), Err(Unmade::Unverified));
    let announced = Registration {
        after_the_key: vec![0xa0],
        flags: 0xc5,
        ..Registration::new()
    };
    assert!(announced.made().is_ok());
}

#[test]
fn an_attestation_object_with_a_field_twice_or_unknown_is_no_object() {
    let registration = Registration::new();
    let object = registration.object();
    let console = console();
    let asked = Asked {
        challenge: CHALLENGE,
        console: &console,
    };
    let unknown = [cbor::map(1), cbor::text("other"), cbor::text("x")].concat();
    let unknown_statement = [
        cbor::map(3),
        cbor::text("fmt"),
        cbor::text("packed"),
        cbor::text("attStmt"),
        cbor::map(1),
        cbor::text("other"),
        cbor::text("x"),
        cbor::text("authData"),
        cbor::bytes(&registration.data()),
    ]
    .concat();
    let twice = [
        cbor::map(2),
        cbor::text("fmt"),
        cbor::text("packed"),
        cbor::text("fmt"),
        cbor::text("packed"),
    ]
    .concat();
    let after = [object.as_slice(), &[0]].concat();
    for broken in [unknown, unknown_statement, twice, after] {
        assert_eq!(
            made(&broken, &registration.client(), asked, None, &[], now()),
            Err(Unmade::Unverified)
        );
    }
}

#[test]
fn the_challenge_client_data_answers_is_read_from_it() {
    let registration = Registration::new();
    assert_eq!(
        challenge_of(&registration.client()).as_deref(),
        Some(CHALLENGE)
    );
    assert_eq!(challenge_of(b"{}"), None);
}
