//! What a surface asks of the core for itself.

use super::{Exporting, Fetching, Polled};

/// What a surface asks of the core for itself: what it composes its routes from, the
/// reads its streams poll, the events it hands on, what it does on a timer, the bytes it
/// hands over as they are, and the export its log viewer writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Surfacing {
    /// What the web API composes its routes and its answers from.
    Standing,
    /// The same, with each action this machine is not set up for, which asks the engine.
    Weighed,
    /// A read a stream polls.
    Polled(Polled),
    /// Hand on an event a service posted, with the key it presented.
    Told(crate::notify::events::Telling),
    /// Answer a query of the metrics store the renderer asked, with the key it presented.
    Query(Box<crate::automations::metrics_query::Asked>),
    /// Close the live streams whose passes lapsed unrenewed.
    Untune,
    /// Read bytes to hand over as they are: a picture, a kept support bundle.
    Fetch(Fetching),
    /// Write what the log viewer shows into a file of its own, redacted as a support
    /// bundle is.
    Export(Exporting),
    /// The operator's dashboard gathered for the run serving the web surface, owing
    /// each new alert's wake-ups and deliveries.
    Gather {
        /// Whether every reading is taken afresh rather than as it falls due.
        now: bool,
    },
    /// The dashboard gathered for a look at it, owing nobody anything.
    Glance {
        /// Whether every reading is taken afresh rather than as it falls due.
        now: bool,
    },
}
