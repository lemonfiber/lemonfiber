use super::{findings, UncategorisedCheck, CHECK, NO_CLIENT, UNREAD};
use crate::app::Ctx;
use crate::doctor::{Category, Check, Finding, Verdict};
use crate::seed::run::uncategorised::tests::{answering, mounting, naming, IMAGES_OWN};
use crate::seed::run::uncategorised::{Landing, Lands};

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

/// **A client that does not tell its folder is skipped by name, and one beside it that does
/// tell does not pass for both.**
#[test]
fn a_client_nothing_is_known_of_is_skipped_by_name_beside_one_that_passes() {
    let landing = |name: &str, lands: Lands| Landing {
        service: name.to_lowercase(),
        name: name.to_owned(),
        lands,
    };

    let findings = findings(vec![
        landing("qBittorrent", Lands::Beneath),
        landing("SABnzbd", Lands::Unknown("it is not answering".to_owned())),
    ]);

    let [told, untold] = findings.as_slice() else {
        unreachable!("one for each client: {findings:?}")
    };
    assert_eq!(told.service.as_deref(), Some("qbittorrent"));
    assert!(matches!(told.verdict, Verdict::Pass { note: None }));
    assert_eq!(untold.service.as_deref(), Some("sabnzbd"));
    assert!(
        matches!(&untold.verdict, Verdict::Skipped { reason }
            if reason.contains("SABnzbd") && reason.contains("it is not answering")),
        "{untold:?}"
    );
}

/// **Nothing passes where nothing is known**: a client that does not say, one the operator
/// runs themselves, and a stack that cannot be read.
#[tokio::test]
async fn a_folder_nobody_tells_is_skipped_and_never_passed() {
    let untold = answering("doctor-uncategorised-untold", naming(None), mounting(&[]));
    let mut theirs = untold.clone();
    theirs.settings.unmanaged = vec![("qbittorrent".to_owned(), "mine to run".to_owned())];
    let mut unread = untold.clone();
    unread.stack = crate::stack::Source::External(std::path::Path::new("/nowhere/at/all"));
    for (ctx, why) in [
        (untold, "nothing is known of qBittorrent"),
        (theirs, NO_CLIENT),
        (unread, UNREAD),
    ] {
        let findings = found(ctx).await;

        assert!(
            matches!(findings.as_slice(), [one]
                if matches!(&one.verdict, Verdict::Skipped { reason } if reason.contains(why))),
            "{findings:?}"
        );
    }
}
