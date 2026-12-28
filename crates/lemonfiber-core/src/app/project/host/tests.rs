//! What an act says of the listener as it lets go of it.

use std::sync::Arc;

use lemonfiber_fixtures::heard::Heard;

use super::Asked;
use crate::listener::{served, tests::wanting, Served};

/// What is said as an act that was served `listening` lets go of it.
async fn said(named: &str, listening: impl AsyncFn(&crate::app::Ctx) -> Kept) -> Vec<String> {
    let heard = Arc::new(Heard::default());
    let ctx = wanting(named)
        .await
        .with_narrator(Arc::clone(&heard) as Arc<dyn crate::ports::Narrator>);
    let listening = listening(&ctx).await;
    Asked {
        listening,
        ..Asked::default()
    }
    .let_go(&ctx)
    .await;
    heard.said()
}

/// What an act was served.
type Kept = Option<Result<Served, String>>;

#[tokio::test]
async fn an_act_says_where_nothing_serves_the_listener_once_it_has_ended() {
    assert!(said("let-go-none", async |_| None).await.is_empty());
    assert_eq!(
        said("let-go-refused", async |_| Some(Err("why".to_owned()))).await,
        ["why"]
    );
    let ended = said("let-go-served", async |ctx| Some(served(ctx).await)).await;
    assert!(
        ended
            .iter()
            .any(|line| line.contains("lemonfiber hosting install metrics")),
        "{ended:?}"
    );
}
