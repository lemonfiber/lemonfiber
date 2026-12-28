use super::{AddressesCheck, CHECK};
use crate::doctor::{Category, Check, Verdict};

#[tokio::test]
async fn every_address_named_being_one_passes() {
    let check = AddressesCheck::new(Vec::new());

    let findings = check.run().await;

    assert_eq!(check.category(), Category::Services);
    assert!(
        matches!(findings.as_slice(), [one]
            if one.check == CHECK && one.verdict == Verdict::Pass { note: None }),
        "{findings:?}"
    );
}

#[tokio::test]
async fn each_entry_that_is_no_address_is_warned_of_with_its_setting() {
    let findings = AddressesCheck::new(vec![(
        "comics:hosts".to_owned(),
        vec!["http://home".to_owned(), "a b".to_owned()],
    )])
    .run()
    .await;

    assert!(
        matches!(findings.as_slice(), [one] if matches!(&one.verdict, Verdict::Warn(problem)
            if problem.meaning.starts_with("comics:hosts names http://home, a b. "))),
        "{findings:?}"
    );
}
