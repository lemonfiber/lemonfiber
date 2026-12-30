use tokio::process::Command;

use super::{told, Held, Told};

/// A program that goes on for minutes.
fn waiting() -> Command {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("ping");
        command.args(["-n", "300", "127.0.0.1"]);
        command
    } else {
        let mut command = Command::new("sleep");
        command.arg("300");
        command
    };
    command.stdout(std::process::Stdio::null());
    command
}

#[tokio::test]
async fn a_program_told_to_end_ends_and_one_that_is_not_the_same_is_not_told() {
    let held = Held::start(waiting());
    assert!(held.is_ok(), "{held:?}");
    let Ok(mut held) = held else { return };
    let pid = held.id().unwrap_or_default();
    let moment = std::time::Duration::from_millis(300);

    told(pid, Told::Still, &|| false);
    told(pid, Told::End, &|| false);
    assert!(tokio::time::timeout(moment, held.wait()).await.is_err());

    told(pid, Told::Still, &|| true);
    told(pid, Told::End, &|| true);
    let whole = (0..100).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        held.ended()
    });
    assert_eq!(whole, Held::WHOLE);
    let ended = tokio::time::timeout(moment * 10, held.wait()).await;
    assert!(ended.is_ok_and(|ended| ended.is_ok_and(|status| !status.success())));
}
