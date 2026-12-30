use std::time::Duration;

use rustix::io::Errno;

use super::*;

#[tokio::test]
async fn a_process_no_handle_is_given_on_is_told_by_its_number_and_one_that_is_gone_is_not() {
    let mut command = Command::new("sleep");
    command.arg("300");
    let held = Held::start(command);
    assert!(held.is_ok(), "{held:?}");
    let Ok(mut held) = held else { return };
    let number = held.id().and_then(|pid| i32::try_from(pid).ok());
    let pid = number.and_then(Pid::from_raw);
    assert!(pid.is_some());
    let Some(pid) = pid else { return };
    let moment = Duration::from_millis(300);

    through(Err(Errno::SRCH), (pid, Signal::KILL), &|| true);
    through(Err(Errno::NOSYS), (pid, Signal::KILL), &|| false);
    assert!(tokio::time::timeout(moment, held.wait()).await.is_err());

    through(Err(Errno::NOSYS), (pid, Signal::KILL), &|| true);
    let ended = tokio::time::timeout(moment * 10, held.wait()).await;
    assert!(ended.is_ok_and(|ended| ended.is_ok_and(|status| !status.success())));
}
