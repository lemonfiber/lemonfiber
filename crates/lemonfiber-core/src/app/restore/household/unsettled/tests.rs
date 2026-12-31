use super::{Unrighted, Unsettled};

#[test]
fn what_stopped_it_before_anybody_was_asked_about_is_said_as_it_is() {
    let why = || "nowhere is configured to run it".to_owned();
    for one in [
        Unsettled::from(why()),
        Unsettled::from(Unrighted::Shut(why())),
    ] {
        assert!(matches!(one, Unsettled::Somebody(said) if said == why()));
    }
}
