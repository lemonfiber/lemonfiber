use super::interruption;

#[test]
fn an_install_names_what_it_starts_again_and_each_download_it_interrupts() {
    let services = ["guard".to_owned(), "client".to_owned()];

    assert_eq!(
        interruption("more", &services, &[]),
        "installing more starts guard and client again, to put it on a network with more"
    );
    assert!(interruption(
        "more",
        &services,
        &["a film".to_owned(), "an album".to_owned()]
    )
    .ends_with("which interrupts what is downloading: a film, an album"));
}
