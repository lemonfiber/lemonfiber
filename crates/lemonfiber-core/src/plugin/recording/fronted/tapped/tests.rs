use lemonfiber_fixtures::http::{Answer, Fake};

use super::Tapped;
use crate::ports::http::{Http as _, Method, Request};

#[tokio::test]
async fn what_was_answered_is_kept_by_its_address_and_octets_are_refused() {
    let fake = Fake::always(Answer::reply(200, "held"));
    let tapped = Tapped::through(fake.clone());
    let request = Request {
        method: Method::Post,
        url: "http://127.0.0.1:49153/api".to_owned(),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };

    let sent = tapped.send(&request).await;
    let refused = tapped.send_octets(&request, &[0, 255]).await;

    assert!(sent.is_ok());
    let heard = tapped.heard();
    let kept = heard.get(&request.url).map(|answer| answer.body.as_str());
    assert_eq!(kept, Some("held"));
    assert!(refused.is_err_and(|why| why.reason.contains("no octets")));
    assert_eq!(
        fake.requests().len(),
        1,
        "nothing was sent without its octets"
    );
}
