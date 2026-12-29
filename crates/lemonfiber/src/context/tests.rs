use std::path::PathBuf;

use super::Roots;

/// Each directory a run was given is named by its flag, one a shell would split in quotes,
/// and none that was not given.
#[test]
fn the_directories_a_run_was_given_are_named_as_a_shell_takes_them() {
    let given = Roots {
        config: Some(PathBuf::from("/srv/config")),
        data: None,
        stack: Some(PathBuf::from("/srv/my stack")),
    };
    assert_eq!(
        given.flags(),
        "--config-dir /srv/config --stack-dir \"/srv/my stack\" "
    );

    let none = Roots {
        config: None,
        data: None,
        stack: None,
    };
    assert_eq!(none.flags(), "");
}
