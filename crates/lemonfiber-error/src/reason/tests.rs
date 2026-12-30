use super::{Reason, Recorded};

/// Two services, each with why it did not come up, the first quoting two lines.
fn both() -> Reason {
    Reason::all([
        Reason::quoting("it is unhealthy", vec!["one".to_owned(), "two".to_owned()])
            .led_by("server: "),
        Reason::from("it has no container").led_by("reader: "),
    ])
}

/// **The operator is told the lines after the reason that quotes them, and anybody else every
/// reason and no line.**
#[test]
fn every_reason_is_told_to_anybody_and_the_lines_to_the_operator() {
    let both = both();

    assert_eq!(
        both.to_the_operator(),
        "server: it is unhealthy, and it last said: one | two; reader: it has no container"
    );
    assert_eq!(
        both.why(),
        "server: it is unhealthy; reader: it has no container"
    );
    assert_eq!(both.lines(), ["one", "two"]);
    let told = both.clone().without_lines();
    assert_eq!(told.to_the_operator(), both.why());
    assert!(told.lines().is_empty());
}

/// Written out it is one text, the operator's.
#[test]
fn it_is_written_as_the_text_the_operator_is_told() {
    let both = both();

    assert_eq!(
        serde_json::to_value(&both).ok(),
        Some(serde_json::json!(both.to_the_operator()))
    );
    let mut generator = schemars::SchemaGenerator::default();
    assert_eq!(
        generator.subschema_for::<Reason>(),
        generator.subschema_for::<String>()
    );
}

/// **A record keeps the lines apart**, so what is read back can still be told without them.
#[test]
fn a_record_keeps_the_reason_and_the_lines_apart() {
    let written = serde_json::to_string(&Recorded::from(both())).unwrap_or_default();

    let read: Option<Recorded> = serde_json::from_str(&written).ok();

    assert_eq!(read.map(Reason::from), Some(both()));
}

#[test]
fn every_word_of_it_can_be_said_otherwise() {
    let loud = both().worded(&|words| words.to_uppercase());

    assert_eq!(loud.lines(), ["ONE", "TWO"]);
    assert!(loud.why().starts_with("SERVER: IT IS UNHEALTHY"));
    assert_eq!(Reason::all([]).led_by("nothing").why(), "");
}

/// **What is said after a reason stands before the lines it quotes**, so taking the lines away
/// takes no word of it.
#[test]
fn what_follows_a_reason_stands_before_the_lines_it_quotes() {
    let told = both().followed_by("; start it again");

    assert!(told
        .to_the_operator()
        .ends_with("reader: it has no container; start it again"));
    let quoting = Reason::quoting("it fell", vec!["one".to_owned()]).followed_by("; start it");
    assert_eq!(quoting.why(), "it fell; start it");
    assert_eq!(
        quoting.to_the_operator(),
        "it fell; start it, and it last said: one"
    );
    assert_eq!(Reason::from(&"why".to_owned()).why(), "why");
}
