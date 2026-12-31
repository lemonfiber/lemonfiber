use lemonfiber_core::model::{Down, Fell};

fn down(how: Fell, because: Option<&str>, said: &[&str]) -> Down {
    Down {
        service: "server".to_owned(),
        name: "The server".to_owned(),
        how,
        said: said.iter().map(|line| (*line).to_owned()).collect(),
        because: because.map(str::to_owned),
    }
}

#[test]
fn each_service_that_did_not_stay_up_is_said_with_why_and_its_last_words() {
    let services = [
        down(
            Fell::KeepsRestarting,
            Some("only 1 GiB is free at /srv"),
            &["no room", "bye"],
        ),
        down(Fell::Stopped, None, &[]),
        down(Fell::Undecided, None, &["loading"]),
    ];

    assert_eq!(
        super::down(&services).text(),
        "\nThe server keeps restarting and is not usable.\n\
         \x20 The disk may be why: only 1 GiB is free at /srv.\n\
         \x20 The last it wrote:\n\
         \x20   no room\n\
         \x20   bye\n\
         \n\
         The server failed and is not running.\n\
         \n\
         The server had not yet stayed up when the wait for it ended.\n\
         \x20 The last it wrote:\n\
         \x20   loading"
    );
    assert_eq!(super::down(&[]).text(), "");
}
