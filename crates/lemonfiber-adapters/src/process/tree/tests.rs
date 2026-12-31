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
fn one_that_ran_before_what_has_the_number_of_its_parent_does_not_belong() {
    let listing = [
        one(100, 1, 50, ME, Marked::Without),
        one(101, 100, 40, ME, Marked::Without),
        one(102, 100, 49, ME, Marked::Without),
    ];
    assert_eq!(within(&listing, &BTreeMap::new()), [100, 102]);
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
    let named: Vec<u32> = named.iter().map(|one| one.pid).collect();
    assert_eq!(named, [stuck.pid]);
    let itself = left_of(false, None);
    assert_eq!(itself.len(), 1);
    assert!(itself
        .iter()
        .all(|one| one.pid == 100 && one.name == "docker"));
    assert!(left_of(true, None).is_empty());
}

/// A shell running `script`, started as a program is.
async fn running(script: &str) -> Option<Running> {
    let mut command = Command::new(shell().await);
    command
        .args(["-c", script])
        .stdout(std::process::Stdio::piped());
    Running::start(command, &Stopped::default()).ok()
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
        .map(|listed| survivor(&listed, booted()))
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

    assert!(started.stopped.left().is_empty());
    assert!(Local.standing(&both).await.is_empty(), "{both:?}");
    let listing = processes(&leader.mark).unwrap_or_default();
    let after = belonging(&listing, &leader, &BTreeMap::new(), us().as_deref());
    assert!(after.is_empty(), "{after:?}");
}

