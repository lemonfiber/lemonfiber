//! Which paths are the doors a renderer reads the metrics store at.

use super::{INSTANT, LABELS, QUERY, RANGE, SERIES, reads_the_store};

#[test]
fn each_read_of_the_store_is_a_door_and_a_label_is_named_in_one_segment() {
    for path in [
        INSTANT,
        RANGE,
        LABELS,
        SERIES,
        "/api/metrics/query/api/v1/label/job/values",
        "/api/metrics/query/api/v1/label/U__j_6f_b/values",
        "/api/metrics/query/api/v1/label/%FF/values",
    ] {
        assert!(reads_the_store(path), "{path}");
    }
    for path in [
        QUERY,
        "/api/metrics/query/api/v1/label//values",
        "/api/metrics/query/api/v1/label/a/b/values",
        "/api/metrics/query/api/v1/label/job",
        "/api/metrics/query/api/v1/query/",
        "/api/metrics/query/api/v1/metadata",
        "/api/metrics",
    ] {
        assert!(!reads_the_store(path), "{path}");
    }
}
