//! A one-time code, which opens the account it was given for once and is written down nowhere.

use std::io::Write as _;
use std::process::{Command, Stdio};
use std::time::Duration;

use super::super::core::{Core, Ran};
use super::Behind;

/// How long after the first sign-in with a code it is tried again: the longest it may go on
/// opening the account, and a little for the stack to have come round to it.
const TRIED_AGAIN_AFTER: Duration = Duration::from_secs(15 + 5);

/// What each API answers a code that was used: Jellyfin has no password open the account then,
/// and Emby, which has no such setting, has it locked.
const ENDED: [(&str, u16); 2] = [("jellyfin", 401), ("emby", 403)];

/// What `grep` says of a file that went while it read the directory it was in.
const GONE: &str = "No such file or directory";

impl Behind {
    /// Hold the one-time code that `invited`, what an `invite` with one answered, gives `member`
    /// to signing them in before their link was opened, to opening the account no more after
    /// that while the session it opened goes on, and to standing in no log of a container and in
    /// no file the stack keeps. Nothing where they are not [`Self::presented`].
    ///
    /// # Panics
    ///
    /// Where it was given none, or at the first of those that is not so, with where it stands
    /// written and never the code.
    pub fn enters_once(&self, core: &Core, member: &str, invited: &Ran) {
        let given = invited.said.pointer("/data/code");
        let letters = given
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        assert!(!letters.is_empty(), "no code given:\n{}", invited.printed);
        let Some(presented) = self.presented(core, member) else {
            return;
        };
        let session = self.session(core, member, letters);
        assert!(session.is_some(), "the code signs nobody in");
        std::thread::sleep(TRIED_AGAIN_AFTER);
        let again = self.signed(presented, (member, letters));
        let again = again.map(|answered| answered.status);
        let native = self.server.get("native").and_then(toml::Value::as_str);
        let ended = ENDED.iter().find(|(api, _)| Some(*api) == native);
        assert_eq!(
            again.ok(),
            ended.map(|(_, status)| *status),
            "a code that was used before"
        );
        if let Some(session) = session {
            let still = self.read(&session, "");
            assert!(still.get("Name").is_some(), "the session of a code ended");
        }

        let known = holding(core, member);
        assert!(
            known.as_ref().is_ok_and(|places| !places.is_empty()),
            "nothing read names whoever was invited: {known:?}"
        );
        assert_eq!(
            holding(core, letters),
            Ok(Vec::new()),
            "the code is written"
        );
    }
}

/// Each container whose log holds `word`, and each file that does of what `core` keeps, the
/// directories its containers keep theirs in among them.
///
/// # Errors
///
/// Which of them could not be read.
fn holding(core: &Core, word: &str) -> Result<Vec<String>, String> {
    let listed = Command::new("docker")
        .args(["ps", "--all", "--format", "{{.Names}}"])
        .output()
        .map_err(|why| format!("docker: {why}"))?;
    let listed = String::from_utf8_lossy(&listed.stdout).into_owned();
    if listed.trim().is_empty() {
        return Err("no container is listed".to_owned());
    }
    let mut places = Vec::new();
    for name in listed.lines() {
        let logged = Command::new("docker")
            .args(["logs", name])
            .output()
            .map_err(|why| format!("docker: {why}"))?;
        if !logged.status.success() {
            return Err(format!("the log of {name}: {}", logged.status));
        }
        let told = [logged.stdout, logged.stderr].concat();
        if String::from_utf8_lossy(&told).contains(word) {
            places.push(format!("the log of {name}"));
        }
    }
    places.extend(files(core, word)?);
    Ok(places)
}

/// Each file that holds `word` beneath the directories `core` keeps everything in, read as the
/// superuser, since a container's files are its own user's, and `word` handed over where no list
/// of processes shows it.
///
/// # Errors
///
/// What could not be read, but for a file that went meanwhile.
fn files(core: &Core, word: &str) -> Result<Vec<String>, String> {
    let [_, config, _, data] = core.dirs();
    let mut searching = Command::new("sudo")
        .args(["-n", "grep", "--recursive", "--files-with-matches"])
        .args(["--fixed-strings", "--devices=skip", "--file=-"])
        .args([config, data])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| format!("grep: {why}"))?;
    if let Some(mut stdin) = searching.stdin.take() {
        writeln!(stdin, "{word}").map_err(|why| format!("grep: {why}"))?;
    }
    let found = searching
        .wait_with_output()
        .map_err(|why| format!("grep: {why}"))?;
    let complaints = String::from_utf8_lossy(&found.stderr);
    let unread: Vec<&str> = complaints
        .lines()
        .filter(|line| !line.ends_with(GONE))
        .collect();
    if !unread.is_empty() {
        return Err(unread.join("\n"));
    }
    let named = String::from_utf8_lossy(&found.stdout);
    Ok(named.lines().map(str::to_owned).collect())
}
