use super::{reader, SIGNED_IN};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{Failure, HowFar, Medium, Screening};

fn asked(fake: &Fake) -> Vec<(Method, String)> {
    fake.requests()
        .into_iter()
        .skip(1)
        .map(|request| (request.method, request.url))
        .collect()
}

fn session() -> String {
    "fe".repeat(16)
}

#[tokio::test]
async fn a_device_is_signed_in_by_code_as_the_member_and_answered_its_token() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, r#"{"Code":"123456","Secret":"the-secret"}"#),
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "true"),
        Answer::reply(200, format!(r#"{{"AccessToken":"{}"}}"#, session())),
    ]);
    let opened = reader(&fake)
        .signed_in("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3", "a-phone-0123")
        .await;
    assert_eq!(opened.ok().flatten(), Some(session()));
    let requests = fake.requests();
    let urls: Vec<(Method, String)> = requests
        .iter()
        .map(|request| (request.method, request.url.clone()))
        .collect();
    assert_eq!(
        urls,
        vec![
            (
                Method::Post,
                "http://127.0.0.1:8096/QuickConnect/Initiate".to_owned()
            ),
            (
                Method::Post,
                "http://127.0.0.1:8096/Users/AuthenticateByName".to_owned()
            ),
            (
                Method::Post,
                "http://127.0.0.1:8096/QuickConnect/Authorize?code=123456&userId=a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3".to_owned()
            ),
            (
                Method::Post,
                "http://127.0.0.1:8096/Users/AuthenticateWithQuickConnect".to_owned()
            ),
        ]
    );
    assert_eq!(
        requests.last().and_then(|request| request.body.as_deref()),
        Some(r#"{"Secret":"the-secret"}"#)
    );
}

#[tokio::test]
async fn a_server_that_signs_no_device_in_by_code_is_answered_as_nothing() {
    let fake = Fake::in_turn(vec![Answer::reply(401, "")]);
    let opened = reader(&fake)
        .signed_in("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3", "a-phone-0123")
        .await;
    assert_eq!(opened.ok(), Some(None));
}

#[tokio::test]
async fn an_unauthorised_code_and_an_empty_session_are_failures() {
    let issued = r#"{"Code":"123456","Secret":"the-secret"}"#;
    let fake = Fake::in_turn(vec![
        Answer::reply(200, issued),
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "false"),
    ]);
    assert!(reader(&fake)
        .signed_in("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3", "a-phone-0123")
        .await
        .is_err());
    let fake = Fake::in_turn(vec![
        Answer::reply(200, issued),
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "true"),
        Answer::reply(200, r#"{"AccessToken":""}"#),
    ]);
    assert!(reader(&fake)
        .signed_in("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3", "a-phone-0123")
        .await
        .is_err());
}

#[tokio::test]
async fn a_film_is_answered_with_its_details_as_the_member_reads_it() {
    let film = r#"{"Id":"f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1","Name":"Heat","Type":"Movie","ProductionYear":1995,
        "Overview":"A heist.","RunTimeTicks":102000000000,"Genres":["Crime"],
        "OfficialRating":"16","PremiereDate":"1995-12-15T00:00:00.0000000Z",
        "ImageTags":{"Primary":"p"},"IsFolder":false}"#;
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, film),
    ]);
    let title = reader(&fake)
        .title(
            Some("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3"),
            "f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1",
        )
        .await
        .ok()
        .flatten();
    let read = title.map(|title| {
        (
            title.minutes,
            title.genres,
            title.certificate,
            title.released,
            title.item.holds.plays,
            title.seasons.len(),
        )
    });
    assert_eq!(
        read,
        Some((
            Some(170),
            vec!["Crime".to_owned()],
            Some("16".to_owned()),
            Some("1995-12-15".to_owned()),
            true,
            0
        ))
    );
    assert_eq!(
        asked(&fake),
        vec![(
            Method::Get,
            "http://127.0.0.1:8096/Items/f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1?userId=a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3".to_owned()
        )]
    );
}

