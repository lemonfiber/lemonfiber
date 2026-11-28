use super::Cause;

/// Every cause has a code of its own in the `ASKING` family, and every code of that family
/// is one cause's, so no cause is kept under another's code and no code is never kept.
#[test]
fn each_cause_is_one_code_of_the_asking_family_and_each_code_one_cause() {
    let codes: Vec<&str> = Cause::EVERY
        .iter()
        .map(|cause| cause.code().as_str())
        .collect();
    let family: Vec<&str> = crate::error::codes::every_declared()
        .into_iter()
        .map(|declared| declared.code().as_str())
        .filter(|code| code.starts_with("ASKING-"))
        .collect();
    assert_eq!(codes, family);
}
