//! What an earlier lemonfiber left open is handed to the service, which ends it by itself.

use super::*;

/// The service that holds its key is handed the invitation 0.19.2 left open, so it ends that one by
/// itself, and where it could not be the step says so. A rehearsal hands nothing over.
#[tokio::test]
async fn an_invitation_left_open_is_handed_to_the_service_that_ends_it() {
    for (tag, answers, rehearsed) in [
        ("handed", true, false),
        ("unhanded", false, false),
        ("rehearsed", true, true),
    ] {
        let bo = media::member("7", "bo", false);
        let household = if answers {
            media::answered(&[bo])
        } else {
            media::refusing()
        };
        let http = Fake::by_path(vec![
            (media::serve("filed_as"), media::answered(&["held"])),
            (media::identity("household"), household),
        ]);
        let (mut ctx, project, decline) = decline_ctx(
            &format!("decline-open-{tag}"),
            true,
            Some("held"),
            http.clone(),
        );
        ctx.dry_run = rehearsed;
        let record = serde_json::json!({"7": {
            "offered": ctx.hours_ago(2),
            "lapses": ctx.hours_ago(-46),
            "decline": "d1",
        }});
        let written = std::fs::write(project.join("invitations.json"), record.to_string());
        assert!(written.is_ok(), "{written:?}");

        let (state, _) = seeded(&ctx, &http, true, &project).await;

        let handed = decline.invitations().map_or(0, |one| one.invitations.len());
        assert_eq!(
            handed,
            usize::from(answers && !rehearsed),
            "{tag}: {state:?}"
        );
        assert_eq!(
            matches!(&state, Some(State::Failed { detail }) if detail.contains("left open")),
            !answers,
            "{tag}: {state:?}"
        );
    }
}