#[tokio::test]
async fn a_title_outside_the_members_limits_is_absent() {
    let fake = Fake::in_turn(vec![Answer::reply(200, SIGNED_IN), Answer::reply(404, "")]);
    let title = reader(&fake)
        .title(
            Some("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3"),
            "0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d",
        )
        .await;
    assert_eq!(title.ok(), Some(None));
}

#[tokio::test]
async fn a_series_carries_each_season_with_its_own_episodes() {
    let series = r#"{"Id":"5e1e5e1e5e1e5e1e5e1e5e1e5e1e5e1e","Name":"The Wire","Type":"Series","IsFolder":true}"#;
    let seasons = r#"{"Items":[
        {"Id":"x1","Name":"Season 1","Type":"Season","IndexNumber":1,"IsFolder":true},
        {"Id":"x2","Name":"Season 2","Type":"Season","IndexNumber":2,"IsFolder":true}]}"#;
    let episodes = r#"{"Items":[
        {"Id":"e1","Name":"The Target","Type":"Episode","IndexNumber":1,"SeasonId":"x1"},
        {"Id":"e2","Name":"The Detail","Type":"Episode","IndexNumber":2,"SeasonId":"x1"},
        {"Id":"e3","Name":"Ebb Tide","Type":"Episode","IndexNumber":1,"SeasonId":"x2"}]}"#;
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, series),
        Answer::reply(200, seasons),
        Answer::reply(200, episodes),
    ]);
    let title = reader(&fake)
        .title(
            Some("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3"),
            "5e1e5e1e5e1e5e1e5e1e5e1e5e1e5e1e",
        )
        .await
        .ok()
        .flatten();
    let grouped: Vec<(Option<u32>, Vec<String>)> = title
        .map(|title| title.seasons)
        .unwrap_or_default()
        .into_iter()
        .map(|season| {
            let ids = season.episodes.into_iter().map(|one| one.item.id).collect();
            (season.number, ids)
        })
        .collect();
    assert_eq!(
        grouped,
        vec![
            (Some(1), vec!["e1".to_owned(), "e2".to_owned()]),
            (Some(2), vec!["e3".to_owned()]),
        ]
    );
}

#[tokio::test]
async fn part_way_says_how_far_in_whole_seconds() {
    let resume = r#"{"Items":[{"Id":"e2","Name":"The Detail","Type":"Episode",
        "RunTimeTicks":36000000000,"UserData":{"PlaybackPositionTicks":12000000000}}]}"#;
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, resume),
    ]);
    let read: Vec<_> = reader(&fake)
        .part_way("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3", 12)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|one| (one.item.medium, one.position, one.length))
        .collect();
    assert_eq!(read, vec![(Medium::Episode, 1200, Some(3600))]);
    assert_eq!(
        asked(&fake),
        vec![(
            Method::Get,
            "http://127.0.0.1:8096/UserItems/Resume?userId=a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3&Limit=12&MediaTypes=Video"
                .to_owned()
        )]
    );
}

