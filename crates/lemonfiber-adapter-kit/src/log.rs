//! The adapter's log: the one place of the kit that writes to its process's error stream.

/// `line` in the adapter's log.
pub(crate) fn told(line: &str) {
    eprintln!("{line}");
}
