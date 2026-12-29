//! What the household view says where the media server signs people in itself.

use lemonfiber_core::model::SignsInItself;

use super::*;

/// Where the media server signs the household in itself, the operator reads that and the
/// address people open, where this machine has one.
#[test]
fn a_server_that_signs_people_in_itself_is_said_with_its_address() {
    let said = "People sign in there with an account of its own.";
    let told = |address: Option<&str>| {
        let report = HouseholdReport {
            signs_in_itself: Some(SignsInItself {
                said: said.to_owned(),
                address: address.map(str::to_owned),
            }),
            available: true,
            ..HouseholdReport::default()
        };
        household(&report).text()
    };
    let address = "http://192.168.1.20:4533";
    let addressed = told(Some(address));
    assert!(
        addressed.contains(&format!("  {said}\n  {address}")),
        "{addressed}"
    );
    let bare = told(None);
    assert!(bare.contains(said) && !bare.contains("http"), "{bare}");
}
