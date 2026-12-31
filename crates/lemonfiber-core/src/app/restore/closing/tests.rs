use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;

#[cfg(unix)]
use super::unlinked;
use super::{closed, guarded};
use crate::app::Ctx;
use crate::backup::{Grounds, Scope};
use crate::config::paths::Paths;
#[cfg(unix)]
use crate::error::codes::restore::GUARD_LINKED;
use crate::test_support::STREAM_GUARD;

/// Where the guard keeps what it enforces, beneath its mount tree.
const ENVELOPE: &str = "state/guard.json";

/// A machine with a guard, whose manifest mounts its state apart from its configuration and says
/// it rebuilds `rebuilt`, and another service that rebuilds a cache; the guard declared unmanaged by the settings the restore put back where
/// `theirs`. Both files are there where `there`.
fn machine(name: &str, rebuilt: &[&str], theirs: bool, there: bool) -> (Ctx, Grounds, Arc<Heard>) {
    let scratch = lemonfiber_fixtures::scratch::Scratch::new(name);
    let root = scratch.path().to_path_buf();
    let env = root.join(".env");
    let heard = Arc::new(Heard::default());
    let mut ctx = crate::test_support::a_context()
        .settings(crate::config::Settings {
            env_file: Some(env.clone()),
            stack_dir: Some(root.join("stack")),
            ..crate::config::Settings::default()
        })
        .holding(scratch)
        .build();
    ctx.narrator = Arc::clone(&heard) as _;
    if theirs {
        let written = crate::config::store::set(
            &env,
            crate::config::UNMANAGED_KEY,
            &format!("{STREAM_GUARD}=mine"),
        );
        assert!(written.is_ok(), "{written:?}");
    }
    let mut guard = crate::test_support::a_stream_guard(1);
    for placed in &mut guard.services {
        placed.fields.rebuilt = rebuilt.iter().map(|one| (*one).to_owned()).collect();
        placed.fields.mount = crate::test_support::state_apart();
    }
    let mut komga = crate::test_support::a_placed("komga", &[], None);
    komga.fields.rebuilt = vec!["cache".to_owned()];
    let mut register = crate::plugin::Register::empty();
    for one in [
        guard,
        crate::test_support::an_installed("komga", vec![komga]),
    ] {
        assert!(register.record(one).is_ok());
    }
    let kept = crate::app::plugins::kept_at(&ctx);
    assert!(crate::app::record::keep(kept.as_deref(), &register).is_ok());
    let grounds = Grounds::of(&ctx, &Paths::at(&root, &root));
    for at in [envelope(&grounds), grounds.service("komga").join("cache")] {
        let _ = std::fs::create_dir_all(at.parent().unwrap_or(&at));
        if there {
            assert!(std::fs::write(&at, "{}").is_ok());
        }
    }
    (ctx, grounds, heard)
}

/// Where the guard's envelope is beneath `grounds`.
fn envelope(grounds: &Grounds) -> PathBuf {
    let mounts = crate::test_support::state_apart();
    let (own, at) = grounds.kept(STREAM_GUARD, &mounts, ENVELOPE);
    assert!(
        own.ends_with("mounts/stream-guard")
            && at.ends_with("mounts/stream-guard/state/guard.json")
    );
    at
}

fn alone(name: &str) -> Scope {
    Scope::Service {
        name: name.to_owned(),
    }
}

/// Restored alone or with everything the guard holds nothing, and that and what opens it again
/// is said; restored beside, it keeps what it enforces.
#[tokio::test]
async fn a_guard_restored_holds_nothing_until_the_next_start() {
    for (name, scope, open) in [
        ("closing-alone", alone(STREAM_GUARD), false),
        ("closing-whole", Scope::WholeStack, false),
        ("closing-beside", alone("komga"), true),
    ] {
        let (ctx, grounds, heard) = machine(name, &[ENVELOPE], false, true);

        closed(&ctx, &grounds, &scope).await;

        assert_eq!(envelope(&grounds).exists(), open, "{name}");
        assert!(grounds.service("komga").join("cache").exists(), "{name}");
        let said = heard.said().join("\n");
        assert_eq!(
            said.contains("lets nobody in until"),
            !open,
            "{name}: {said}"
        );
        assert_eq!(said.contains("lemonfiber up"), !open, "{name}: {said}");
    }
}

/// Nothing here hands a guard declared unmanaged anything, so it keeps what the backup held,
/// and where that held nothing its operator is told.
#[tokio::test]
async fn a_guard_declared_unmanaged_keeps_what_the_backup_held() {
    let (ctx, grounds, heard) = machine("closing-theirs", &[ENVELOPE], true, true);
    closed(&ctx, &grounds, &Scope::WholeStack).await;
    assert!(envelope(&grounds).exists());
    let said = heard.said().join("\n");
    assert!(
        said.contains("left it as the backup held it") && !said.contains("lets nobody in"),
        "{said}"
    );

    let (ctx, grounds, heard) = machine("closing-theirs-empty", &[ENVELOPE], true, false);
    closed(&ctx, &grounds, &Scope::WholeStack).await;
    let said = heard.said().join("\n");
    assert!(
        said.contains("left it as the backup held it") && said.contains("lets nobody in"),
        "{said}"
    );
}

