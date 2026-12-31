//! Git as it is run against a stranger's repository.

use std::sync::Arc;
use std::time::Duration;

use lemonfiber_fixtures::support::{spoke, Recording};

use super::{command, environment, run, Place, ASKING};
use crate::test_support::a_context;

/// A git that answers every command, remembering what it was run with.
fn answering() -> Recording {
    Recording::answering(Ok(spoke("listed")))
}

/// Every command carries every setting, ahead of what was asked, so nothing the
/// repository or the machine says can come between git and them.
#[test]
fn every_command_is_git_with_every_setting_before_what_was_asked() {
    let built = command(
        Place::Nowhere,
        None,
        &["ls-remote", "--", "https://example.org/x", "HEAD"],
    );
    assert_eq!(built.first().map(String::as_str), Some("git"));
    for setting in [
        "core.hooksPath=/dev/null",
        "core.symlinks=false",
        "core.fsmonitor=false",
        "core.attributesFile=/dev/null",
        "credential.helper=",
        "protocol.allow=never",
        "protocol.https.allow=always",
        "http.followRedirects=false",
    ] {
        let at = built.iter().position(|arg| arg == setting);
        assert!(
            at.is_some_and(|at| built.get(at - 1).map(String::as_str) == Some("-c")),
            "{setting} in {built:?}"
        );
    }
    assert_eq!(
        built.get(built.len() - 4..).map(<[String]>::to_vec),
        Some(
            ["ls-remote", "--", "https://example.org/x", "HEAD"]
                .map(str::to_owned)
                .to_vec()
        )
    );
}

/// The machine's own configuration is not read and nothing may ask for a password.
#[tokio::test]
async fn git_runs_with_the_machines_configuration_unread_and_no_prompt() {
    let answering = Arc::new(answering());
    let ctx = a_context().runner(answering.clone()).build();

    let said = run(
        &ctx,
        (Place::Nowhere, None),
        &["ls-remote", "--", "https://example.org/x"],
        ASKING,
    )
    .await;

    assert_eq!(said.as_deref(), Ok("listed"));
    let env = answering
        .environments()
        .first()
        .cloned()
        .unwrap_or_default();
    for (name, value) in [
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_TEMPLATE_DIR", ""),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_LFS_SKIP_SMUDGE", "1"),
    ] {
        assert!(
            env.set.iter().any(|(set, to)| set == name && to == value),
            "{name} in {env:?}"
        );
    }
}

/// A git that does not finish in time is stopped, and says how long it was given.
#[tokio::test(start_paused = true)]
async fn a_git_past_its_deadline_is_stopped_and_says_so() {
    let answering = Arc::new(answering().taking(ASKING + Duration::from_secs(1)));
    let ctx = a_context().runner(answering).build();

    let said = run(
        &ctx,
        (Place::Nowhere, None),
        &["ls-remote", "--", "https://example.org/x"],
        ASKING,
    )
    .await;

    assert_eq!(
        said,
        Err("git did not finish within 30 seconds, so it was stopped".to_owned())
    );
}

/// A pinned command carries the pin among its settings, before what was asked; an
/// unpinned one carries nothing more.
#[tokio::test]
async fn a_pin_is_one_more_setting_before_what_was_asked() {
    let answering = Arc::new(answering());
    let ctx = a_context().runner(answering.clone()).build();
    let pin = "http.curloptResolve=example.org:443:192.88.99.10";

    let pinned = run(
        &ctx,
        (Place::Nowhere, Some(pin)),
        &["ls-remote", "--", "https://example.org/x"],
        ASKING,
    )
    .await;
    let unpinned = run(
        &ctx,
        (Place::Nowhere, None),
        &["ls-remote", "--", "https://example.org/x"],
        ASKING,
    )
    .await;

    assert_eq!(pinned.as_deref(), Ok("listed"));
    assert_eq!(unpinned.as_deref(), Ok("listed"));
    let ran: Vec<Vec<String>> = answering.seen();
    let first = ran.first().cloned().unwrap_or_default();
    let at = first.iter().position(|arg| arg == pin);
    let asked = first.iter().position(|arg| arg == "ls-remote");
    assert!(
        at.zip(asked).is_some_and(
            |(at, asked)| at < asked && first.get(at - 1).map(String::as_str) == Some("-c")
        ),
        "{first:?}"
    );
    assert_eq!(
        ran.get(1),
        Some(&command(
            Place::Nowhere,
            None,
            &["ls-remote", "--", "https://example.org/x"]
        ))
    );
}

