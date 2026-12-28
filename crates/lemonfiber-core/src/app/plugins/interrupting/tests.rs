use super::interruption;

#[test]
fn what_is_started_again_is_named_with_how_many_downloads_it_interrupts_and_no_title() {
    let services = ["guard".to_owned(), "client".to_owned()];
    let said = |downloads| interruption("more", &services, downloads);

    assert_eq!(said(0), "putting more on starts guard, client again");
    assert!(said(1).ends_with("which interrupts 1 download"));
    assert!(said(2).ends_with("which interrupts 2 downloads"));
}
