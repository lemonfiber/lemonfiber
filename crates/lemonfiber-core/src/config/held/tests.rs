use std::io::ErrorKind;
use std::time::Duration;

use lemonfiber_fixtures::scratch::Scratch;

use super::{beside, Hold};

#[test]
fn a_hold_nobody_lets_go_of_is_waited_for_no_longer_than_its_time() {
    let scratch = Scratch::new("hold-kept");
    let path = scratch.path().join("record.json");
    let first = Hold::taken(&path);
    assert!(first.is_ok(), "{first:?}");
    let (sender, receiver) = std::sync::mpsc::channel();
    let waited = path.clone();
    std::thread::spawn(move || {
        sender.send(Hold::taken_within(&waited, Duration::from_secs(1)).map(|_| ()))
    });
    let came = receiver.recv_timeout(Duration::from_secs(20));
    let at = beside(&path).display().to_string();
    assert!(
        matches!(&came, Ok(Err(why)) if why.kind() == ErrorKind::TimedOut
            && why.to_string().contains(&at)
            && why.to_string().contains("after 1s")),
        "{came:?}"
    );
    drop(first);
    let free = Hold::taken_within(&path, Duration::ZERO);
    assert!(free.is_ok(), "{free:?}");
}
