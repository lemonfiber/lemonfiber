use std::time::Duration;

use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_fixtures::ports::Following;

use super::{Drive, supervise};
use crate::config::Settings;
use crate::ports::filesystem::Presence;
use crate::ports::service::PasswordsChanged;
use crate::test_support::{a_context, env_without_password, media};

/// The accounts the media server was asked to switch off or remove by a guard that looked twice
/// over an offer 0.19.2 made `ago` hours ago, the household answered with `household`, where the
/// stack has a media server at all.
async fn closed(tag: &str, ago: i64, household: Option<Answer>) -> (usize, Vec<String>) {
    let has_one = household.is_some();
    let nothing = PasswordsChanged {
        reaches_back: true,
        changed: Vec::new(),
    };
    let http = Fake::by_path(vec![
        (
            media::identity("household"),
            household.unwrap_or_else(media::refusing),
        ),
        (
            media::identity("passwords_changed"),
            media::answered(&nothing),
        ),
        (media::identity("suspend"), media::taken()),
        (media::identity("withdraw"), media::taken()),
    ]);
    let env = env_without_password(&format!("watch-overdue-{tag}"));
    let ctx = a_context()
        .clock(Following::started())
        .settings(Settings {
            env_file: Some(env.to_path_buf()),
            data_root: Some("/data".into()),
            ..Settings::default()
        })
        .build()
        .with_http(http.clone());
    let ctx = if has_one { media::reaching(ctx) } else { ctx };
    let record = serde_json::json!({"7": {
        "offered": ctx.hours_ago(ago),
        "lapses": ctx.hours_ago(ago - 48),
        "decline": "d1",
    }});
    let written = std::fs::write(env.with_file_name("invitations.json"), record.to_string());
    assert!(written.is_ok(), "{written:?}");

    let readings = vec![Presence::On(9), Presence::On(9), Presence::Gone];
    let every = Duration::from_secs(5);
    let report = supervise(&ctx, &Drive::playing(readings), &["dl".to_owned()], every).await;

    assert!(report.is_ok_and(|report| report.reason.contains("no longer present")));
    let sent = http.requests();
    assert!(media::asked_about(&sent, "withdraw").is_empty());
    let read = media::identity("household");
    let reads = sent.iter().filter(|one| one.url.contains(read)).count();
    (reads, media::asked_about(&sent, "suspend"))
}

/// The guard closes an account 0.19.2 left open once its invitation ran out, with nobody running
/// anything, and asks the media server nothing before that.
#[tokio::test(start_paused = true)]
async fn a_watch_closes_an_account_left_open_once_its_invitation_ran_out() {
    let bo = || Some(media::answered(&[media::member("7", "bo", false)]));

    let (_, ran_out) = closed("ran-out", 50, bo()).await;
    assert_eq!(ran_out, ["7"]);
    let (reads, standing) = closed("standing", 2, bo()).await;
    assert_eq!((reads, standing), (0, Vec::new()));
    let (_, silent) = closed("silent", 50, Some(media::refusing())).await;
    assert!(silent.is_empty());
    let none = closed("none", 50, None).await;
    assert_eq!(none, (0, Vec::new()));
}
