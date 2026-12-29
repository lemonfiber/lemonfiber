use super::signed_in_as;
use crate::screening::a_device;

const DEVICE: &str = "a-phone-0123";

#[test]
fn a_derived_device_id_is_a_device_id_and_differs_for_every_member_device_and_stream() {
    let derived = signed_in_as(&["a7f3", DEVICE]);
    assert!(a_device(&derived));
    assert_eq!(derived, signed_in_as(&["a7f3", DEVICE]));
    assert_ne!(derived, signed_in_as(&["b8e4", DEVICE]));
    assert_ne!(derived, signed_in_as(&["a7f3", "a-phone-0124"]));
    assert_ne!(derived, signed_in_as(&["a7f3", DEVICE, "ls1"]));
    assert_ne!(signed_in_as(&["ab", "c"]), signed_in_as(&["a", "bc"]));
}
