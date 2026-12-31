//! A backup of the stack the release set up, taken as the first thing this build does with it,
//! and what its restore brings back.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::super::core::{strings_under, Core, Ran};
use super::super::door::Behind;
use super::super::{step, MEMBER};
use super::{containers, documents, left_out, listed, running, settled, DOOR, FORMS, UP};

/// Whose the file is that no user of this stack may read.
const FOREIGN: &str = "911:1911";

/// The media server the household's accounts are on.
const SERVER: &str = "jellyfin";

/// The one who takes the household's requests, on the accounts of the media server.
const REQUESTS: &str = "seerr";

/// Somebody who administers the media server in the backup alone.
const RULING: &str = "rosa";

/// The setting the password of lemonfiber's own account on the media server is held under.
const OWN: &str = "IDENTITY_SOURCE_ADMIN_PASSWORD";

/// Where the build is that pins a newer copy of the media server's plugin than this one does.
const NEWER: &str = "ROLE_NEWER";

/// How often the start after the update of the media server's plugin is held to letting them in.
const TURNS: u32 = 4;

/// The password the member chooses, on a server made for this run.
const CHOSEN: &str = "chosen-by-the-arm";

/// Run `args` as root, since a service's files are its own, and answer what it printed.
fn as_root(args: &[&str]) -> Option<String> {
    let ran = Command::new("sudo").arg("-n").args(args).output().ok()?;
    let said = String::from_utf8_lossy(&ran.stdout).trim().to_owned();
    ran.status.success().then_some(said)
}

/// Whose the file at `path` is, with what mode, how large and with what in it.
fn stood(path: &Path) -> Option<(String, String)> {
    let at = path.display().to_string();
    let is = as_root(&["stat", "-c", "%u:%g %a %s", &at])?;
    let holds = as_root(&["sha256sum", &at])?;
    Some((is, holds))
}

/// What a restore has to leave of `file` as it `stood`: whose it is, its mode and all of it, but of
/// the media server's own database only the first two, since that server runs on it once before
/// anybody reaches it.
fn as_put_back(file: &Path, stood: Option<(String, String)>) -> Option<(String, String)> {
    let (is, holds) = stood?;
    if file.ends_with("jellyfin.db") {
        let (whose, _) = is.rsplit_once(' ')?;
        return Some((whose.to_owned(), String::new()));
    }
    Some((is, holds))
}

/// Where the backup `ran` made is.
fn filed(ran: &Ran) -> String {
    documents(ran)
        .find_map(|one| one.pointer("/data/path").and_then(Value::as_str))
        .unwrap_or_default()
        .to_owned()
}

/// Take each of `files` away, restore the backup at `path`, and hold each to being what it was.
fn brought_back(core: &Core, path: &str, files: &[PathBuf], what: &str) {
    let before: Vec<_> = files.iter().map(|file| stood(file)).collect();
    println!("{what}, before: {before:?}");
    assert!(before.iter().all(Option::is_some), "{what}: {files:?}");
    for file in files {
        let at = file.display().to_string();
        assert!(as_root(&["rm", &at]).is_some(), "{at}");
    }
    let restored = core.run(&["restore", path], "");
    println!("{}", restored.printed);
    step(&restored, what);
    let after: Vec<_> = files.iter().map(|file| stood(file)).collect();
    let held = |all: Vec<Option<(String, String)>>| -> Vec<_> {
        let each = files.iter().zip(all);
        each.map(|(file, one)| as_put_back(file, one)).collect()
    };
    assert_eq!(
        held(after),
        held(before),
        "{what}: the files as they came back"
    );
}

