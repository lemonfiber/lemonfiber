use super::seconds;
use crate::host::{HOST_OS, HostOs};

#[test]
fn linux_says_how_long_it_has_been_awake_and_no_other_system_does() {
    assert_eq!(seconds().is_some(), HOST_OS == HostOs::Linux);
}
