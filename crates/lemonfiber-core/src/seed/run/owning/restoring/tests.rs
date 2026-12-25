use super::unrestored;
use crate::app::Ctx;
use crate::baseline::Baseline;
use crate::plugin::Installed;
use crate::seed::run::owning::{FIELD, UNDER};
use crate::test_support::{a_placed, an_installed};

/// The part whose state lives in its database.
const PART: &str = "part";

/// The sibling the part keeps its state in.
const DATABASE: &str = "database";

/// The sibling the database runs beside, and so the part through it.
const QUEUE: &str = "queue";

/// A part of another plugin.
const ELSEWHERE: &str = "elsewhere";

/// The plugin whose part joins its database, which runs beside its queue, and another
/// plugin bringing a part of its own.
fn installed() -> Vec<Installed> {
    let mut part = a_placed(PART, &[], Some(9000));
    part.fields.joins = vec![DATABASE.to_owned()];
    let mut database = a_placed(DATABASE, &[], None);
    database.fields.with = Some(QUEUE.to_owned());
    let queue = a_placed(QUEUE, &[], None);
    vec![
        an_installed("plugin", vec![part, database, queue]),
        an_installed("another", vec![a_placed(ELSEWHERE, &[], Some(9001))]),
    ]
}

/// A context whose baseline records each of `held` lemonfiber's under an install.
fn holding(name: &str, held: &[&str]) -> Ctx {
    let ctx = crate::app::fixtures::ctx_at(name);
    let mut baseline = Baseline::new();
    for service in held {
        baseline.record(service, FIELD, "ours", ctx.stamp());
        baseline.record(service, UNDER, "100", ctx.stamp());
    }
    crate::seed::run::save_baseline(&ctx, &baseline);
    ctx
}

/// Each of `services` the baseline at `ctx` still records anything of who holds it for.
fn recorded<'a>(ctx: &Ctx, services: &[&'a str]) -> Vec<&'a str> {
    let (baseline, _) = crate::seed::run::load_baseline(ctx).starting();
    services
        .iter()
        .copied()
        .filter(|one| {
            baseline.expected(one, FIELD).is_some() || baseline.expected(one, UNDER).is_some()
        })
        .collect()
}

#[test]
fn a_restore_of_a_part_or_a_sibling_it_keeps_state_in_forgets_who_holds_that_part_alone() {
    let all = [PART, QUEUE, ELSEWHERE];
    for (restored, left) in [
        (PART, vec![QUEUE, ELSEWHERE]),
        (DATABASE, vec![QUEUE, ELSEWHERE]),
        (QUEUE, vec![ELSEWHERE]),
        (ELSEWHERE, vec![PART, QUEUE]),
    ] {
        let ctx = holding(&format!("unrestored-{restored}"), &all);

        let forgotten = unrestored(&ctx, Some(&installed()), restored);

        assert!(forgotten.is_ok(), "{restored}");
        assert_eq!(recorded(&ctx, &all), left, "{restored}");
    }
}

#[test]
fn a_restore_with_what_is_installed_unknown_forgets_every_part_lemonfiber_holds() {
    let all = [PART, QUEUE, ELSEWHERE];
    let ctx = holding("unrestored-unknown", &all);

    let forgotten = unrestored(&ctx, None, DATABASE);

    assert!(forgotten.is_ok());
    assert_eq!(recorded(&ctx, &all), Vec::<&str>::new());
}

#[test]
fn a_restore_of_a_service_no_plugin_brings_forgets_its_own_record() {
    let ctx = holding("unrestored-unbrought", &["gone", PART]);

    let forgotten = unrestored(&ctx, Some(&installed()), "gone");

    assert!(forgotten.is_ok());
    assert_eq!(recorded(&ctx, &["gone", PART]), [PART]);
}

#[test]
fn a_rehearsed_restore_or_one_over_an_unreadable_baseline_forgets_nothing() {
    let rehearsed = holding("unrestored-rehearsed", &[PART]);
    let unread = crate::app::fixtures::ctx_at("unrestored-unread");
    let Some(path) = crate::app::targets::beside_env(&unread, crate::config::paths::BASELINE)
    else {
        unreachable!("the context keeps its environment file somewhere")
    };
    assert!(std::fs::create_dir_all(path.parent().unwrap_or(&path)).is_ok());
    assert!(std::fs::write(&path, "not a baseline").is_ok());

    let at_rehearsal = unrestored(&rehearsed.clone().rehearsing(), Some(&installed()), PART);
    let over_unread = unrestored(&unread, Some(&installed()), PART);

    assert!(at_rehearsal.is_ok() && over_unread.is_ok());
    assert_eq!(recorded(&rehearsed, &[PART]), [PART]);
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some("not a baseline")
    );
}

#[test]
fn a_restore_that_finds_nothing_to_forget_writes_nothing() {
    let ctx = crate::app::fixtures::ctx_at("unrestored-nothing");

    let forgotten = unrestored(&ctx, Some(&installed()), PART);

    assert!(forgotten.is_ok());
    let kept = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE);
    assert!(kept.is_some_and(|path| !path.exists()));
}

#[cfg(unix)]
#[test]
fn a_restore_whose_record_cannot_be_written_says_so() {
    use std::os::unix::fs::PermissionsExt as _;
    let ctx = holding("unrestored-unwritable", &[PART]);
    let Some(directory) = crate::app::targets::beside_env(&ctx, crate::config::paths::BASELINE)
        .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
    else {
        unreachable!("the context keeps its environment file somewhere")
    };
    let _restored = Writable(directory.clone());
    assert!(std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o555)).is_ok());

    let forgotten = unrestored(&ctx, Some(&installed()), PART);

    assert!(forgotten.is_err());
}

/// A directory made writable again when this is dropped, whichever way the test ends.
#[cfg(unix)]
struct Writable(std::path::PathBuf);

#[cfg(unix)]
impl Drop for Writable {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}
