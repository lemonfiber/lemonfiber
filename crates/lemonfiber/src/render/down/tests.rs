use lemonfiber_core::model::Down;

fn down(restarting: bool, because: Option<&str>, said: &[&str]) -> Down {
    Down {
        service: "server".to_owned(),
        name: "The server".to_owned(),
        restarting,
        said: said.iter().map(|line| (*line).to_owned()).collect(),
        because: because.map(str::to_owned),
    }
}

#[test]
fn each_service_that_did_not_stay_up_is_said_with_why_and_its_last_words() {
    let services = [
        down(
            true,
            Some("only 1 GiB is free at /srv"),
            &["no room", "bye"],
        ),
        down(false, None, &[]),
    ];

    assert_eq!(
        super::down(&services).text(),
        "\nThe server keeps restarting and is not usable.\n\
         \x20 The disk may be why: only 1 GiB is free at /srv.\n\
         \x20 The last it wrote:\n\
         \x20   no room\n\
         \x20   bye\n\
         \n\
         The server stopped with an error and is not running.\n"
    );
    assert_eq!(super::down(&[]).text(), "");
}