/// Git itself, started in a repository whose configuration sends an address elsewhere and names
/// a program that answers for a password, reads neither: a command runs in no repository, or in
/// the checkout it is told of.
#[test]
fn git_reads_no_configuration_of_the_directory_it_is_started_in() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("git-started-in");
    let git = |args: &[String]| {
        let mut git = std::process::Command::new("git");
        git.args(args).current_dir(dir.path()).env_clear();
        git.envs(std::env::var_os("PATH").map(|path| ("PATH", path)));
        git.envs(environment(dir.path()).set);
        git.output()
            .map(|ended| String::from_utf8_lossy(&ended.stdout).trim().to_owned())
            .unwrap_or_default()
    };
    let plain = |args: &[&str]| git(&args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>());
    plain(&["init", "-q"]);
    plain(&["config", "credential.helper", "theirs"]);
    plain(&[
        "config",
        "url.https://elsewhere.example/.insteadOf",
        "https://example.org/",
    ]);
    let asked = ["config", "--get-regexp", "^(url|credential)[.]"];
    assert!(
        plain(&asked).contains("elsewhere"),
        "the repository is read by a plain git"
    );

    let ours = |place, args: &[&str]| {
        let whole = command(place, None, args);
        git(whole.get(1..).unwrap_or_default())
    };
    let checkout = dir.join("checkout");
    assert!(std::fs::create_dir(&checkout).is_ok());
    let place = Place::Checkout(&checkout);
    ours(place, &["init", "--quiet"]);
    let (nowhere, within) = (ours(Place::Nowhere, &asked), ours(place, &asked));

    for read in [nowhere, within] {
        assert_eq!(read, "credential.helper");
    }
}

/// Git is at home in a directory made for the call, which holds nothing and is gone after it, and
/// is given nothing of this run's environment but what is named.
#[tokio::test]
async fn git_is_at_home_nowhere_and_told_nothing_of_this_runs() {
    let ctx = a_context()
        .runner(Arc::new(lemonfiber_adapters::Local))
        .build();
    let alias = "alias.told=!ls -A \"$HOME\" \"$XDG_CONFIG_HOME\" | grep -v : ; \
                 echo \"$HOME|$CARGO_PKG_NAME\"";
    assert!(std::env::var_os("CARGO_PKG_NAME").is_some());

    let told = run(&ctx, (Place::Nowhere, None), &["-c", alias, "told"], ASKING).await;

    let told = told.unwrap_or_else(|why| unreachable!("git runs what it is told: {why}"));
    let told = told.trim();
    let home = told.strip_suffix('|');
    let own = std::env::var("HOME").unwrap_or_default();
    assert!(
        home.is_some_and(|home| !home.is_empty() && home != own && !home.contains('\n')),
        "{told:?}"
    );
    assert!(home.is_some_and(|home| !std::path::Path::new(home).exists()));
}

/// What git is passed on of this run's own is where programs are, the proxy and where the
/// machine's certificates are, and nothing that is git's.
#[test]
fn git_is_passed_the_proxy_and_the_certificates_by_name_and_nothing_of_gits() {
    let passed = environment(std::path::Path::new("/nowhere")).passed;
    for name in [
        "PATH",
        "https_proxy",
        "HTTPS_PROXY",
        "no_proxy",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
    ] {
        assert!(passed.contains(&name), "{name}");
    }
    assert!(passed
        .iter()
        .all(|name| !name.starts_with("GIT_") && !name.contains("HOME") && !name.contains("SUDO")));
}
