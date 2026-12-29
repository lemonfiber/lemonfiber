use super::OncePassword;

#[test]
fn a_debug_print_holds_no_password() {
    let password = OncePassword::shown("the-new-one");
    assert_eq!(password.as_str(), "the-new-one");
    assert!(!format!("{password:?}").contains("the-new-one"));
}
