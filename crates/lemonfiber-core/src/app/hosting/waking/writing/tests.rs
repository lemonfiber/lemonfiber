use std::sync::mpsc::channel;
use std::time::Duration;

use super::Writing;

/// Work on a drive that does not answer is left behind and holds up nothing, and no other is
/// begun until it is done.
#[tokio::test]
async fn work_that_does_not_end_is_gone_on_from_and_not_piled_up() {
    let (answers, drive) = channel::<()>();
    let (done, ended) = channel::<()>();
    let mut writing = Writing::default();

    let stuck = move || {
        let _ = drive.recv();
        let _ = done.send(());
    };
    assert!(
        writing
            .begun(Duration::from_millis(10), Box::new(stuck))
            .await
    );
    assert!(
        !writing
            .begun(Duration::from_secs(60), Box::new(|| ()))
            .await
    );

    assert!(answers.send(()).is_ok());
    assert!(ended.recv_timeout(Duration::from_secs(60)).is_ok());
    while !writing
        .begun(Duration::from_secs(60), Box::new(|| ()))
        .await
    {
        tokio::task::yield_now().await;
    }
    assert!(
        writing
            .begun(Duration::from_secs(60), Box::new(|| ()))
            .await
    );
}