/// Back up the stack and one service of it, a file of another user that nobody else reads among
/// them, and put each back.
///
/// # Panics
///
/// At the first step that does not come to what it should.
pub(super) fn held(core: &Core, root: &Path) {
    let early = core.run(&["backup"], "");
    assert!(
        !early.succeeded,
        "a backup while it runs:\n{}",
        early.printed
    );
    step(&core.run(&["down", "--yes"], ""), "down");
    let stack = root.join("data/lemonfiber/stack/config");
    let foreign = stack.join("seerr/of-somebody-else");
    let at = foreign.display().to_string();
    assert!(as_root(&["sh", "-c", &format!("echo theirs > '{at}'")]).is_some());
    assert!(as_root(&["chown", FOREIGN, &at]).is_some());
    assert!(as_root(&["chmod", "600", &at]).is_some());
    assert!(
        std::fs::read(&foreign).is_err(),
        "whoever runs this reads the file, so it proves nothing"
    );
    let whole = core.run(&["backup"], "");
    println!("{}", whole.printed);
    step(&whole, "a backup of the whole stack");
    let alone = core.run(&["backup", "--service", "seerr"], "");
    println!("{}", alone.printed);
    step(&alone, "a backup of one service");
    let files = [
        stack.join("jellyfin/data/jellyfin.db"),
        stack.join("seerr/settings.json"),
        foreign,
    ];
    brought_back(core, &filed(&whole), &files, "a restore of the whole stack");
    brought_back(
        core,
        &filed(&alone),
        &files[1..],
        "a restore of one service",
    );
    let up = core.approved_installs(&UP);
    step(&up, "the stack after it");
    let runs = running("this build after a restore", left_out(&up));
    println!("After it {} containers run and are healthy.", runs.len());
    if std::env::var_os("ROLE_ALONE").is_some() {
        let Some(behind) = Behind::of(core, &FORMS, &[]) else {
            unreachable!("nothing guards the household's streams");
        };
        behind.answers();
        return role_ended(core, &behind);
    }
    asked_first(core);
}

/// Whether `ran` names the member at `within` as switched off since the plugin cannot try them, with
/// the way back in, and says why the media server stays stopped.
fn names_the_member(ran: &Ran, within: &str) -> bool {
    let out = format!("{within}/kept_out");
    let shut = format!("{within}/household_shut/why");
    let is_shut = documents(ran).any(|said| {
        let why = said.pointer(&shut).and_then(Value::as_str);
        why.is_some_and(|why| why.contains("cannot tell whether an account has a password"))
    });
    let text = |one: &Value, name: &str| one.get(name)?.as_str().map(str::to_owned);
    let is_named = listed(ran, &out).any(|one| {
        text(one, "name").as_deref() == Some(MEMBER)
            && text(one, "why").is_some()
            && text(one, "again") == Some(format!("lemonfiber reissue {MEMBER}"))
    });
    is_shut && is_named
}

/// Hold the media server, and the guard that leads the household to it, to not running.
fn stays_shut(when: &str) {
    let held = containers();
    assert!(held.is_ok(), "{held:?}");
    let held = held.unwrap_or_default();
    for service in [SERVER, DOOR] {
        assert!(
            !held.get(service).is_some_and(settled),
            "{service} runs {when}"
        );
    }
}

/// Restore the stack with a member in it whose account the installed copy of the media server's
/// plugin cannot try: they are named as switched off, nothing leads to the media server before the
/// operator says yes to that list, and after it they are off until they are given a new way in.
fn asked_first(core: &Core) {
    let invited = core.run(&["invite", MEMBER], "");
    step(&invited, "an invitation");
    let Some(behind) = Behind::of(core, &FORMS, &[]) else {
        unreachable!("nothing guards the household's streams");
    };
    behind.answers();
    let chosen = behind.chooses(core, (MEMBER, &super::super::invited::link(&invited)));
    let chosen = chosen.unwrap_or_default();
    behind.lets_in(core, MEMBER, &chosen);
    step(&core.run(&["down", "--yes"], ""), "down");
    let whole = core.run(&["backup"], "");
    step(&whole, "a backup with a member in it");

    let restored = core.run(&["restore", &filed(&whole)], "");
    println!("{}", restored.printed);
    assert!(!restored.succeeded, "it waits for a yes");
    assert!(names_the_member(&restored, "/data/done"));
    stays_shut("after the restore");
    let up = core.approved_installs(&UP);
    println!("{}", up.printed);
    assert!(names_the_member(&up, "/data/after_restore/household"));
    stays_shut("after a start with no yes");

    let agreed = core.agreed(&["household", "agree"]);
    println!("{}", agreed.printed);
    step(&agreed, "the yes to who comes back");
    stays_shut("after the yes alone");
    let up = core.approved_installs(&UP);
    step(&up, "the stack after the yes");
    let _ = running("this build after the yes", left_out(&up));
    behind.answers();
    behind.refuses(MEMBER, &chosen);
    behind.refuses(MEMBER, "");
    let reissued = core.run(&["reissue", MEMBER], "");
    step(&reissued, "a new way in");
    role_ended(core, &behind);
}