#[tokio::test]
async fn progress_is_recorded_as_the_members_own() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "{}"),
        Answer::reply(200, "{}"),
    ]);
    let client = reader(&fake);
    let going = HowFar {
        position: 90,
        ended: false,
    };
    let done = HowFar {
        position: 5000,
        ended: true,
    };
    assert!(client
        .progressed(
            "a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3",
            "f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1",
            &going
        )
        .await
        .is_ok());
    assert!(client
        .progressed(
            "a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3",
            "f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1",
            &done
        )
        .await
        .is_ok());
    let bodies: Vec<_> = fake
        .requests()
        .into_iter()
        .skip(1)
        .map(|request| (request.url, request.body))
        .collect();
    let url = "http://127.0.0.1:8096/UserItems/f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1/UserData?userId=a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3".to_owned();
    assert_eq!(
        bodies,
        vec![
            (
                url.clone(),
                Some(r#"{"PlaybackPositionTicks":900000000,"Played":false}"#.to_owned())
            ),
            (
                url,
                Some(r#"{"PlaybackPositionTicks":0,"Played":true}"#.to_owned())
            ),
        ]
    );
}

#[tokio::test]
async fn a_device_is_signed_out_by_name_and_a_refusal_is_said() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(204, ""),
        Answer::reply(500, ""),
    ]);
    let client = reader(&fake);
    assert!(client.sign_out("phone-0001").await.is_ok());
    assert!(client.sign_out("phone-0001").await.is_err());
    assert_eq!(
        asked(&fake).first(),
        Some(&(
            Method::Delete,
            "http://127.0.0.1:8096/Devices?id=phone-0001".to_owned()
        ))
    );
}

#[tokio::test]
async fn every_step_of_signing_a_device_in_fails_where_the_server_is_gone_or_garbled() {
    let issued = || Answer::reply(200, r#"{"Code":"123456","Secret":"the-code"}"#);
    let steps = vec![
        vec![Answer::Silent],
        vec![Answer::reply(200, "not json")],
        vec![issued(), Answer::reply(200, SIGNED_IN), Answer::Silent],
        vec![
            issued(),
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, "maybe"),
        ],
        vec![
            issued(),
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, "true"),
            Answer::Silent,
        ],
        vec![
            issued(),
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, "true"),
            Answer::reply(200, "not json"),
        ],
    ];
    for (at, answers) in steps.into_iter().enumerate() {
        let fake = Fake::in_turn(answers);
        let opened = reader(&fake)
            .signed_in("a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3", "a-phone-0123")
            .await;
        assert!(opened.is_err(), "step {at} opened a session");
    }
}

#[tokio::test]
async fn a_title_its_seasons_and_progress_fail_where_the_server_is_gone_or_garbled() {
    let series = || {
        Answer::reply(
            200,
            r#"{"Id":"5e1e5e1e5e1e5e1e5e1e5e1e5e1e5e1e","Name":"Fargo","Type":"Series","IsFolder":true}"#,
        )
    };
    let seasons = || Answer::reply(200, r#"{"Items":[{"Id":"n1","Name":"Season 1"}]}"#);
    let signed = || Answer::reply(200, SIGNED_IN);
    let steps = vec![
        vec![signed(), Answer::Silent],
        vec![signed(), Answer::reply(200, "not json")],
        vec![signed(), series(), Answer::Silent],
        vec![signed(), series(), Answer::reply(200, "not json")],
        vec![signed(), series(), seasons(), Answer::Silent],
        vec![
            signed(),
            series(),
            seasons(),
            Answer::reply(200, "not json"),
        ],
    ];
    for (at, answers) in steps.into_iter().enumerate() {
        let fake = Fake::in_turn(answers);
        let title = reader(&fake)
            .title(None, "5e1e5e1e5e1e5e1e5e1e5e1e5e1e5e1e")
            .await;
        assert!(title.is_err(), "step {at} answered a title");
    }
    let fake = Fake::in_turn(vec![signed(), Answer::Silent]);
    let went = HowFar {
        position: 1,
        ended: false,
    };
    assert!(reader(&fake)
        .progressed(
            "a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3",
            "f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1f1",
            &went
        )
        .await
        .is_err());
}

#[tokio::test]
async fn the_empty_id_jellyfin_answers_its_root_folder_for_is_no_title() {
    let fake = Fake::always(Answer::reply(200, SIGNED_IN));
    let title = reader(&fake)
        .title(None, "00000000000000000000000000000000")
        .await;
    assert_eq!(title.ok(), Some(None));
    assert!(fake.requests().is_empty());
}

const MEMBER: &str = "a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3";

const AUTHORIZED: &str =
    "http://127.0.0.1:8096/QuickConnect/Authorize?code=482913&userId=a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3";

#[tokio::test]
async fn a_code_jellyfin_holds_is_authorised_for_the_members_account_alone() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "true"),
    ]);
    assert_eq!(
        reader(&fake).approve_code(MEMBER, "482913").await.ok(),
        Some(true)
    );
    assert_eq!(asked(&fake), vec![(Method::Post, AUTHORIZED.to_owned())]);
}

