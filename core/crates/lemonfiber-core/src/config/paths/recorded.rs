//! Where what lemonfiber records over time is kept: the record of viewing and the
//! metrics, each a file a day, the dashboards generated from the stack, and the digest of the key the metrics are read with.

use std::path::PathBuf;

use super::{Paths, METRICS_RENDERER, STACK_LISTENER};

impl Paths {
    /// Where the record of viewing is kept: a file a day, and what the recorder keeps of
    /// itself.
    #[must_use]
    pub fn playback(&self) -> PathBuf {
        self.data.join("playback")
    }

    /// Where metrics are kept: a directory a target, each holding a file a day.
    #[must_use]
    pub fn metrics(&self) -> PathBuf {
        self.data.join("metrics")
    }

    /// Where the dashboards generated from the stack's definition are written, a file a
    /// dashboard, which a renderer is provisioned from.
    #[must_use]
    pub fn metrics_dashboards(&self) -> PathBuf {
        self.data.join("metrics-dashboards")
    }

    /// Where the digest of the key the metrics renderer reads the store with is kept.
    #[must_use]
    pub fn metrics_renderer(&self) -> PathBuf {
        self.config.join(METRICS_RENDERER)
    }

    /// Where the port and the address the stack's services reach the core at are kept.
    #[must_use]
    pub fn stack_listener(&self) -> PathBuf {
        self.config.join(STACK_LISTENER)
    }
}