/// Restore the stack with somebody in it who has stopped administering the media server since: the
/// copy of its plugin the release installed cannot take that role, so nobody but this machine
/// reaches the media server and who it is about is named with what to do. Once the plugin is updated
/// to the one this build pins the next
/// start takes the role, starts what was held back, asks what the update left owed and lets them in
/// as a member.
fn role_ended(core: &Core, behind: &Behind) {
    let revealed = core.run(&["credentials", "--reveal", OWN, "--confirm"], "");
    let own = strings_under(&revealed.said, "value");
    let own = own.first().map(String::as_str).unwrap_or_default();
    behind.rules(core, own, (RULING, CHOSEN), true);
    step(&core.run(&["down", "--yes"], ""), "down");
    let whole = core.run(&["backup"], "");
    step(&whole, "a backup with a second administrator in it");
    step(&core.approved_installs(&UP), "the stack after that");
    behind.answers();
    behind.rules(core, own, (RULING, CHOSEN), false);
    for turn in 1..=TURNS {
        println!("TURN {turn} of {TURNS}: a role taken since, an update, a start");
        role_taken(core, behind, &filed(&whole));
    }
}

/// Restore `backup`, in which somebody administers the media server who has stopped doing so, hold
/// the household to being shut out until its plugin is updated, and to being let in after it.
fn role_taken(core: &Core, behind: &Behind, backup: &str) {
    step(&core.run(&["down", "--yes"], ""), "down");
    let restored = core.run(&["restore", backup], "");
    println!("{}", restored.printed);
    assert!(!restored.succeeded, "the role cannot be taken");
    let said = |ran: &Ran, at: &str| {
        let mut all = documents(ran).filter_map(|one| one.pointer(at)?.as_str());
        all.next().unwrap_or_default().to_owned()
    };
    let why = said(&restored, "/data/done/household_shut/why");
    let remedy = said(&restored, "/data/done/household_shut/remedy");
    assert!(
        why.contains(RULING) && why.contains("must not come back that way"),
        "{why}"
    );
    let newer = std::env::var(NEWER).ok();
    let told = if newer.is_some() {
        "where only this computer reaches it"
    } else {
        "lemonfiber plugin update jellyfin jellyfin"
    };
    assert!(remedy.contains(told), "{remedy}");
    behind.is_shut();
    let shut = |when: &str| {
        let held = containers().unwrap_or_default();
        for service in [DOOR, REQUESTS] {
            assert!(
                !held.get(service).is_some_and(settled),
                "{service} runs {when}"
            );
        }
    };
    shut("after the restore");

    if std::env::var_os("ROLE_STOPPED").is_some_and(|stopped| stopped == "1") {
        let stopped = Command::new("docker")
            .args([
                "stop",
                "lemonfiber-jellyfin-1",
                "lemonfiber-jellyfin-adapter-1",
            ])
            .status();
        assert!(stopped.is_ok_and(|status| status.success()), "stopping it");
    }
    let followed = newer.map(|newer| core.followed_by(Path::new(&newer)));
    let core = followed.as_ref().unwrap_or(core);
    let update = core.approved(&["plugin", "update", SERVER, SERVER]);
    println!("{}", update.printed);
    step(&update, "the update of the plugin");
    behind.is_shut();
    shut("after the update alone");

    let up = core.approved_installs(&UP);
    println!("{}", up.printed);
    step(&up, "the stack after the update");
    let _ = running("this build after the role was taken", left_out(&up));
    let ended = listed(&up, "/data/after_restore/household/role_ended");
    let ended: Vec<(Option<&str>, Option<bool>)> = ended
        .map(|one| {
            let name = one.get("name").and_then(Value::as_str);
            (name, one.get("kept_out").and_then(Value::as_bool))
        })
        .collect();
    assert!(ended.contains(&(Some(RULING), Some(false))), "{ended:?}");
    let proved = listed(&up, "/data/proved").count();
    assert!(proved > 0, "nothing the update left owed was asked");
    let owing = core.run(&["plugin", "installed"], "");
    let owed = listed(&owing, "/data/installed").filter(|one| {
        let owed = one.get("owed").and_then(Value::as_array);
        owed.is_some_and(|owed| !owed.is_empty())
    });
    assert_eq!(owed.count(), 0, "{}", owing.printed);
    behind.answers();
    assert!(
        !behind.is_ruled_by(core, RULING, CHOSEN),
        "she administers it again"
    );
}
