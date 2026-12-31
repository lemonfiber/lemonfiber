use super::{RenamedCheck, CHECK};
use crate::app::project::Misnamed;
use crate::doctor::{Category, Check, Verdict};

#[tokio::test]
async fn every_service_told_the_name_passes() {
    let check = RenamedCheck::new(Vec::new());

    let findings = check.run().await;

    assert_eq!(check.category(), Category::Services);
    assert!(
        matches!(findings.as_slice(), [one]
            if one.check == CHECK && one.verdict == Verdict::Pass { note: None }),
        "{findings:?}"
    );
}

#[tokio::test]
async fn each_service_that_refuses_the_name_is_named_with_the_address_and_the_command() {
    let findings = RenamedCheck::new(vec![Misnamed {
        service: "komga".to_owned(),
        refused: "den.local:25600".to_owned(),
    }])
    .run()
    .await;

    assert!(
        matches!(findings.as_slice(), [one] if matches!(&one.verdict, Verdict::Warn(problem)
            if problem.meaning.contains("komga at den.local:25600")
                && problem.remedies.iter().any(|one| one.detail.as_deref() == Some("lemonfiber up")))),
        "{findings:?}"
    );
}
