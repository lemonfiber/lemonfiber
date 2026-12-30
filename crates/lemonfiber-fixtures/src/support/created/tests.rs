use lemonfiber_ports::docker::{Engine as _, LogQuery};

use super::{Created, One};

/// The project its containers belong to.
const PROJECT: &str = "lemonfiber";

fn one(service: &str) -> One {
    One {
        service: service.to_owned(),
        entry: Some("entry".to_owned()),
        published: vec![("127.0.0.1".to_owned(), 80, 8080)],
    }
}

#[tokio::test]
async fn it_runs_what_it_last_created_and_nothing_it_stopped() {
    let engine = Created::default();
    engine.create(vec![one("first"), one("second")]);
    engine.stop("second");

    assert_eq!(engine.running(), [one("first")]);
    let listed = engine.list(PROJECT).await.unwrap_or_default();
    let ports: Vec<(String, u16, u16)> = listed
        .iter()
        .flat_map(|one| {
            one.published
                .iter()
                .map(|port| (one.service.clone(), port.port, port.private))
        })
        .collect();
    assert_eq!(ports, [("first".to_owned(), 80, 8080)]);
}

#[tokio::test]
async fn it_answers_nothing_but_what_runs() {
    let engine = Created::default();
    assert!(engine.exec("first", &[]).await.is_err());
    assert!(engine
        .stats(PROJECT)
        .await
        .is_ok_and(|mut said| said.try_recv().is_err()));
    let query = LogQuery {
        tail: LogQuery::BEGIN_WITH,
        follow: false,
    };
    assert!(engine.logs(PROJECT, &[], query).await.is_err());
}
