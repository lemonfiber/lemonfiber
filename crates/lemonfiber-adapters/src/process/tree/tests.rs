use std::collections::BTreeMap;

use lemonfiber_fixtures::scratch::Scratch;
use lemonfiber_platform::together::{told, Told};
use tokio::io::AsyncReadExt as _;

use super::super::tests::{argv, shell};
use super::super::Local;
use super::*;
use lemonfiber_ports::process::Runner as _;

/// The user every process here runs as but where it is said.
const ME: &str = "me";

/// A process started by `parent` at `started`, running as `user`.
fn one(pid: u32, parent: u32, started: u64, user: &str, marked: Marked) -> Listed {
    Listed {
        pid,
        parent: Some(parent),
        started,
        name: format!("program-{pid}"),
        user: Some(user.to_owned()),
        marked,
    }
}

/// The program numbered 100, started at 50.
fn leader() -> Leader {
    Leader {
        pid: 100,
        started: 50,
        name: "docker".to_owned(),
        mark: "MARK=1".to_owned(),
    }
}

/// The numbers of those of `listing` that belong to the leader.
fn within(listing: &[Listed], known: &BTreeMap<u32, u64>) -> Vec<u32> {
    let mut found: Vec<u32> = belonging(listing, &leader(), known, Some(ME))
        .iter()
        .map(|one| one.pid)
        .collect();
    found.sort_unstable();
    found
}

#[test]
fn what_a_program_started_belongs_to_it_however_far_down_and_whoever_it_runs_as() {
    let listing = [
        one(103, 102, 53, "root", Marked::Unread),
        one(102, 101, 52, ME, Marked::Without),
        one(100, 1, 50, ME, Marked::Without),
        one(101, 100, 51, ME, Marked::Without),
        one(200, 1, 51, ME, Marked::Without),
    ];
    assert_eq!(within(&listing, &BTreeMap::new()), [100, 101, 102, 103]);
}

#[test]
fn one_whose_parent_ended_belongs_by_its_mark_and_only_as_this_user() {
    let listing = [
        one(301, 1, 60, ME, Marked::Carries),
        one(302, 301, 61, ME, Marked::Unread),
        one(303, 1, 60, "somebody", Marked::Carries),
        one(304, 1, 40, ME, Marked::Carries),
        one(305, 1, 60, ME, Marked::Unread),
    ];
    assert_eq!(within(&listing, &BTreeMap::new()), [301, 302]);
    assert!(belonging(&listing, &leader(), &BTreeMap::new(), None).is_empty());
}

#[test]
fn a_number_that_is_another_process_now_does_not_belong() {
    let listing = [
        one(100, 1, 90, ME, Marked::Without),
        one(400, 1, 70, ME, Marked::Without),
        one(401, 1, 71, ME, Marked::Without),
    ];
    let known = BTreeMap::from([(400, 70), (401, 55)]);
    assert_eq!(within(&listing, &known), [400]);
}

#[test]
fn this_process_and_the_first_one_never_belong() {
    let own = std::process::id();
    let listing = [
        one(own, 100, 60, ME, Marked::Carries),
        one(1, 100, 60, ME, Marked::Carries),
    ];
    assert!(within(&listing, &BTreeMap::new()).is_empty());
}

/// What is left of the leader where every look at it says this.
fn left_of(over: bool, listing: Option<&[Listed]>) -> Vec<Survivor> {
    cleared(&leader(), Some(ME), &mut || Look {
        over,
        listing: listing.map(<[Listed]>::to_vec),
    })
}

#[test]
fn what_does_not_end_is_named_and_the_program_itself_where_nothing_is_listed() {
    let stuck = one(u32::MAX, 1, 60, ME, Marked::Carries);
    let another = one(300, 1, 60, ME, Marked::Without);
    let named = left_of(false, Some(&[stuck.clone(), another]));
    assert_eq!(named, [survivor(&stuck)]);
    assert_eq!(left_of(false, None), unlisted(&leader()));
    assert!(left_of(true, None).is_empty());
}

/// A shell running `script`, started as a program is.
async fn running(script: &str) -> Option<Running> {
    let mut command = Command::new(shell().await);
    command
        .args(["-c", script])
        .stdout(std::process::Stdio::piped());
    Running::start(command).ok()
}

