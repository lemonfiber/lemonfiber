use std::collections::BTreeMap;

use super::networked;
use crate::topology::Placed;

#[test]
fn a_kernel_setting_is_never_written_into_another_containers_network() {
    let kernel = &crate::line::KERNEL;
    let on = Placed::On(BTreeMap::from([("media".to_owned(), None)]));

    assert_eq!(networked(kernel, &on), BTreeMap::from(crate::line::KERNEL));
    for placed in [Placed::Inside("tunnel".to_owned()), Placed::Nowhere] {
        assert!(networked(kernel, &placed).is_empty(), "{placed:?}");
    }
}
