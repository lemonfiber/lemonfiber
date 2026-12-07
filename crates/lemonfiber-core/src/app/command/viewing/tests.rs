use super::{PlayFrom, Shown, Viewing};
use crate::model::WITHHELD;

/// A device is shown as it is named, and a pass is never shown at all.
#[test]
fn a_device_is_debugged_by_name_and_a_pass_is_withheld() {
    assert_eq!(
        format!("{:?}", PlayFrom::Device("a-phone-0123".to_owned())),
        "Device(\"a-phone-0123\")"
    );
    let debugged = format!("{:?}", PlayFrom::Pass("a-sealed-pass".to_owned()));
    assert!(!debugged.contains("a-sealed-pass"), "{debugged}");
    assert!(debugged.contains(WITHHELD), "{debugged}");
}

/// The code a device shows is never in what is debugged, nor is any request carrying it.
#[test]
fn a_code_a_device_shows_is_withheld() {
    let approving = Viewing::ApproveDevice {
        member: "ada".to_owned(),
        code: Shown("482913".to_owned()),
    };
    let debugged = format!("{approving:?}");
    assert!(!debugged.contains("482913"), "{debugged}");
    assert!(debugged.contains(WITHHELD), "{debugged}");
    assert!(debugged.contains("ada"), "{debugged}");
}
