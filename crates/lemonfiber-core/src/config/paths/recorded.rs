//! Where what lemonfiber records over time is kept: the record of viewing and the
//! metrics, each a file a day, the dashboards generated from the stack, the digest of the key the
//! metrics are read with, the volumes nobody named and what the last start left out.

use std::path::PathBuf;

use super::{LEFT_OUT, METRICS_RENDERER, NAMELESS_VOLUMES, Paths, STACK_LISTENER};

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

    /// The record of which volume without a name held which service's files, and where they went.
    #[must_use]
    pub fn nameless_volumes(&self) -> PathBuf {
        self.config.join(NAMELESS_VOLUMES)
    }

    /// The record of what the last start left out, or left as it was.
    #[must_use]
    pub fn left_out(&self) -> PathBuf {
        self.config.join(LEFT_OUT)
    }
}