#[tokio::test]
async fn a_code_jellyfin_does_not_hold_or_let_lapse_is_answered_not_approved() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(404, "Error processing request."),
    ]);
    assert_eq!(
        reader(&fake).approve_code(MEMBER, "482913").await.ok(),
        Some(false)
    );
    assert_eq!(asked(&fake), vec![(Method::Post, AUTHORIZED.to_owned())]);
}

#[tokio::test]
async fn a_server_error_is_a_failure_whether_the_code_was_authorised_already_or_jellyfin_is_broken()
{
    for body in ["Error processing request.", "upstream connect error"] {
        let fake = Fake::in_turn(vec![
            Answer::reply(200, SIGNED_IN),
            Answer::reply(500, body),
        ]);
        let answered = reader(&fake).approve_code(MEMBER, "482913").await;
        assert!(
            matches!(answered, Err(Failure::Refused { ref detail, .. }) if detail.contains("HTTP 500")),
            "{body}: {answered:?}"
        );
        assert_eq!(asked(&fake), vec![(Method::Post, AUTHORIZED.to_owned())]);
    }
}

#[tokio::test]
async fn a_code_shaped_like_none_a_device_shows_is_answered_not_approved_unasked() {
    for code in ["", "48 2913", "48&2913", &"4".repeat(33)] {
        let fake = Fake::in_turn(vec![]);
        assert_eq!(
            reader(&fake).approve_code(MEMBER, code).await.ok(),
            Some(false),
            "{code}"
        );
        assert!(fake.requests().is_empty());
    }
}

#[tokio::test]
async fn an_account_shaped_like_none_jellyfin_holds_is_refused_unasked() {
    let fake = Fake::in_turn(vec![]);
    assert!(matches!(
        reader(&fake).approve_code("ana", "482913").await,
        Err(Failure::Refused { .. })
    ));
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn quick_connect_switched_off_is_answered_unsupported() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(401, r#""Quick connect is disabled""#),
        Answer::reply(200, SIGNED_IN),
        Answer::reply(401, r#""Quick connect is disabled""#),
        Answer::reply(200, "false"),
    ]);
    assert!(matches!(
        reader(&fake).approve_code(MEMBER, "482913").await,
        Err(Failure::Unsupported { ref detail, .. }) if detail.contains("Quick Connect is off")
    ));
    assert_eq!(
        asked(&fake),
        vec![
            (Method::Post, AUTHORIZED.to_owned()),
            (
                Method::Post,
                "http://127.0.0.1:8096/Users/AuthenticateByName".to_owned()
            ),
            (Method::Post, AUTHORIZED.to_owned()),
            (
                Method::Get,
                "http://127.0.0.1:8096/QuickConnect/Enabled".to_owned()
            ),
        ]
    );
}

#[tokio::test]
async fn a_refusal_while_quick_connect_is_on_is_the_credentials() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(401, ""),
        Answer::reply(200, SIGNED_IN),
        Answer::reply(401, ""),
        Answer::reply(200, "true"),
    ]);
    assert!(matches!(
        reader(&fake).approve_code(MEMBER, "482913").await,
        Err(Failure::Unauthorised { .. })
    ));
}

#[tokio::test]
async fn an_answer_that_is_not_a_yes_or_no_is_a_failure() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "maybe"),
    ]);
    assert!(matches!(
        reader(&fake).approve_code(MEMBER, "482913").await,
        Err(Failure::Refused { .. })
    ));
}
