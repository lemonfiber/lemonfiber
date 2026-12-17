use super::{holding, standing, unread};
use crate::instant::Instant;
use crate::journal::{Change, Kind};

/// A file library cleanup deleted is never put back: nothing keeps a copy of it.
#[test]
fn a_file_cleaned_out_is_never_put_back() {
    let cleaned = Change {
        at: Instant::from_seconds(1),
        operation: "cleanup".to_owned(),
        target: "radarr".to_owned(),
        kind: Kind::cleaned("/data/film.mkv"),
    };
    let refusal = standing(&cleaned, &[], &holding(&[]), &unread).refusal;
    assert!(
        refusal
            .as_ref()
            .is_some_and(|refusal| refusal.because.contains("nothing keeps a copy of it")),
        "{refusal:?}"
    );
}