/// A link where the guard's file is goes, and what it leads to stays.
#[cfg(unix)]
#[tokio::test]
async fn a_link_in_the_place_of_the_envelope_is_taken_away_and_not_followed() {
    let (ctx, grounds, heard) = machine("closing-linked", &[ENVELOPE], false, true);
    let at = envelope(&grounds);
    let elsewhere = grounds.service("komga").join("elsewhere");
    assert!(std::fs::rename(&at, &elsewhere).is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, &at).is_ok());

    assert!(unlinked(&ctx, &grounds, &Scope::WholeStack).is_ok());
    closed(&ctx, &grounds, &alone(STREAM_GUARD)).await;

    assert!(std::fs::symlink_metadata(&at).is_err());
    assert!(elsewhere.exists());
    assert!(heard.said().join("\n").contains("lets nobody in until"));
}

/// The guard's own directory may be a link the operator made: it is followed, and what the guard
/// enforces is taken away where it lies.
#[cfg(unix)]
#[tokio::test]
async fn a_guard_whose_own_directory_the_operator_linked_is_emptied_where_it_lies() {
    let (ctx, grounds, heard) = machine("closing-own", &[ENVELOPE], false, true);
    let at = envelope(&grounds);
    let mounts = crate::test_support::state_apart();
    let (own, _) = grounds.kept(STREAM_GUARD, &mounts, ENVELOPE);
    let elsewhere = grounds.service("komga").join("elsewhere");
    assert!(std::fs::rename(&own, &elsewhere).is_ok());
    assert!(std::os::unix::fs::symlink(&elsewhere, &own).is_ok());
    assert!(at.exists());

    assert!(unlinked(&ctx, &grounds, &Scope::WholeStack).is_ok());
    closed(&ctx, &grounds, &Scope::WholeStack).await;

    assert!(!elsewhere.join(ENVELOPE).exists());
    assert!(own.is_symlink() && elsewhere.join("state").is_dir());
    assert!(heard.said().join("\n").contains("lets nobody in until"));
}

/// A directory on the way that is a link has the restore refused, naming it, where the restore
/// is of the guard and the guard is lemonfiber's to hand anything.
#[cfg(unix)]
#[tokio::test]
async fn a_linked_directory_on_the_way_refuses_the_restore_naming_it() {
    for (name, scope, theirs, refused) in [
        ("closing-way-whole", Scope::WholeStack, false, true),
        ("closing-way-alone", alone(STREAM_GUARD), false, true),
        ("closing-way-beside", alone("komga"), false, false),
        ("closing-way-theirs", Scope::WholeStack, true, false),
    ] {
        let (ctx, grounds, _) = machine(name, &[ENVELOPE], theirs, true);
        assert!(unlinked(&ctx, &grounds, &scope).is_ok(), "{name}");
        let at = envelope(&grounds);
        let state = at.parent().unwrap_or(&at);
        let elsewhere = grounds.service("komga").join("elsewhere");
        assert!(std::fs::rename(state, &elsewhere).is_ok());
        assert!(std::os::unix::fs::symlink(&elsewhere, state).is_ok());

        let refusal = unlinked(&ctx, &grounds, &scope).err();

        assert_eq!(refusal.is_some(), refused, "{name}");
        assert!(refusal
            .is_none_or(|one| one.code == GUARD_LINKED
                && one.summary.contains(&state.display().to_string())));
        assert!(at.exists(), "{name}");
    }
}

/// A guard whose envelope cannot be taken away is said to go on with it, and one that names
/// nothing it rebuilds is left as it is.
#[tokio::test]
async fn a_guard_that_cannot_be_closed_is_said_to_enforce_what_it_did() {
    let (ctx, grounds, heard) = machine("closing-stuck", &[ENVELOPE], false, false);
    assert!(std::fs::create_dir_all(envelope(&grounds).join("inside")).is_ok());
    closed(&ctx, &grounds, &alone(STREAM_GUARD)).await;
    let said = heard.said().join("\n");
    assert!(said.contains("could not be taken away"), "{said}");

    let (ctx, grounds, heard) = machine("closing-unnamed", &[], false, true);
    closed(&ctx, &grounds, &Scope::WholeStack).await;
    assert!(envelope(&grounds).exists());
    assert!(heard.said().is_empty());
}

#[tokio::test]
async fn a_setup_taken_over_brings_no_guard() {
    let (ctx, grounds, heard) = machine("closing-existing", &[ENVELOPE], false, true);
    let scope = Scope::Existing {
        project: "theirs".to_owned(),
        trees: Vec::new(),
    };
    closed(&ctx, &grounds, &scope).await;
    assert!(envelope(&grounds).exists() && heard.said().is_empty());
}

#[test]
fn a_guard_is_here_where_a_plugin_brings_one_or_nobody_can_say() {
    let (ctx, _, _) = machine("closing-guarded", &[ENVELOPE], false, true);
    assert!(guarded(&ctx));
    let kept = crate::app::plugins::kept_at(&ctx).unwrap_or_default();
    assert!(std::fs::write(&kept, "not a register").is_ok());
    assert!(guarded(&ctx));
    assert!(std::fs::remove_file(&kept).is_ok());
    assert!(!guarded(&ctx));
}
