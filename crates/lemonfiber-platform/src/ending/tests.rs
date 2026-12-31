use rustix::process::{getpid, kill_process, Signal};

use super::unix::ignored;
use super::{told, Ending, Listening};

/// Held by each test that sends this process a signal, which every listener in it hears.
static SENDS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn each_signal_that_tells_this_process_to_end_is_heard() {
    let _alone = SENDS.lock().await;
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

#[test]
fn a_terminal_that_goes_away_insists_on_nothing_by_saying_so_again() {
    assert!(Ending(libc::SIGINT).insists());
    assert!(Ending(libc::SIGTERM).insists());
    assert!(!Ending(libc::SIGHUP).insists());
}

/// Whether `listening` hears the signal `sent` to this process.
async fn hears(listening: &mut Listening, sent: Signal) -> bool {
    assert!(kill_process(getpid(), sent).is_ok());
    let soon = std::time::Duration::from_millis(300);
    tokio::time::timeout(soon, listening.told()).await.is_ok()
}

#[tokio::test]
async fn what_this_process_was_started_to_ignore_is_not_listened_for() {
    let _alone = SENDS.lock().await;
    let _handled = Listening::but(None, true);
    let hangup = Some(1 << (libc::SIGHUP - 1));
    let mut outlives = Listening::but(hangup, true);
    assert!(!hears(&mut outlives, Signal::HUP).await);
    assert!(hears(&mut outlives, Signal::TERM).await);
    assert!(told());
    let mut nothing_ignored = Listening::but(Some(0), false);
    assert!(hears(&mut nothing_ignored, Signal::HUP).await);
    let mut unsaid = Listening::but(None, false);
    assert!(!hears(&mut unsaid, Signal::HUP).await);
}

#[test]
fn what_is_ignored_is_read_as_linux_says_it() {
    let status = "Name:\tlemonfiber\nSigBlk:\t0000000000000000\nSigIgn:\t0000000000001001\n";
    assert_eq!(ignored(status), Some(0x1001));
    assert_eq!(ignored("SigIgn:\tnothing\n"), None);
    assert_eq!(ignored(""), None);
}
