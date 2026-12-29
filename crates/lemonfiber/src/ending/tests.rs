use std::process::ExitCode;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use super::ended;

/// Longer than any wait here, and shorter than for ever.
const LONG: Duration = Duration::from_secs(60);

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap_or_else(|why| unreachable!("a runtime starts: {why}"))
}

/// A read that never answers holds the end of a run up no longer than it is given, and does
/// not change what the run answered.
#[test]
fn a_read_that_never_answers_does_not_keep_a_run_from_ending() {
    let (drive, reading) = channel::<()>();
    let (started, reads) = channel::<()>();
    let began = Instant::now();

    let run = async move {
        drop(tokio::task::spawn_blocking(move || {
            let _ = started.send(());
            let _ = reading.recv();
        }));
        assert!(reads.recv_timeout(LONG).is_ok());
        ExitCode::from(7)
    };
    let code = ended(runtime(), run, Duration::from_millis(50));

    assert_eq!(
        crate::exit::shown(code),
        crate::exit::shown(ExitCode::from(7))
    );
    assert!(began.elapsed() < LONG);
    drop(drive);
}

/// What does end is waited for: nothing is let go of while there is time left.
#[test]
fn what_ends_in_time_is_waited_for() {
    let (done, ends) = channel::<()>();
    let run = async move {
        drop(tokio::task::spawn_blocking(move || {
            std::thread::sleep(Duration::from_millis(100));
            let _ = done.send(());
        }));
        ExitCode::SUCCESS
    };

    let _ = ended(runtime(), run, LONG);

    assert!(ends.try_recv().is_ok());
}
