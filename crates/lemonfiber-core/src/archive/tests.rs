use super::{Fault, Space};

#[test]
fn a_capture_fits_only_when_the_headroom_is_left_over() {
    let space = Space {
        needed: 100,
        available: 250,
    };
    assert!(space.fits(150), "250 holds 100 with 150 to spare");
    assert!(!space.fits(151), "250 cannot hold 100 and 151 more");
}

#[test]
fn a_headroom_that_would_overflow_does_not_wrap_into_fitting() {
    // needed + headroom must saturate rather than wrap past the available
    // figure and read as room where there is none: a gigantic estimate on a
    // small disk does not fit, however large the headroom added to it.
    let space = Space {
        needed: u64::MAX,
        available: 1_000,
    };
    assert!(!space.fits(1));
}

#[test]
fn a_fault_keeps_the_platforms_own_words() {
    assert_eq!(Fault::new("disk full").message, "disk full");
}

/// A reader that stages nothing, keeping what it was asked to do in order.
struct Unstaged(std::sync::Mutex<Vec<&'static str>>);

#[async_trait::async_trait]
impl super::Reader for Unstaged {
    async fn read_manifest(
        &self,
        _src: &std::path::Path,
    ) -> Result<crate::backup::Manifest, Fault> {
        Err(Fault::new("not asked"))
    }

    async fn extract(
        &self,
        _src: &std::path::Path,
        _targets: &[(String, std::path::PathBuf)],
        _meter: std::sync::Arc<dyn crate::copying::Meter>,
    ) -> Result<(), Fault> {
        if let Ok(mut done) = self.0.lock() {
            done.push("extracted");
        }
        Ok(())
    }
}

#[tokio::test]
async fn a_reader_that_stages_nothing_runs_what_comes_first_before_it_unpacks_or_instead() {
    use super::Reader as _;
    for (fails, said) in [(false, vec!["ready", "extracted"]), (true, vec!["ready"])] {
        let reader = std::sync::Arc::new(Unstaged(std::sync::Mutex::new(Vec::new())));
        let kept = std::sync::Arc::clone(&reader);
        let ready: super::Ready = Box::new(move |_| {
            if let Ok(mut done) = kept.0.lock() {
                done.push("ready");
            }
            if fails {
                Err(Fault::new("not ready"))
            } else {
                Ok(())
            }
        });
        let meter = crate::app::fixtures::unkept().begin(
            crate::copying::What::Restore,
            crate::backup::Scope::WholeStack,
            0,
            Vec::new(),
        );

        let unpacked = reader
            .extract_when(
                std::path::Path::new("a.tar.gz"),
                &[],
                meter as std::sync::Arc<dyn crate::copying::Meter>,
                ready,
            )
            .await;

        assert_eq!(unpacked.is_err(), fails);
        let done = reader.0.lock().map(|done| done.clone()).unwrap_or_default();
        assert_eq!(done, said);
    }
}

#[test]
fn a_fault_is_committed_only_once_marked() {
    let fault = Fault::new("disk full");
    assert!(!fault.committed);
    assert!(fault.once_committed().committed);
    let refused = Fault::refused(&std::path::Path::new("services").join("radarr"), "outside");
    assert_eq!(refused.refused.as_deref(), Some("services/radarr"));
    assert!(!refused.committed);
    assert!(!refused.writing);
    assert!(Fault::new("disk full").while_writing().writing);
}
