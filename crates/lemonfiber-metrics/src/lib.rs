//! The metrics pipeline's own parts, with no stack behind them: an exporter's page read in
//! the Prometheus text format, and one target's day file of samples written and read.

pub mod day;
pub mod exposition;
pub mod labels;
