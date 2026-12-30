use std::process::Command as Plain;
use std::time::Duration;

use super::Held;

/// Said to this test's own program where it is to start one and end without a word.
const DIES: &str = "LEMONFIBER_TEST_DIES";

/// Whether a process has the number `pid`.
fn alive(pid: &str) -> bool {
    let asked = Plain::new("tasklist")
        .args(["/NH", "/FI", &format!("PID eq {pid}")])
        .output();
    asked.is_ok_and(|said| String::from_utf8_lossy(&said.stdout).contains(pid))
}

#[tokio::test]
async fn a_program_ends_where_the_process_that_started_it_ends_without_a_word() {
    if std::env::var_os(DIES).is_some() {
        let mut command = tokio::process::Command::new("ping");
        command
            .args(["-n", "300", "127.0.0.1"])
            .stdout(std::process::Stdio::null());
        let pid = Held::start(command).ok().and_then(|held| {
            let pid = held.id();
            std::mem::forget(held);
            pid
        });
        println!("started {}", pid.unwrap_or_default());
        std::process::exit(0);
    }
    let Ok(this) = std::env::current_exe() else {
        unreachable!("a test runs from a file")
    };
    let name = "together::windows::tests::a_program_ends_where_the_process_that_started_it_ends_without_a_word";
    let said = Plain::new(this)
        .args([name, "--exact", "--nocapture"])
        .env(DIES, "1")
        .output();
    let said = said.map(|said| String::from_utf8_lossy(&said.stdout).into_owned());
    let said = said.unwrap_or_default();
    let pid = said
        .split_once("started ")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .unwrap_or_default();
    assert!(pid.parse::<u32>().is_ok_and(|pid| pid > 0), "{said}");
    let gone = (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        !alive(pid)
    });
    assert!(gone, "{pid} still runs");
}
