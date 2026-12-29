use std::path::{Path, PathBuf};
use std::time::Duration;

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::docker::{Destination, Failure, Origin, Target};

use super::{argv, connected, missing, PROGRAM};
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

fn destination(user: Option<&str>, host: &str, port: Option<u16>) -> Destination {
    Destination {
        user: user.map(str::to_owned),
        host: host.to_owned(),
        port,
    }
}

fn nas() -> Destination {
    destination(None, "nas.local", None)
}

fn media() -> Destination {
    destination(Some("media"), "nas.local", Some(2222))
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

#[cfg(unix)]
fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    assert!(std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).is_ok());
}

#[cfg(not(unix))]
fn executable(_path: &Path) {}

#[test]
fn each_argument_is_its_own_and_the_destination_follows_a_double_dash() {
    assert_eq!(
        argv(PROGRAM, &media()),
        [
            "ssh",
            "-T",
            "-o",
            "BatchMode=yes",
            "-l",
            "media",
            "-p",
            "2222",
            "--",
            "nas.local",
            "docker",
            "system",
            "dial-stdio",
        ]
    );
    assert_eq!(
        argv(PROGRAM, &destination(None, "fe80::1", None)),
        [
            "ssh",
            "-T",
            "-o",
            "BatchMode=yes",
            "--",
            "fe80::1",
            "docker",
            "system",
            "dial-stdio",
        ]
    );
}

#[test]
fn nothing_weakens_host_keys_and_nothing_names_a_key() {
    let said = argv(PROGRAM, &media()).join(" ");
    for never in [
        "StrictHostKeyChecking",
        "UserKnownHostsFile",
        "-i",
        "IdentityFile",
        "-F",
    ] {
        assert!(!said.split(' ').any(|word| word.contains(never)), "{said}");
    }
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
async fn a_missing_ssh_is_refused_by_name() {
    let program = "lemonfiber-no-such-ssh";
    let refused = match connected(program, &nas(), 30) {
        Ok(docker) => docker.ping().await.err(),
        Err(error) => Some(error),
    };

    let named = refused.as_ref().and_then(missing);
    assert!(
        matches!(&named, Some(Failure::NoClient { program: named }) if named == program),
        "{named:?} from {refused:?}"
    );
    let said = named.map(|failure| failure.to_string()).unwrap_or_default();
    assert_eq!(
        said,
        format!("no {program} program was found on this machine")
    );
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

#[tokio::test]
async fn a_program_that_will_not_start_is_refused_in_the_systems_words_not_as_missing() {
    let dir = Scratch::new("ssh-unstartable");
    let program = dir.join("ssh");
    assert!(std::fs::write(&program, "not a program").is_ok());
    let program = program.display().to_string();
    let refused = match connected(&program, &nas(), 30) {
        Ok(docker) => docker.ping().await.err(),
        Err(error) => Some(error),
    };

    assert!(refused.as_ref().and_then(missing).is_none(), "{refused:?}");
    let said = refused
        .map(|error| failed(&Target::at("ssh://nas.local", Origin::Variable), &error).to_string())
        .unwrap_or_default();
    assert!(said.contains(&program), "{said}");
    assert!(said.contains("could not be started"), "{said}");
}
