//! The engine reached over a script standing in for `ssh`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::docker::{Failure, Origin, Target};

use super::super::{argv, connected};
use super::{destination, media, nas};
use crate::docker::failed;

const READ_REQUEST: &str = r#"while IFS= read -r line; do
  [ "$line" = "$(printf '\r')" ] && break
done
"#;

const ANSWER_PING: &str = r"printf 'HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: 2\r\n\r\nOK'
";

fn answering(then: &str) -> String {
    format!("{READ_REQUEST}{ANSWER_PING}{then}")
}

struct Fake {
    dir: Scratch,
    program: PathBuf,
}

impl Fake {
    fn planted(label: &str, body: &str) -> Self {
        let dir = Scratch::new(&format!("ssh-{label}"));
        let program = dir.join("ssh");
        let script = format!(
            "#!/bin/sh\necho $$ > '{pid}'\nfor argument in \"$@\"; do printf '%s\\n' \"$argument\"; done > '{argv}'\n{body}",
            pid = dir.join("pid").display(),
            argv = dir.join("argv").display(),
        );
        assert!(std::fs::write(&program, script).is_ok());
        executable(&program);
        Self { dir, program }
    }

    fn program(&self) -> String {
        self.program.display().to_string()
    }

    fn argv(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("argv"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn pid(&self) -> String {
        std::fs::read_to_string(self.dir.join("pid"))
            .unwrap_or_default()
            .trim()
            .to_owned()
    }

    async fn reaped(&self) -> bool {
        let pid = self.pid();
        assert!(!pid.is_empty(), "the fake never ran");
        for _ in 0..50 {
            let listed = tokio::process::Command::new("ps")
                .args(["-o", "stat=", "-p", &pid])
                .output()
                .await
                .map(|listed| String::from_utf8_lossy(&listed.stdout).trim().to_owned());
            if matches!(listed.as_deref(), Ok("")) {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        false
    }
}

fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    assert!(std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).is_ok());
}

#[tokio::test]
async fn a_request_is_answered_over_the_bridged_program() {
    let fake = Fake::planted("answers", &answering(""));
    let docker = connected(&fake.program(), &media(), 30);

    let answered = match docker {
        Ok(docker) => docker.ping().await.map_err(|error| error.to_string()),
        Err(error) => Err(error.to_string()),
    };

    assert_eq!(answered.as_deref(), Ok("OK"));
    let mut expected = argv("", &media());
    expected.remove(0);
    assert_eq!(fake.argv(), expected);
    assert!(
        fake.reaped().await,
        "the bridged program outlived its answer"
    );
}

#[tokio::test]
async fn what_ssh_wrote_is_in_the_refusal_withheld_and_the_program_is_reaped() {
    let fake = Fake::planted(
        "rejects",
        &format!(
            "{READ_REQUEST}echo 'password: hunter2' >&2\necho 'media@nas.local: Permission denied (publickey).' >&2\nexit 255\n"
        ),
    );
    let endpoint = "ssh://media@nas.local";
    let refused = match connected(
        &fake.program(),
        &destination(Some("media"), "nas.local", None),
        30,
    ) {
        Ok(docker) => docker.ping().await.err(),
        Err(error) => Some(error),
    };

    let failure = refused.map(|error| failed(&Target::at(endpoint, Origin::Variable), &error));
    let said = failure
        .as_ref()
        .map(ToString::to_string)
        .unwrap_or_default();
    assert!(matches!(failure, Some(Failure::Rejected { .. })), "{said}");
    assert!(said.contains("Permission denied (publickey)"), "{said}");
    assert!(said.contains("exit status: 255"), "{said}");
    assert!(!said.contains("hunter2"), "{said}");
    assert!(fake.reaped().await, "the refused program was left unreaped");
}

#[tokio::test]
async fn a_request_that_times_out_ends_and_reaps_its_program() {
    let fake = Fake::planted("silent", "exec cat > /dev/null\n");
    let refused = match connected(&fake.program(), &nas(), 1) {
        Ok(docker) => docker.ping().await.err(),
        Err(error) => Some(error),
    };

    assert!(
        matches!(refused, Some(bollard::errors::Error::RequestTimeoutError)),
        "{refused:?}"
    );
    assert!(fake.reaped().await, "a timed-out program was left running");
}

#[tokio::test]
async fn a_dropped_client_ends_and_reaps_its_idle_program() {
    let fake = Fake::planted("idle", &answering("exec cat > /dev/null\n"));
    let answered = match connected(&fake.program(), &nas(), 30) {
        Ok(docker) => {
            let answered = docker.ping().await.map_err(|error| error.to_string());
            drop(docker);
            answered
        }
        Err(error) => Err(error.to_string()),
    };

    assert_eq!(answered.as_deref(), Ok("OK"));
    assert!(fake.reaped().await, "an idle program outlived its client");
}
