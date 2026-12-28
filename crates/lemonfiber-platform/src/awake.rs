//! How long this machine has been awake, where the system answers without a program run.

/// The whole seconds this machine has been awake since it started, the time it was
/// suspended left out.
#[cfg(target_os = "linux")]
#[must_use]
pub fn seconds() -> Option<u64> {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    u64::try_from(now.tv_sec).ok()
}

/// Nothing: this system has no such clock a safe call reads.
#[cfg(not(target_os = "linux"))]
#[must_use]
pub const fn seconds() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests;
