use std::sync::{Arc, Mutex};

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::service::Failure;
use serde_json::Value;

use super::{adapter, asked, asking, withholding, Told};
use crate::client::{Bounds, Contracted};
use crate::wire::Kind;
use crate::Handed;

async fn handing(answer: Answer) -> (Result<(), Failure>, Arc<Told>) {
    let (_, client, told) = adapter(answer);
    let answered = client
        .call(
            &asking("download.usenet", "set_provider", Bounds::STANDARD),
            &"someone",
        )
        .await;
    (answered, told)
}

#[tokio::test]
async fn what_an_adapter_says_of_a_secret_it_was_handed_is_left_out_unless_it_is_its_own_words() {
    for (own_words, is_said) in [(None, false), (Some(false), false), (Some(true), true)] {
        let mut body = serde_json::json!({ "type": Kind::Refused, "detail": "the-password" });
        if let (Some(own_words), Some(fields)) = (own_words, body.as_object_mut()) {
            fields.insert("own_words".to_owned(), own_words.into());
        }
        let refusal = Answer::served(500, "application/problem+json", body.to_string());
        let (answered, _) = handing(refusal.clone()).await;
        assert!(matches!(answered, Err(Failure::Refused { .. })));
        assert_eq!(format!("{answered:?}").contains("the-password"), is_said);
        let (_, client, _) = adapter(refusal);
        let elsewhere: Result<Value, Failure> = asked(&client).await;
        assert!(format!("{elsewhere:?}").contains("the-password"));
    }
}

#[tokio::test]
async fn an_answer_that_did_not_read_is_not_quoted_where_a_secret_was_handed_over() {
    let (answered, told) = handing(Answer::reply(200, "\"the-password\"")).await;
    assert!(matches!(&answered, Err(Failure::Refused { detail, .. })
        if detail.contains("line 1") && !detail.contains("the-password")));
    let told = told.0.lock().map(|told| told.join(" ")).unwrap_or_default();
    assert!(
        told.contains("line 1") && !told.contains("the-password"),
        "{told}"
    );
}

/// Takes one password out of whatever it is told, and keeps what was handed over.
#[derive(Default)]
struct Kept(Mutex<Vec<String>>);

impl crate::Withholding for Kept {
    fn withhold(&self, words: Vec<&mut String>) -> bool {
        let mut is_any = false;
        for word in words {
            is_any |= word.contains("the-password");
            *word = word.replace("the-password", "<withheld>");
        }
        is_any
    }

    fn handed(&self, values: Vec<Handed<'_>>) {
        if let Ok(mut kept) = self.0.lock() {
            kept.extend(values.into_iter().map(|value| match value {
                Handed::Secret(text) => format!("secret {text}"),
                Handed::Doubted(text) => format!("doubted {text}"),
            }));
        }
    }
}

#[tokio::test]
async fn what_an_answer_says_is_withheld_before_it_is_read_and_what_it_holds_is_not() {
    let answer = r#"{"name":"the-password","made_tomorrow":"no to the-password"}"#;
    let (_, client, _) = withholding(Answer::reply(200, answer), Arc::new(Kept::default()));
    assert_eq!(
        asked::<Value>(&client).await.ok(),
        Some(serde_json::json!({
            "name": "the-password",
            "made_tomorrow": "no to <withheld>",
        }))
    );
    let (_, client, _) = adapter(Answer::reply(200, answer));
    assert_eq!(
        asked::<Value>(&client).await.ok(),
        serde_json::from_str(answer).ok()
    );
}

#[tokio::test]
async fn an_answer_with_no_words_is_read_as_it_was_given() {
    for (answer, read) in [("7", serde_json::json!(7)), ("[]", serde_json::json!([]))] {
        let (_, client, told) = withholding(Answer::reply(200, answer), Arc::new(Kept::default()));
        assert_eq!(asked::<Value>(&client).await.ok(), Some(read));
        assert_eq!(told.count(), 0);
    }
    let (_, client, told) = withholding(Answer::reply(200, "<html>"), Arc::new(Kept::default()));
    let unread: Result<Value, Failure> = asked(&client).await;
    assert!(matches!(unread, Err(Failure::Refused { .. })));
    assert_eq!(told.count(), 1);
}

#[tokio::test]
async fn what_a_refusal_says_is_withheld_but_for_the_adapters_own_words() {
    for (own_words, is_said) in [(false, false), (true, true)] {
        let body = serde_json::json!({
            "type": Kind::Refused, "detail": "no to the-password", "own_words": own_words,
        });
        let answer = Answer::served(500, "application/problem+json", body.to_string());
        let (_, client, _) = withholding(answer, Arc::new(Kept::default()));
        let refused: Result<Value, Failure> = asked(&client).await;
        let said = format!("{refused:?}");
        assert!(said.contains("no to "), "{said}");
        assert_eq!(said.contains("the-password"), is_said, "{said}");
    }
}

#[tokio::test]
async fn a_secret_is_told_before_it_is_handed_over_and_nothing_where_none_is() {
    let login = serde_json::json!({ "login": { "host": "news.example", "password": "a-secret" } });
    for (operation, told) in [
        ("set_provider", vec!["secret a-secret".to_owned()]),
        ("filed", vec![]),
    ] {
        let kept = Arc::new(Kept::default());
        let client = Contracted::new(
            Fake::silent(),
            "http://adapter:8080",
            "a-client",
            "k3y",
            kept.clone(),
        );
        let call = asking("download.usenet", operation, Bounds::STANDARD);
        let answered: Result<Value, Failure> = client.call(&call, &login).await;
        assert!(answered.is_err());
        assert_eq!(kept.0.lock().map(|kept| kept.clone()).ok(), Some(told));
    }
}

#[tokio::test]
async fn a_secret_an_answer_holds_is_told_before_its_own_words_are_withheld() {
    let kept = Arc::new(Kept::default());
    let answer = r#"[{"api_key":"made-now"},{"api_key":null}]"#;
    let (_, client, _) = withholding(Answer::reply(200, answer), kept.clone());
    let call = crate::client::Call {
        secret: &["/*/api_key"],
        ..asking("indexer.search", "feeds", Bounds::STANDARD)
    };
    let answered: Result<Value, Failure> = client.call(&call, &()).await;
    assert_eq!(answered.ok(), serde_json::from_str(answer).ok());
    assert_eq!(
        kept.0.lock().map(|kept| kept.clone()).ok(),
        Some(vec!["secret made-now".to_owned()])
    );
}
