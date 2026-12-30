use super::{as_adapter, handed_over_whole, lent_whole, owner, running_as, HANDED_TO};

#[test]
fn an_adapter_runs_as_the_owner_of_what_lemonfiber_writes_and_never_as_root() {
    assert_eq!(as_adapter((1001, 121)), (1001, 121));
    assert_eq!(as_adapter((1000, 1000)), (1000, 1000));
    assert_eq!(as_adapter((0, 0)), HANDED_TO);
    assert_eq!(as_adapter((0, 1001)), HANDED_TO);
    assert_eq!(HANDED_TO, (1000, 1000));
}

#[test]
fn a_stack_written_by_its_operator_runs_its_adapters_as_them() {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("adapting-owner");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(std::fs::create_dir_all(&dir).is_ok());

    let operator = owner(&dir);
    assert!(operator.is_some());
    assert_eq!(running_as(&dir), operator.map(as_adapter));
    assert_eq!(running_as(&dir.join("nowhere")), None);
}

#[test]
fn a_whole_tree_is_handed_over_without_following_a_link_out_of_it() {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("adapting-whole");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let lent = dir.join("lent");
    assert!(std::fs::create_dir_all(lent.join("deeper")).is_ok());
    assert!(std::fs::write(lent.join("lemonfiber.key"), "key").is_ok());
    assert!(std::fs::write(lent.join("deeper/upstream.json"), "{}").is_ok());
    let outside = dir.join("outside");
    assert!(std::fs::write(&outside, "not the adapter's").is_ok());
    #[cfg(unix)]
    assert!(std::os::unix::fs::symlink(&outside, lent.join("out")).is_ok());

    let operator = owner(&lent);
    assert!(operator.is_some());
    let Some(operator) = operator else {
        return;
    };
    assert_eq!(handed_over_whole(&lent, operator), Ok(()));
    for beneath in [
        "",
        "lemonfiber.key",
        "deeper",
        "deeper/upstream.json",
        "out",
    ] {
        assert_eq!(owner(&lent.join(beneath)), Some(operator), "{beneath}");
    }
    assert!(handed_over_whole(&dir.join("nowhere"), operator).is_err());
}

/// A stack directory root owns runs its adapters as the fallback user.
#[cfg(unix)]
#[test]
fn a_stack_root_owns_runs_its_adapters_as_the_fallback_user() {
    let rooted = std::path::Path::new("/");

    assert_eq!(owner(rooted).map(|(uid, _)| uid), Some(0));
    assert_eq!(running_as(rooted), Some(HANDED_TO));
}

/// A throwaway copy goes to whoever runs with it where root made it, and is left where
/// anybody else did.
#[test]
fn a_throwaway_copy_is_given_only_where_root_made_it() {
    let dir = lemonfiber_fixtures::scratch::Scratch::new("adapting-lent");
    let nowhere = dir.join("nowhere");
    let us = owner(dir.path()).unwrap_or_default();

    assert_eq!(lent_whole(&nowhere, None, us), Ok(()));
    assert_eq!(lent_whole(&nowhere, Some((1000, 0)), us), Ok(()));
    assert!(lent_whole(&nowhere, Some((0, 0)), us).is_err());
    assert_eq!(lent_whole(dir.path(), Some((0, 0)), us), Ok(()));
}

/// A tree with a directory whose entries cannot be read is not handed over whole, and says
/// which.
#[cfg(unix)]
#[test]
fn a_tree_that_cannot_be_read_says_where() {
    use std::os::unix::fs::PermissionsExt as _;
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named("adapting-unread");
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let closed = dir.join("closed");
    assert!(std::fs::create_dir_all(closed.join("inside")).is_ok());
    let operator = owner(&closed);
    assert!(operator.is_some());
    let Some(operator) = operator else {
        return;
    };
    assert!(std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).is_ok());

    let handed = handed_over_whole(&closed, operator);

    let _ = std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o755));
    if operator.0 == 0 {
        assert_eq!(handed, Ok(()));
    } else {
        assert!(
            handed
                .as_ref()
                .is_err_and(|why| why.contains("closed could not be handed to")),
            "{handed:?}"
        );
    }
}
