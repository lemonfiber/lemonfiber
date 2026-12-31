//! What a backup holds of a stream guard.

use crate::backup::Grounds;

/// A backup leaves out what a stream guard enforces, which a restore has handed to it again;
/// one the operator declared unmanaged keeps it in the backup, since nothing would hand it
/// that. A directory that then holds nothing to copy is named as empty and no damage.
#[test]
fn what_a_stream_guard_enforces_is_left_out_unless_the_guard_is_the_operators_own() {
    let env = crate::test_support::env_without_password("backup-guarding");
    let mut guard = crate::test_support::a_stream_guard(1);
    for placed in &mut guard.services {
        placed.fields.rebuilt = vec!["state/guard.json".to_owned(), "cache".to_owned()];
        placed.fields.mount = crate::test_support::state_apart();
    }
    let mut register = crate::plugin::Register::empty();
    assert!(register.record(guard).is_ok());
    assert!(std::fs::write(
        env.with_file_name(crate::config::paths::PLUGINS),
        register.to_json().unwrap_or_default()
    )
    .is_ok());
    let guard = crate::test_support::STREAM_GUARD;
    let kept = std::path::Path::new(guard).join("state/guard.json");
    for (unmanaged, left_out) in [
        (Vec::new(), true),
        (
            vec![(
                crate::test_support::STREAM_GUARD.to_owned(),
                "mine".to_owned(),
            )],
            false,
        ),
    ] {
        let ctx = crate::test_support::a_context()
            .settings(crate::config::Settings {
                env_file: Some(env.to_path_buf()),
                unmanaged,
                ..crate::config::Settings::default()
            })
            .build();
        let known = super::super::known(&ctx);
        let cache = (guard.to_owned(), "cache".to_owned());

        assert_eq!(super::super::rebuilt(&known).contains(&cache), left_out);
        let mounted = super::super::mounted(&known);
        assert_eq!(mounted.contains(&kept), left_out);

        let paths = crate::config::paths::Paths::rooted(
            std::path::Path::new("/home/op/.config"),
            std::path::Path::new("/home/op/.local/share"),
        );
        let theirs = std::path::Path::new("/srv/their-stack");
        for grounds in [Grounds::carried(&paths), Grounds::own(&paths, theirs)] {
            let whole = crate::backup::plan(
                &grounds.without(mounted.clone()),
                &crate::backup::Scope::WholeStack,
                &[],
            );
            let out: Vec<std::path::PathBuf> = whole
                .items
                .iter()
                .flat_map(|item| item.left_out.iter().map(|path| item.source.join(path)))
                .collect();
            let there = out
                .iter()
                .any(|path| path.ends_with(std::path::Path::new("mounts").join(&kept)));
            assert_eq!(there, left_out, "{out:?}");
        }
    }
}