/// What `running` writes until it holds a line.
async fn said(running: &mut Running) -> String {
    let mut out = String::new();
    if let Some(mut stdout) = running.stdout() {
        let mut byte = [0_u8; 1];
        while !out.ends_with('\n') && stdout.read(&mut byte).await.is_ok_and(|read| read == 1) {
            out.push(char::from(byte[0]));
        }
    }
    out.trim().to_owned()
}

/// How many processes carry the mark `running` was given.
fn carrying(leader: &Leader) -> usize {
    let listing = processes(&leader.mark).unwrap_or_default();
    listing
        .iter()
        .filter(|one| one.marked == Marked::Carries)
        .count()
}

/// A script that starts programs that go on for minutes, `many` of them, writes their numbers as
/// the platform counts them and then does what `then` says.
fn starting(many: usize, then: &str) -> String {
    let starts = "sleep 300 >/dev/null 2>&1 & all=\"$all $!\"; ".repeat(many);
    format!(
        "{starts}sleep 1; for each in $all; do \
         {{ read number < /proc/$each/winpid; }} 2>/dev/null || number=$each; \
         printf '%s ' $number; done; echo; {then}"
    )
}

/// The processes whose numbers `written` holds, as they run now.
fn numbered(written: &str) -> Vec<Survivor> {
    written
        .split_whitespace()
        .filter_map(|number| process(number.parse().ok()?, ""))
        .map(|listed| survivor(&listed))
        .collect()
}

#[tokio::test]
async fn a_program_stopped_takes_what_it_started_with_it() {
    let started = running(&starting(2, "wait")).await;
    assert!(started.is_some());
    let Some(mut started) = started else { return };
    let written = said(&mut started).await;
    let leader = started.leader.clone();
    let both = numbered(&written);
    assert_eq!(both.len(), 2, "{written}: {both:?}");
    assert_eq!(Local.standing(&both).await, both);

    started.stop();

    assert!(Local.standing(&both).await.is_empty(), "{both:?}");
    let listing = processes(&leader.mark).unwrap_or_default();
    let after = belonging(&listing, &leader, &BTreeMap::new(), us().as_deref());
    assert!(after.is_empty(), "{after:?}");
    assert!(remaining().is_empty());
}

#[tokio::test]
async fn what_a_program_that_ended_by_itself_left_running_goes_on() {
    let started = running(&starting(1, "exit 0")).await;
    assert!(started.is_some());
    let Some(mut started) = started else { return };
    let written = said(&mut started).await;
    let left = numbered(&written);
    assert_eq!(left.len(), 1, "{written}: {left:?}");

    assert!(started.wait().await.is_some_and(|status| status.success()));
    drop(started);

    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(Local.standing(&left).await, left);
    for one in &left {
        told(one.pid, Told::End, &|| !standing(&left).is_empty());
    }
}

/// What a shell started as `apart` says or not finds in its environment of the mark.
async fn environment(apart: bool) -> String {
    let scratch = Scratch::new("environment");
    let at = scratch.path().join("found");
    let script = format!("env > '{}'", at.display());
    let asked = argv(&[&shell().await, "-c", &script]);
    let ran = if apart {
        Local.run_apart(&asked).await
    } else {
        Local.run(&asked).await
    };
    assert!(ran.is_ok_and(|output| output.succeeded()));
    let found = std::fs::read_to_string(&at).unwrap_or_default();
    assert!(found.contains("PATH="), "{found}");
    found
}

#[tokio::test]
async fn a_program_carries_a_mark_and_one_that_is_never_stopped_carries_none() {
    assert!(environment(false).await.contains(MARK));
    assert!(!environment(true).await.contains(MARK));
}

#[tokio::test]
async fn each_program_is_given_a_mark_of_its_own() {
    let one = running("true").await.map(|one| one.leader.mark.clone());
    let other = running("true").await.map(|one| one.leader.mark.clone());
    assert!(one.is_some() && other.is_some());
    assert_ne!(one, other);
    let leader = Leader {
        mark: one.unwrap_or_default(),
        ..leader()
    };
    assert_eq!(carrying(&leader), 0);
}

#[test]
fn a_process_whose_number_belongs_to_another_does_not_stand() {
    let own = process(std::process::id(), "").map(|one| survivor(&one));
    assert!(own.is_some());
    let own: Vec<Survivor> = own.into_iter().collect();
    assert_eq!(standing(&own), own);
    let another: Vec<Survivor> = own
        .iter()
        .map(|one| Survivor {
            started: one.started + 100,
            ..one.clone()
        })
        .collect();
    assert!(standing(&another).is_empty());
}
