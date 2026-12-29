//! Signing: the keys an operator names for a source they name.

use super::*;

/// The PEM a P-256 key's public half is held as, and a signature it made over `over`.
fn signing_key(over: &str) -> Option<(String, Vec<u8>)> {
    use base64::Engine as _;
    use ring::rand::SystemRandom;
    use ring::signature::{EcdsaKeyPair, KeyPair as _, ECDSA_P256_SHA256_ASN1_SIGNING};
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng).ok()?;
    let pair =
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng).ok()?;
    let signature = pair.sign(&rng, over.as_bytes()).ok()?.as_ref().to_vec();
    let mut der = crate::plugin::P256_SPKI_PREFIX.to_vec();
    der.extend_from_slice(pair.public_key().as_ref());
    let body = base64::engine::general_purpose::STANDARD.encode(&der);
    Some((
        format!("-----BEGIN PUBLIC KEY-----\n{body}\n-----END PUBLIC KEY-----\n"),
        signature,
    ))
}

/// What installing `MANIFEST` from a directory came to, with `named` as the keys the
/// operator names and the registry offering one signature `signer` made over its image.
async fn installed_with(
    named: &str,
    signer_signs: bool,
) -> Result<Installs, Box<crate::error::Problem>> {
    let payload = r#"{"critical":{"identity":{"docker-reference":"example.invalid/komga"},"image":{"docker-manifest-digest":"sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"},"type":"cosign container image signature"},"optional":null}"#
        .to_owned();
    let (pem, signature) = signing_key(&payload).unwrap_or_default();
    let (_, other) = signing_key(&payload).unwrap_or_default();
    let mut ctx = ctx(named);
    ctx.seams.registry = lemonfiber_fixtures::registered::Registered::offering(Ok(vec![
        lemonfiber_ports::registry::Offered {
            payload,
            signature: if signer_signs { signature } else { other },
            certified: None,
        },
    ]));
    let plugin = source(named, MANIFEST);
    answered(
        &ctx,
        Asked::Install {
            signers: vec![crate::plugin::Signer::Pem { pem }],
            source: crate::plugin::Source::Path(plugin.to_path_buf()),
            consent: crate::app::plugins::Consent::default(),
        },
    )
    .await
}

/// A key the operator names for a source they name is checked: an image its key signed
/// is recorded as signed by it.
#[tokio::test]
async fn an_image_signed_by_a_key_the_operator_names_is_recorded_as_signed() {
    let installed = installed_with("install-operator-key", true).await;

    let held: Option<Vec<&str>> = installed.as_ref().ok().and_then(|installs| {
        installs.install.as_ref().map(|install| {
            install
                .would
                .images
                .iter()
                .map(|one| one.held.as_str())
                .collect()
        })
    });
    assert_eq!(held, Some(vec!["signed"]), "{installed:?}");
}

/// A signature the operator's key did not make refuses the install from their source.
#[tokio::test]
async fn an_image_signed_by_another_key_than_the_operator_names_refuses_the_install() {
    let (code, said) = refused(installed_with("install-operator-other-key", false).await);

    assert_eq!(
        (code.as_str(), said.as_str()),
        (
            "PLUGIN-54",
            "Nothing was installed and nothing was written."
        )
    );
}

/// An image installed unproven, whether its registry offers no signature, cannot be
/// reached, or offers one with no key named, is read back from the record as unproven
/// with why, and never as signed.
#[tokio::test]
async fn an_unproven_image_is_read_back_from_the_record_as_unproven() {
    let image = lemonfiber_ports::registry::Image {
        repository: "example.invalid/komga".to_owned(),
        digest: "sha256:4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945"
            .to_owned(),
    };
    let (pem, _) = signing_key("over nothing").unwrap_or_default();
    let offered = lemonfiber_ports::registry::Offered {
        payload: String::new(),
        signature: Vec::new(),
        certified: None,
    };
    let cases = [
        (
            "read-back-unsigned",
            Ok(Vec::new()),
            true,
            "offers no signature",
        ),
        (
            "read-back-unreachable",
            Err(lemonfiber_ports::registry::Unanswerable::about(
                &image,
                "connection refused",
            )),
            true,
            "connection refused",
        ),
        ("read-back-no-key", Ok(vec![offered]), false, "holds no key"),
    ];
    for (named, answer, keyed, why) in cases {
        let mut ctx = ctx(named);
        ctx.seams.registry = lemonfiber_fixtures::registered::Registered::offering(answer);
        let plugin = source(named, MANIFEST);
        let signers = if keyed {
            vec![crate::plugin::Signer::Pem { pem: pem.clone() }]
        } else {
            Vec::new()
        };
        let installed = answered(
            &ctx,
            Asked::Install {
                signers,
                source: crate::plugin::Source::Path(plugin.to_path_buf()),
                consent: crate::app::plugins::Consent::default(),
            },
        )
        .await;
        assert!(installed.is_ok(), "{named}: {installed:?}");

        let read = plugins(&ctx, &Asked::Recorded).await;
        let images: Vec<(String, &str, bool)> = read
            .as_ref()
            .map(|installs| {
                installs
                    .installed
                    .iter()
                    .flat_map(|one| &one.images)
                    .map(|one| {
                        (
                            one.service.clone(),
                            one.held.as_str(),
                            one.held.why().contains(why),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(
            images,
            vec![("komga".to_owned(), "unproven", true)],
            "{named}: {read:?}"
        );
    }
}
