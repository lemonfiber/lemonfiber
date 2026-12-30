//! What a change of a setting by root comes to where the settings file leads elsewhere.

use std::os::unix::fs::{chown, lchown, symlink, MetadataExt as _, PermissionsExt as _};
use std::path::Path;

use crate::config::store::{read, set};
use lemonfiber_fixtures::scratch::Scratch;

/// The user and group the configuration belongs to.
const OPERATOR: (u32, u32) = (1000, 1001);

/// A way one name leads to another file: what makes it.
type Lead = fn(&Path, &Path) -> std::io::Result<()>;

/// A link at `at` to `to`.
fn symbolic(to: &Path, at: &Path) -> std::io::Result<()> {
    symlink(to, at)
}

/// A second name at `at` of the file `to`.
fn hard(to: &Path, at: &Path) -> std::io::Result<()> {
    std::fs::hard_link(to, at)
}

/// The directory `home` of the operator's in `dir`, beside the file `outside` that only the
/// writer reads, and whether the writer is root.
fn laid_out(dir: &Path) -> (std::path::PathBuf, std::path::PathBuf, bool) {
    let (home, outside) = (dir.join("home"), dir.join("outside"));
    assert!(std::fs::create_dir_all(&home).is_ok());
    assert!(std::fs::write(&outside, "root:not-the-operators\n").is_ok());
    let closed = std::fs::Permissions::from_mode(0o600);
    assert!(std::fs::set_permissions(&outside, closed).is_ok());
    let as_root = std::fs::metadata(&outside).is_ok_and(|found| found.uid() == 0);
    if as_root {
        assert!(chown(&home, Some(OPERATOR.0), Some(OPERATOR.1)).is_ok());
    }
    (home, outside, as_root)
}

/// Whether the plain file `at` holds what only root could read and belongs to the operator.
fn handed(at: &Path) -> bool {
    std::fs::symlink_metadata(at).is_ok_and(|found| found.is_file() && found.uid() == OPERATOR.0)
        && std::fs::read_to_string(at).is_ok_and(|held| held.contains("not-the-operators"))
}

/// Read and change the settings file once `lead` made it lead to a file only the writer reads,
/// and hold root to refusing both with nothing of that file handed to the operator.
fn taken_from(name: &str, lead: Lead) {
    let dir = Scratch::unmade(name);
    let (home, outside, as_root) = laid_out(&dir);
    let env = home.join(".env");
    assert!(lead(&outside, &env).is_ok());
    let link = std::fs::symlink_metadata(&env).is_ok_and(|found| found.is_symlink());
    if as_root && link {
        assert!(lchown(&env, Some(OPERATOR.0), Some(OPERATOR.1)).is_ok());
    }

    let looked = read(&env);
    let changed = set(&env, "TZ", "UTC");

    assert!(!handed(&env), "the operator was given root's file");
    assert_eq!(looked.is_ok(), !as_root, "{looked:?}");
    assert_eq!(changed.is_ok(), !as_root, "{changed:?}");
    assert_eq!(
        std::fs::read_to_string(&outside).ok().as_deref(),
        Some("root:not-the-operators\n")
    );
}

/// Run by root, a settings file the operator made a link to a file of root's is refused, and
/// nothing of that file reaches one of the operator's.
#[test]
fn a_change_by_root_takes_nothing_through_a_link_in_place_of_the_settings_file() {
    taken_from("symbolic", symbolic);
}

/// Run by root, a settings file that is a second name of a file of root's is refused, and
/// nothing of that file reaches one of the operator's.
#[test]
fn a_change_by_root_takes_nothing_through_a_second_name_of_a_file_of_roots() {
    taken_from("hard", hard);
}
