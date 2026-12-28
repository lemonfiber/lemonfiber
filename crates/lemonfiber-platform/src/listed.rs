//! An access list on a file, as the kernel keeps one.

use std::path::Path;

/// The user the list gives a right of their own.
const READER: u32 = 1234;

/// What the list says of an entry that names nobody.
const NOBODY: u32 = u32::MAX;

/// The entries of the list, as what each is about, its rights and whom it names: the owner,
/// one user more, the group, the most any but the owner has, and everybody else.
const ENTRIES: [(u16, u16, u32); 5] = [
    (0x01, 0o6, NOBODY),
    (0x02, 0o4, READER),
    (0x04, 0o0, NOBODY),
    (0x10, 0o4, NOBODY),
    (0x20, 0o0, NOBODY),
];

/// Give the file or directory at `at` an access list.
///
/// # Errors
///
/// What the platform said where it keeps none there.
pub fn give(at: &Path) -> std::io::Result<()> {
    let mut list = 2_u32.to_le_bytes().to_vec();
    for (about, rights, whom) in ENTRIES {
        list.extend(about.to_le_bytes());
        list.extend(rights.to_le_bytes());
        list.extend(whom.to_le_bytes());
    }
    let new = rustix::fs::XattrFlags::empty();
    Ok(rustix::fs::setxattr(
        at,
        "system.posix_acl_access",
        &list,
        new,
    )?)
}
