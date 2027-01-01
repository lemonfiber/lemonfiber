use super::{Answer, Outcome};
use crate::app::exporting::Exported;
use crate::app::standing::StackStanding;
use crate::model::{Octets, kind};
use crate::notify::events::Heard;
use crate::screening::Untuned;

#[test]
fn each_answer_is_written_and_described_under_its_own_kind() {
    let answers = [
        (Answer::Standing(StackStanding::default()), kind::STANDING),
        (
            Answer::Heard(Heard {
                service: "sonarr".to_owned(),
            }),
            kind::NOTIFY_HEARD,
        ),
        (Answer::Untuned(Untuned { closed: 1 }), kind::UNTUNED),
        (
            Answer::Exported(Exported {
                path: "lemonfiber-logs-1-1.txt".to_owned(),
                rehearsed: false,
                unreplaced: crate::app::exporting::UNREPLACED.to_owned(),
            }),
            kind::LOGS_EXPORTED,
        ),
        (
            Answer::Octets(Octets {
                media_type: "image/png",
                bytes: b"png".to_vec(),
            }),
            kind::OCTETS,
        ),
        (
            Answer::Queried(crate::automations::metrics_query::Queried {
                status: 200,
                octets: Octets {
                    media_type: "application/json",
                    bytes: b"{}".to_vec(),
                },
            }),
            kind::OCTETS,
        ),
    ];
    for (answer, published) in answers {
        let outcome = Outcome::Surfaced(answer);
        assert_eq!(outcome.kind(), published);
        assert!(serde_json::to_value(&outcome).is_ok_and(|written| written.is_object()));
    }
    let mut described = Vec::new();
    Answer::schemas(&mut |described_as, _| described.push(described_as));
    assert_eq!(
        described,
        [
            kind::STANDING,
            kind::NOTIFY_HEARD,
            kind::UNTUNED,
            kind::LOGS_EXPORTED,
            kind::DASHBOARD
        ]
    );
}

#[tokio::test]
async fn a_gathered_dashboard_is_written_and_described_under_its_own_kind() {
    let ctx = crate::test_support::a_context().build();
    let gathered = crate::dashboard::run::gather(&ctx, None).await;
    let outcome = Outcome::Surfaced(Answer::Dashboard(Box::new(gathered)));
    assert_eq!(outcome.kind(), kind::DASHBOARD);
    assert!(serde_json::to_value(&outcome).is_ok_and(|written| written.is_object()));
}
