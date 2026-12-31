use std::path::PathBuf;
use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;

use super::{closed, guarded};
use crate::app::Ctx;
use crate::backup::{Grounds, Scope};
use crate::config::paths::Paths;
use crate::test_support::STREAM_GUARD;

/// Where the guard keeps what it enforces, beneath its configuration directory.
const ENVELOPE: &str = "state/guard.json";

/// A machine with a guard, whose manifest says it rebuilds `rebuilt`, and another service that
/// rebuilds a cache; the guard declared unmanaged by the settings the restore put back where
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
    grounds.service(STREAM_GUARD).join(ENVELOPE)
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
