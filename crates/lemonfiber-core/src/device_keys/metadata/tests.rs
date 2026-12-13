use std::time::{Duration, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde_json::{json, Value};

use super::{algorithm, dated, read, Model, Unfit, Unread, COMPROMISED, ROOT, SIGNER};
use crate::device_keys::service::{entry, now, payload, Service, Serving as _};
use crate::device_keys::Backing;
use crate::instant::Instant;

fn model(hints: &[&str], status: Option<&str>) -> Model {
    Model {
        roots: Vec::new(),
        attachment: hints.iter().map(|hint| (*hint).to_owned()).collect(),
        status: status.map(str::to_owned),
    }
}

#[test]
fn a_file_the_service_signed_reads_every_model_by_its_aaguid() {
    let Some(service) = Service::the_service() else {
        unreachable!("a test service is made")
    };
    let file = service.signed(
        &payload(
            307,
            &[
                entry(
                    "0B4F3699-4016-4FA5-8E32-9948E0DCE59C",
                    &["internal"],
                    "FIDO_CERTIFIED_L1",
                ),
                entry(
                    "ee882879-721c-4913-9775-3dfcce97072a",
                    &["external", "wired"],
                    "FIDO_CERTIFIED",
                ),
                json!({"aaid": "4e4e#4005", "statusReports": []}),
            ],
        ),
        "ES256",
    );

    let read = service.read(&format!("{file}\n"));

    let Ok(read) = read else {
        unreachable!("the file reads: {read:?}")
    };
    assert_eq!(read.serial, 307);
    assert_eq!(
        Some(read.next_update),
        Instant::from_service_text("2027-01-01T00:00:00Z")
    );
    let keys: Vec<&str> = read.models.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "0b4f3699-4016-4fa5-8e32-9948e0dce59c",
            "ee882879-721c-4913-9775-3dfcce97072a"
        ]
    );
    let Some(platform) = read.models.get("0b4f3699-4016-4fa5-8e32-9948e0dce59c") else {
        unreachable!("the platform model is read")
    };
    assert_eq!(platform.roots, vec![b"a root".to_vec()]);
    assert_eq!(platform.status.as_deref(), Some("FIDO_CERTIFIED_L1"));
    assert_eq!(platform.backing(), Ok(Backing::Platform));
}

#[test]
fn backing_is_the_one_place_the_hint_names_and_a_compromised_model_has_none() {
    assert_eq!(model(&["internal"], None).backing(), Ok(Backing::Platform));
    assert_eq!(
        model(&["external", "nfc"], Some("FIDO_CERTIFIED_L2")).backing(),
        Ok(Backing::SecurityKey)
    );
    assert_eq!(
        model(&["internal", "external"], None).backing(),
        Err(Unfit::NoAttachment)
    );
    assert_eq!(model(&["nfc"], None).backing(), Err(Unfit::NoAttachment));
    for status in COMPROMISED {
        assert_eq!(
            model(&["external"], Some(status)).backing(),
            Err(Unfit::Compromised)
        );
    }
}

#[test]
fn the_latest_status_is_the_last_days_and_a_compromise_that_day_wins() {
    let Some(service) = Service::the_service() else {
        unreachable!("a test service is made")
    };
    let reported = |reports: Value| {
        let mut said = entry("aaaaaaaa-0000-0000-0000-000000000000", &["external"], "x");
        if let Some(slot) = said.pointer_mut("/statusReports") {
            *slot = reports;
        }
        let file = service.signed(&payload(1, &[said]), "ES256");
        service
            .read(&file)
            .ok()
            .and_then(|read| read.models.into_values().next())
            .and_then(|model| model.status)
    };

    assert_eq!(
        reported(json!([
            {"status": "FIDO_CERTIFIED_L1", "effectiveDate": "2026-02-01"},
            {"status": "USER_VERIFICATION_BYPASS", "effectiveDate": "2026-02-01"},
        ])),
        Some("USER_VERIFICATION_BYPASS".to_owned())
    );
    assert_eq!(
        reported(json!([
            {"status": "REVOKED", "effectiveDate": "2025-01-01"},
            {"status": "UPDATE_AVAILABLE", "effectiveDate": "2026-02-01"},
        ])),
        Some("UPDATE_AVAILABLE".to_owned())
    );
    assert_eq!(reported(json!([])), None);
}

#[test]
fn a_chain_carrying_an_issue_of_the_root_ends_at_the_root() {
    let Some(mut service) = Service::the_service() else {
        unreachable!("a test service is made")
    };
    service.chain.push(service.root.clone());
    let file = service.signed(&payload(2, &[]), "ES256");
    assert_eq!(service.read(&file).map(|read| read.serial), Ok(2));
}

#[test]
fn a_file_signed_under_any_other_name_is_not_the_services() {
    let Some(service) = Service::signing_as("example.org", 2039) else {
        unreachable!("a test service is made")
    };
    let file = service.signed(&payload(3, &[]), "ES256");
    assert_eq!(service.read(&file), Err(Unread::NotTheService));
}

