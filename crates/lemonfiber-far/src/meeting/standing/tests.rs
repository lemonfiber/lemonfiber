use std::sync::Arc;

use super::{Live, Standing};

fn live(key: &str, run: &str) -> Live {
    Live {
        key: key.to_owned(),
        run: run.to_owned(),
    }
}

#[test]
fn a_program_is_spoken_with_for_as_long_as_a_connection_of_it_waits() {
    let standing = Arc::new(Standing::default());
    let (first, second) = (live("a", "1"), live("a", "2"));
    let hold = |live: &Live| {
        let mut waiting = standing.still();
        standing.hold(live.clone(), &mut waiting)
    };
    let taken = |live: &Live| {
        let waiting = *standing.still();
        standing.taken(live, waiting)
    };
    assert!(!taken(&first));
    let both = [hold(&first), hold(&first)];
    assert!(taken(&second) && !taken(&first) && !taken(&live("b", "2")));

    drop(both);
    assert!(!taken(&second));
    let late = hold(&first);
    let _next = hold(&second);
    drop(late);
    assert!(standing.is(&second) && taken(&first));
}

#[test]
fn nobody_is_spoken_with_once_another_key_is_the_one_known() {
    let standing = Arc::new(Standing::default());
    standing.only(None);
    let first = live("a", "1");
    let held = standing.hold(first.clone(), &mut standing.still());
    standing.only(Some("a"));
    assert!(standing.is(&first));
    standing.only(Some("b"));
    assert!(!standing.is(&held.live));
}