/// End each of `these`, which a test had go on.
fn ended(these: &[Survivor]) {
    for one in these {
        told(one.pid, Told::End, &|| !standing(these).is_empty());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_that_ended_by_itself_leaves_running_what_still_writes_for_it() {
    let script = "sleep 300 & all=$!; sleep 1; \
                  { read number < /proc/$all/winpid; } 2>/dev/null || number=$all; \
                  echo $number; exit 0";
    let asked = argv(&[&shell().await, "-c", script]);
    let stream = Local.stream(&asked).await;
    assert!(stream.is_ok());
    let Ok(mut stream) = stream else { return };
    let written = match stream.recv().await {
        Some(lemonfiber_ports::process::Progress::Line(line)) => line,
        other => format!("{other:?}"),
    };
    let left = numbered(&written);
    assert_eq!(left.len(), 1, "{written}");
    tokio::time::sleep(Duration::from_secs(1)).await;

    drop(stream);

    let after = Local.standing(&left).await;
    ended(&left);
    assert_eq!(after, left, "what it left running was ended");
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_program_that_a_signal_ended_leaves_nothing_of_it_running() {
    let started = running(&starting(1, "kill -KILL $$")).await;
    assert!(started.is_some());
    let Some(mut started) = started else { return };
    let written = said(&mut started).await;
    let left = numbered(&written);
    assert_eq!(left.len(), 1, "{written}: {left:?}");

    let mark = started.leader.mark.clone();
    let told_apart = left
        .iter()
        .filter_map(|one| process(one.pid, &mark))
        .all(|one| one.marked == Marked::Carries);

    let status = started.wait().await;

    let after = Local.standing(&left).await;
    ended(&left);
    assert!(status.is_some_and(|status| status.code().is_none()));
    assert_eq!(after.is_empty(), told_apart, "{after:?}");
}

#[tokio::test]
async fn what_an_operation_runs_is_run_as_any_other_and_nothing_is_left_of_it() {
    let stopped = Stopped::default();
    let under = Local.under(&stopped).and_then(|one| one.under(&stopped));
    assert!(under.is_some());
    let Some(under) = under else { return };
    let shell = shell().await;
    let said = argv(&[&shell, "-c", "echo said; echo \"$OURS\""]);

    let plain = under.run(&said).await.map(|output| output.stdout);
    assert_eq!(plain.ok().as_deref(), Some("said\n\n"));
    let ours = [("OURS".to_owned(), "set".to_owned())];
    let set = under.run_with(&said, &ours).await;
    assert_eq!(
        set.map(|output| output.stdout).ok().as_deref(),
        Some("said\nset\n")
    );
    assert!(under.run_apart(&said).await.is_ok());
    let first = match under.stream(&said).await {
        Ok(mut stream) => stream.recv().await,
        Err(_) => None,
    };
    let line = lemonfiber_ports::process::Progress::Line("said".to_owned());
    assert_eq!(first, Some(line));
    assert!(under.standing(&[]).await.is_empty());
    assert!(stopped.left().is_empty());
}

#[test]
fn a_program_run_apart_is_not_given_the_mark_this_process_carries() {
    let command = super::super::unmarked("open", &["it".to_owned()]);
    let taken = command
        .as_std()
        .get_envs()
        .any(|(name, value)| name == MARK && value.is_none());
    assert!(taken, "{command:?}");
}

#[test]
fn a_process_is_the_same_one_after_the_clock_of_its_machine_was_set() {
    let one = Survivor {
        pid: 41,
        started: 1_000,
        name: "docker".to_owned(),
        booted: 900,
    };
    let now = |started, booted, name: &str| Survivor {
        started,
        booted,
        name: name.to_owned(),
        ..one.clone()
    };
    assert!(is_still(&one, &now(1_001, 900, "docker")));
    assert!(is_still(&one, &now(5_000, 4_900, "docker")));
    assert!(!is_still(&one, &now(5_000, 4_900, "ssh")));
    assert!(!is_still(&one, &now(5_000, 900, "docker")));
    let unsaid = Survivor {
        booted: 0,
        ..one.clone()
    };
    assert!(!is_still(&unsaid, &now(5_000, 4_000, "docker")));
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
    ended(&left);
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
    let own = process(std::process::id(), "").map(|one| survivor(&one, booted()));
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

/// The numbers found of a run that is gone, of `listing` from the second 50 on, and whether they
/// are all.
fn left_by(listing: &[Listed], us: Option<&str>) -> (Vec<u32>, bool) {
    let traced = traced(listing, 50, us);
    let found = traced.running.iter().map(|one| one.pid).collect();
    (found, traced.every)
}

#[test]
fn what_a_run_that_is_gone_left_is_what_carries_its_mark_as_this_user_since_it_began() {
    let mut listing = vec![
        one(7, 1, 60, ME, Marked::Carries),
        one(8, 1, 60, "root", Marked::Carries),
        one(9, 1, 40, ME, Marked::Carries),
        one(10, 1, 40, ME, Marked::Unread),
        one(11, 1, 60, "root", Marked::Unread),
        one(12, 1, 60, ME, Marked::Without),
        one(std::process::id(), 1, 60, ME, Marked::Carries),
    ];
    assert_eq!(left_by(&listing, Some(ME)), (vec![7], true));
    assert_eq!(left_by(&listing, None), (Vec::new(), Held::WHOLE));
    listing.push(one(13, 1, 60, ME, Marked::Unread));
    assert_eq!(left_by(&listing, Some(ME)), (vec![7], Held::WHOLE));
    assert_eq!(left_by(&[], Some(ME)), (Vec::new(), Held::WHOLE));
}

#[tokio::test]
async fn what_this_run_started_is_found_by_the_number_of_this_run() {
    let started = running("sleep 300 >/dev/null 2>&1 & echo ready; wait").await;
    assert!(started.is_some());
    let Some(mut started) = started else { return };
    let _ready = said(&mut started).await;
    let us = std::process::id();
    let readable = carrying(&started.leader) > 0;

    let under = Local.under(&Stopped::default());
    let found = match &under {
        Some(under) => under.started_by(us, started.leader.started).await,
        None => Traced::default(),
    };
    let has = |found: &Traced| {
        found
            .running
            .iter()
            .any(|one| one.pid == started.leader.pid)
    };
    assert_eq!(has(&found), readable, "{found:?}");
    let other = Local.started_by(u32::MAX - 1, 0).await;
    assert!(other.running.is_empty(), "{other:?}");
    started.stop();
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
async fn a_program_that_ends_as_this_process_is_told_to_leaves_nothing_running() {
    let script = "sleep 300 >/dev/null 2>&1 & echo $!; sleep 1; exit 130";
    let started = running(script).await;
    assert!(started.is_some());
    let Some(mut started) = started else { return };
    let written = said(&mut started).await;
    let left = numbered(&written);
    assert_eq!(left.len(), 1, "{written}");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let mark = started.leader.mark.clone();
    let told_apart = left
        .iter()
        .filter_map(|one| process(one.pid, &mark))
        .all(|one| one.marked == Marked::Carries);

    started.stop_where(true);

    let after = Local.standing(&left).await;
    ended(&left);
    assert_eq!(after.is_empty(), told_apart, "{after:?}");
}

#[test]
fn a_mark_is_of_the_run_that_had_the_number_as_the_stack_was_taken_and_of_no_later_one() {
    let of = |variable: &str| of_run(OsStr::new(variable), 7, 1_000);
    assert!(of("LEMONFIBER_STARTED=7.900.ab"));
    assert!(of("LEMONFIBER_STARTED=7.1002.ab"));
    assert!(
        !of("LEMONFIBER_STARTED=7.1003.ab"),
        "a later one of that number"
    );
    assert!(!of("LEMONFIBER_STARTED=71.900.ab"));
    for odd in [
        "LEMONFIBER_STARTED=7",
        "LEMONFIBER_STARTED=7.900",
        "LEMONFIBER_STARTED=seven.900.ab",
        "LEMONFIBER_STARTED_BY=7.900.ab",
        "OTHER=7.900.ab",
    ] {
        assert!(!of(odd), "{odd}");
    }
}
