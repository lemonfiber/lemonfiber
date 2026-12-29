//! The metrics pipeline's own parts, with no stack behind them: an exporter's page read in
//! the Prometheus text format, one target's day file of samples written and read, and `PromQL`
//! evaluated over stored series.

pub mod day;
pub mod exposition;
pub mod labels;
pub mod query;
