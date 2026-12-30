use super::OncePassword;

#[test]
fn a_debug_print_holds_no_password() {
    let given = lemonfiber_fixtures::passwords::a_password();
    let password = OncePassword::shown(&given);
    assert_eq!(password.as_str(), given.as_str());
    assert!(!format!("{password:?}").contains(&given));
}
