use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_ports::docker::{Destination, Failure, Origin, Target};

use super::{argv, connected, missing, PROGRAM};
use crate::docker::failed;

#[cfg(unix)]
mod bridged;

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
