//! `server.connect` across its contract: one script run against a server in process and
//! through the contract, which must answer alike and be told alike.

use lemonfiber_ports::service::{Connecting, LetIn, LetInBy, OwnAccount};

use super::{connect, crosses_alike};

/// The account lemonfiber is to have.
fn ours() -> OwnAccount {
    OwnAccount {
        name: "lemonfiber-a1b2c3".to_owned(),
        password: "minted".to_owned(),
    }
}

/// Every operation of the capability, each answer written down.
async fn script<C: Connecting>(server: &C) -> Vec<String> {
    let signing_in = LetInBy::SigningIn {
        name: "owner".to_owned(),
        password: "theirs".to_owned(),
    };
    vec![
        format!("{:?}", server.who().await),
        format!("{:?}", server.guessing("12.4").await),
        format!("{:?}", server.ask_in().await),
        format!("{:?}", server.let_in(&LetInBy::Code {}, &ours()).await),
        format!("{:?}", server.let_in(&signing_in, &ours()).await),
        format!("{:?}", server.sees("/films", "a-film.mkv").await),
        format!("{:?}", server.leave("0a1b").await),
    ]
}

#[tokio::test]
async fn a_server_of_somebodys_own_answers_and_is_told_through_its_contract_as_in_process() {
    crosses_alike!(
        script,
        connect::Adapter,
        ["who", "guessing", "ask-in", "let-in", "let-in", "sees", "leave"]
    );
}

#[test]
fn no_password_is_written_where_what_lets_it_in_is() {
    let by = LetInBy::SigningIn {
        name: "owner".to_owned(),
        password: "theirs".to_owned(),
    };

    let written = format!("{by:?} {:?} {:?}", LetInBy::Code {}, ours());

    assert_eq!(
        written,
        "SigningIn Code OwnAccount { name: \"lemonfiber-a1b2c3\", .. }"
    );
}

#[test]
fn every_outcome_of_being_let_in_crosses_as_itself() {
    let outcomes = [
        LetIn::Made {
            id: "0a1b".to_owned(),
        },
        LetIn::Waiting {},
        LetIn::Lapsed {},
        LetIn::NotTheirs {},
        LetIn::NoAdministrator {},
        LetIn::NameTaken {},
    ];
    for outcome in outcomes {
        let crossed = serde_json::to_string(&outcome)
            .ok()
            .and_then(|written| serde_json::from_str::<LetIn>(&written).ok());
        assert_eq!(crossed, Some(outcome));
    }
}
