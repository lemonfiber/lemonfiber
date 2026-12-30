use rustix::process::{getpid, kill_process, Signal};

use super::{Ending, Listening};

#[tokio::test]
async fn each_signal_that_tells_this_process_to_end_is_heard() {
    let mut listening = Listening::begun(true);
    for (sent, number, code) in [
        (Signal::INT, libc::SIGINT, 130),
        (Signal::TERM, libc::SIGTERM, 143),
        (Signal::HUP, libc::SIGHUP, 129),
    ] {
        assert!(kill_process(getpid(), sent).is_ok());
        let told = listening.told().await;
        assert_eq!(told, Ending(number));
        assert_eq!(told.code(), code);
    }
}

#[test]
fn a_signal_that_ends_no_process_ends_none() {
    Ending(libc::SIGWINCH).take();
}
