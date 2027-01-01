use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::json;

use super::Kept;
use crate::device_keys::Held;
use crate::instant::Instant;

/// A file as the service writes one, numbered `no`, its signature left as it is: the
/// file kept is read without verifying it again.
fn file(no: u64) -> String {
    let payload = json!({
        "no": no,
        "nextUpdate": "2027-01-01",
        "entries": [{
            "aaguid": "EE882879-721C-4913-9775-3DFCCE97072A",
            "metadataStatement": {
                "attachmentHint": ["external"],
                "attestationRootCertificates": []
            },
            "statusReports": [{"status": "FIDO_CERTIFIED", "effectiveDate": "2026-01-01"}]
        }]
    });
    format!(
        "eyJhbGciOiJSUzI1NiJ9.{}.c2lnbmVk",
        URL_SAFE_NO_PAD.encode(payload.to_string())
    )
}

fn held(serial: u64) -> Held {
    Held {
        serial,
        next_update: Instant::from_seconds(1_798_761_600),
        imported: Instant::from_seconds(1_790_000_000),
    }
}

#[test]
fn the_file_kept_reads_as_the_metadata_it_was_imported_as() {
    let kept = Kept {
        file: file(7),
        held: Some(held(7)),
    };
    let metadata = kept.metadata();
    assert_eq!(metadata.as_ref().map(|metadata| metadata.serial), Some(7));
    assert!(metadata.is_some_and(|metadata| {
        metadata
            .models
            .contains_key("ee882879-721c-4913-9775-3dfcce97072a")
    }));
}

#[test]
fn nothing_kept_a_file_changed_since_or_no_file_at_all_reads_as_none() {
    assert!(Kept::default().metadata().is_none());
    let changed = Kept {
        file: file(8),
        held: Some(held(7)),
    };
    assert!(changed.metadata().is_none());
    let unreadable = Kept {
        file: "not.a.file".to_owned(),
        held: Some(held(7)),
    };
    assert!(unreadable.metadata().is_none());
    let empty = Kept {
        file: String::new(),
        held: Some(held(7)),
    };
    assert!(empty.metadata().is_none());
}

#[test]
fn what_is_kept_is_told_without_the_file() {
    let kept = Kept {
        file: file(7),
        held: Some(held(7)),
    };
    let told = format!("{kept:?}");
    assert!(told.contains("serial: 7"), "{told}");
    assert!(!told.contains("eyJ"), "{told}");
}