#[test]
fn a_file_signed_by_a_certificate_past_its_dates_is_dated() {
    let Some(service) = Service::signing_as(SIGNER, 2025) else {
        unreachable!("a test service is made")
    };
    let file = service.signed(&payload(4, &[]), "ES256");
    assert_eq!(service.read(&file), Err(Unread::Dated));
    assert!(dated(&[], UNIX_EPOCH - Duration::from_secs(1)));
}

#[test]
fn a_file_whose_signature_or_chain_does_not_verify_is_unverified() {
    let Some(service) = Service::the_service() else {
        unreachable!("a test service is made")
    };
    let Some(other) = Service::the_service() else {
        unreachable!("a second test service is made")
    };
    let file = service.signed(&payload(5, &[]), "ES256");
    let (signed, _) = file.rsplit_once('.').unwrap_or_default();
    let (header, _) = signed.split_once('.').unwrap_or_default();
    let swapped = URL_SAFE_NO_PAD.encode(payload(6, &[]).to_string());
    let (_, signature) = file.rsplit_once('.').unwrap_or_default();

    assert_eq!(
        service.read(&format!("{header}.{swapped}.{signature}")),
        Err(Unread::Unverified)
    );
    assert_eq!(other.read(&file), Err(Unread::Unverified));
    assert_eq!(
        service.read(&service.signed(&payload(5, &[]), "none")),
        Err(Unread::Unverified)
    );
    assert!(algorithm("RS256").is_some());
    let mut short = Service::the_service();
    if let Some(short) = short.as_mut() {
        short.chain.truncate(1);
    }
    let short = short.map(|short| short.read(&short.signed(&payload(5, &[]), "ES256")));
    assert_eq!(short, Some(Err(Unread::Unverified)));
}

#[test]
fn what_is_no_signed_metadata_file_is_not_metadata() {
    let Some(service) = Service::the_service() else {
        unreachable!("a test service is made")
    };
    let file = service.signed(&payload(7, &[]), "ES256");
    let (header, rest) = file.split_once('.').unwrap_or_default();
    let (_, signature) = rest.split_once('.').unwrap_or_default();
    let garbage = service.signed(&json!("not a payload"), "ES256");
    let mut undated = payload(7, &[]);
    if let Some(slot) = undated.pointer_mut("/nextUpdate") {
        *slot = json!("soon");
    }
    let mut no_chain = json!({"alg": "ES256", "x5c": ["not base64!"]}).to_string();
    no_chain = URL_SAFE_NO_PAD.encode(no_chain);

    for (said, refused) in [
        ("nonsense".to_owned(), Unread::NotMetadata),
        (format!("{header}.{rest}.more"), Unread::NotMetadata),
        (format!("!!.{rest}"), Unread::NotMetadata),
        (format!("{no_chain}.{rest}"), Unread::NotMetadata),
        (format!("{header}.e30.{signature}!"), Unread::NotMetadata),
        (garbage, Unread::NotMetadata),
        (service.signed(&undated, "ES256"), Unread::NotMetadata),
    ] {
        assert_eq!(service.read(&said), Err(refused), "{said}");
    }
    let empty = URL_SAFE_NO_PAD.encode(json!({"alg": "ES256", "x5c": []}).to_string());
    assert_eq!(
        service.read(&format!("{empty}.{rest}")),
        Err(Unread::Unverified)
    );
}

#[test]
fn the_build_reads_against_globalsign_root_r46_alone() {
    let Ok((_, root)) = <x509_parser::prelude::X509Certificate<'_> as x509_parser::prelude::FromDer<'_, _>>::from_der(ROOT) else {
        unreachable!("the shipped root reads")
    };
    assert_eq!(
        root.subject().to_string(),
        "C=BE, O=GlobalSign nv-sa, CN=GlobalSign Root R46"
    );
    assert_eq!(
        ring::digest::digest(&ring::digest::SHA256, ROOT)
            .as_ref()
            .iter()
            .fold(String::new(), |hex, byte| hex + &format!("{byte:02x}")),
        "4fa3126d8d3a11d1c4855a4f807cbad6cf919d3a5a88b03bea2c6372d93c40c9"
    );
    let Some(service) = Service::the_service() else {
        unreachable!("a test service is made")
    };
    let file = service.signed(&payload(8, &[]), "ES256");
    assert_eq!(read(&file, now()), Err(Unread::Unverified));
}

#[test]
fn a_model_is_told_without_its_roots() {
    let mut told = model(&["external"], Some("FIDO_CERTIFIED"));
    told.roots = vec![b"secret-looking root bytes".to_vec()];
    let said = format!("{told:?}");
    assert!(
        said.contains("roots: 1") && !said.contains("secret"),
        "{said}"
    );
}
