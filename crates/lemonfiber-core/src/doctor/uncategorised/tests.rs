use super::{UncategorisedCheck, CHECK};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Finding, Verdict};
use crate::seed::run::uncategorised::tests::{answering, mounting, naming, IMAGES_OWN};

/// What the check finds over `ctx`, each filed under its one name.
async fn found(ctx: Ctx) -> Vec<Finding> {
    let check = UncategorisedCheck::new(ctx);
    assert_eq!(check.category(), Category::Services);
    let findings = check.run().await;
    assert!(findings.iter().all(|one| one.check == CHECK));
    findings
}

/// **A folder outside the data location passes with a note**, so nothing reads it as a fault,
/// and one beneath it passes with nothing to say.
#[tokio::test]
async fn a_folder_outside_the_data_is_a_note_and_no_fault() {
    for (name, folder, noted) in [
        ("doctor-uncategorised-outside", IMAGES_OWN, true),
        ("doctor-uncategorised-beneath", "/data/mine", false),
    ] {
        let findings = found(answering(name, naming(Some(folder)), mounting(&[]))).await;

        let [finding] = findings.as_slice() else {
            unreachable!("one client says where: {findings:?}")
        };
        let Verdict::Pass { note } = &finding.verdict else {
            unreachable!("no fault: {finding:?}")
        };
        assert_eq!(
            note.as_ref()
                .is_some_and(|note| note.contains("qBittorrent")
                    && note.contains(IMAGES_OWN)
                    && note.contains("/data/downloads/complete")),
            noted,
            "{finding:?}"
        );
        assert_eq!(note.is_some(), noted, "{finding:?}");
    }
}

/// **A client that does not tell its folder is not reported as putting anything beneath the
/// data location**, and neither is a stack that cannot be read.
#[tokio::test]
async fn a_folder_nobody_tells_is_skipped_and_never_passed() {
    let untold = answering("doctor-uncategorised-untold", naming(None), mounting(&[]));
    let mut unread = untold.clone();
    unread.stack = crate::stack::Source::External(std::path::Path::new("/nowhere/at/all"));
    for ctx in [untold, unread] {
        let findings = found(ctx).await;

        assert!(
            matches!(findings.as_slice(), [one]
                if matches!(&one.verdict, Verdict::Skipped { reason } if reason.contains("says"))),
            "{findings:?}"
        );
    }
}
