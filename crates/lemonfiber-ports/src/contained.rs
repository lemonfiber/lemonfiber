//! Which container this process runs in, read off its own mount table.

/// Where a Linux process reads its own mount table.
pub const MOUNT_TABLE: &str = "/proc/self/mountinfo";

/// The files an engine bind-mounts into every container from that container's own
/// directory.
const ENGINE_WRITTEN: &[&str] = &["/etc/hostname", "/etc/hosts", "/etc/resolv.conf"];

/// How long an engine's container identifier is, in hexadecimal digits.
const IDENTIFIER: usize = 64;

/// The container this process runs in, from the text of `/proc/self/mountinfo`.
///
/// Nothing where none of the files an engine writes is mounted from a directory named
/// after a container, which is every machine that is not a container — a host's own
/// `/etc/hostname` is a file on its root filesystem rather than a mount.
#[must_use]
pub fn container(mountinfo: &str) -> Option<String> {
    mountinfo.lines().find_map(|line| {
        let mut fields = line.split(' ');
        let root = fields.nth(3)?;
        let point = fields.next()?;
        ENGINE_WRITTEN
            .contains(&point)
            .then(|| identified(root))
            .flatten()
    })
}

/// The container identifier a mount's root names, where it names one.
///
/// An identifier counts only directly under a directory whose name ends in
/// `containers`, which is where every engine keeps them: Docker's `containers/<id>`
/// and Podman's `overlay-containers/<id>`. Sixty-four hexadecimal digits anywhere
/// else in a path is a coincidence rather than a container.
fn identified(root: &str) -> Option<String> {
    let parts: Vec<&str> = root.split('/').collect();
    parts.windows(2).find_map(|pair| match pair {
        [parent, id] if parent.ends_with("containers") && is_identifier(id) => {
            Some((*id).to_owned())
        }
        _ => None,
    })
}

/// Whether a name is shaped like an engine's container identifier.
fn is_identifier(name: &str) -> bool {
    name.len() == IDENTIFIER && name.bytes().all(|byte| byte.is_ascii_hexdigit())
}
