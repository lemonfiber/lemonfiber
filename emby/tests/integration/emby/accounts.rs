use super::{a_word, asked, header, reader, sent, ADMIN, MEMBER, SIGNED_IN};
use lemonfiber_fixtures::http::{Answer, Fake};
use lemonfiber_ports::http::Method;
use lemonfiber_ports::service::{
    Failure, Household, Invited, PasswordChanged, PasswordsChanged, Signed, Unrated,
};

const HOUSEHOLD: &str = r#"[
    {"Id":"a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3","Name":"admin","HasPassword":true,
     "Policy":{"IsAdministrator":true,"EnableAllFolders":true},"LastLoginDate":"2026-11-01T00:00:00Z"},
    {"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5","Name":"bo","HasPassword":false,
     "Policy":{"EnableAllFolders":false,"EnabledFolders":["a2a9b93ad0ac47e5b9640b87906d04f4"],
     "MaxParentalRating":7,"BlockUnratedItems":["Movie"],"IsDisabled":true},
     "LastActivityDate":"2026-11-02T00:00:00Z","LastLoginDate":"2026-11-01T00:00:00Z"},
    {"Id":"5f53cda18c2baa0c0354bb5f9a3ecbe5","Name":"cy","HasPassword":true,
     "Policy":{"MaxParentalRating":12}}
]"#;

fn a_token() -> String {
    "0123456789abcdef".repeat(2)
}

fn signed_in_as_member() -> String {
    format!(
        r#"{{"AccessToken":"{}","User":{{"Id":"{MEMBER}"}}}}"#,
        a_token()
    )
}

fn member_signed() -> Signed {
    Signed {
        id: MEMBER.to_owned(),
        token: a_token(),
    }
}

#[tokio::test]
async fn each_account_is_read_with_what_it_may_watch_said_as_an_age() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, HOUSEHOLD),
    ]);
    let held = reader(&fake).household().await.unwrap_or_default();
    let read: Vec<_> = held
        .iter()
        .map(|member| {
            (
                member.name.as_str(),
                member.claimed,
                member.access.every_library,
                member.access.libraries.len(),
                member.access.age_limit,
                member.access.unrated,
                member.access.administrator,
                member.access.disabled,
                member.last_seen,
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (
                "admin",
                true,
                true,
                0,
                None,
                Unrated::LetThrough,
                true,
                false,
                lemonfiber_ports::Instant::from_service_text("2026-11-01T00:00:00Z")
            ),
            (
                "bo",
                false,
                false,
                1,
                Some(12),
                Unrated::HeldBack,
                false,
                true,
                lemonfiber_ports::Instant::from_service_text("2026-11-02T00:00:00Z")
            ),
            (
                "cy",
                true,
                false,
                0,
                None,
                Unrated::LetThrough,
                false,
                false,
                None
            ),
        ]
    );
    assert!(asked(&fake, Method::Get, "/Users").is_some());
}

#[tokio::test]
async fn an_invitation_makes_an_account_with_no_password_and_hides_it() {
    let made = r#"{"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5","Name":"ana","HasPassword":false,"Policy":{"IsHidden":false}}"#;
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, made),
        Answer::reply(200, made),
        Answer::reply(204, ""),
    ]);
    let invited = reader(&fake).invite("ana", None).await;
    assert!(invited.is_ok_and(|member| member.name == "ana" && !member.claimed));
    assert_eq!(
        sent(&fake, Method::Post, "/Users/New"),
        serde_json::json!({ "Name": "ana" })
    );
    assert_eq!(
        sent(&fake, Method::Post, &format!("/Users/{MEMBER}/Policy")),
        serde_json::json!({ "IsHidden": true })
    );
}

#[tokio::test]
async fn an_invitation_emby_answers_unreadably_is_refused() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "[]"),
    ]);
    assert!(matches!(
        reader(&fake).invite("ana", None).await,
        Err(Failure::Refused { .. })
    ));
}

#[tokio::test]
async fn withdrawing_and_unclaiming_name_the_account_and_send_no_password() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(204, ""),
        Answer::reply(204, ""),
    ]);
    let emby = reader(&fake);
    assert!(emby.withdraw(MEMBER).await.is_ok());
    assert!(emby.unclaim(MEMBER).await.is_ok());
    assert!(asked(&fake, Method::Delete, &format!("/Users/{MEMBER}")).is_some());
    assert_eq!(
        sent(&fake, Method::Post, &format!("/Users/{MEMBER}/Password")),
        serde_json::json!({ "ResetPassword": true })
    );
}

#[tokio::test]
async fn an_account_that_is_no_id_is_refused_before_emby_is_asked() {
    let fake = Fake::silent();
    let emby = reader(&fake);
    for id in ["", "../Users", "8"] {
        assert!(matches!(
            emby.withdraw(id).await,
            Err(Failure::Refused { .. })
        ));
        assert!(matches!(
            emby.unclaim(id).await,
            Err(Failure::Refused { .. })
        ));
    }
    assert!(fake.requests().is_empty());
}

const MADE: &str = r#"[
    {"Id":"a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3","DateCreated":"2026-08-01T00:00:00.0000000Z"},
    {"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5","DateCreated":"2026-08-29T08:59:59.9000000Z"},
    {"Id":"5f53cda18c2baa0c0354bb5f9a3ecbe5","DateCreated":"2026-07-01T00:00:00.0000000Z"},
    {"Id":"6f53cda18c2baa0c0354bb5f9a3ecbe5"},
    {"Id":"not-an-id","DateCreated":"2026-08-02T00:00:00.0000000Z"}
]"#;

/// A page of Emby's log: each entry its number, type, date and the number of its account.
fn log_page(entries: &[(u64, &str, &str, Option<&str>)]) -> String {
    let items: Vec<serde_json::Value> = entries
        .iter()
        .map(|(id, kind, date, user)| {
            serde_json::json!({ "Id": id, "Type": kind, "Date": date, "UserId": user })
        })
        .collect();
    serde_json::json!({ "Items": items }).to_string()
}

/// An Emby whose log is these pages, and nothing after the last.
fn logging(pages: Vec<String>) -> std::sync::Arc<Fake> {
    let read = std::sync::atomic::AtomicUsize::new(0);
    Fake::handing(move |request| {
        let path = request.url.trim_start_matches(super::BASE);
        let (status, body) = if path.starts_with("/System/ActivityLog/Entries") {
            let nth = read.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let end = || log_page(&[]);
            (200, pages.get(nth).cloned().unwrap_or_else(end))
        } else {
            let account = |id: &str| (200, serde_json::json!({ "Id": id }).to_string());
            match path {
                "/Users/AuthenticateByName" => (200, SIGNED_IN.to_owned()),
                "/Users/1" => account(ADMIN),
                "/Users/2" => account(MEMBER),
                "/Users/4" => account(OTHER),
                "/Users/9" => account("not-an-id"),
                "/Users" => (200, MADE.to_owned()),
                _ => (404, String::new()),
            }
        };
        Box::pin(async move {
            Ok(lemonfiber_ports::http::Response {
                status,
                headers: Vec::new(),
                body,
            })
        })
    })
}

const OTHER: &str = "7f53cda18c2baa0c0354bb5f9a3ecbe5";

fn moment(text: &str) -> Option<lemonfiber_ports::Instant> {
    lemonfiber_ports::Instant::from_service_text(text)
}

const FIRST_OF_AUGUST: lemonfiber_ports::Instant =
    lemonfiber_ports::Instant::from_seconds(1_785_542_400);

#[tokio::test]
async fn each_account_made_since_is_dated_by_the_latest_of_its_making_and_what_emby_recorded() {
    let pages = || {
        vec![
            log_page(&[
                (
                    99,
                    "user.created",
                    "2026-08-31T12:00:00.0000000Z",
                    Some("../2"),
                ),
                (98, "user.created", "2026-08-31T11:00:00.0000000Z", None),
                (
                    97,
                    "user.passwordchanged",
                    "2026-08-31T11:00:00.0000000Z",
                    Some("4"),
                ),
                (
                    96,
                    "user.created",
                    "2026-08-31T10:00:00.0000000Z",
                    Some("9"),
                ),
                (
                    95,
                    "user.created",
                    "2026-08-31T09:00:00.0000000Z",
                    Some("3"),
                ),
            ]),
            log_page(&[
                (
                    94,
                    "user.authenticated",
                    "2026-08-30T10:00:00.0000000Z",
                    Some("2"),
                ),
                (
                    93,
                    "user.passwordchanged",
                    "2026-08-30T09:00:00.0000000Z",
                    Some("2"),
                ),
                (
                    92,
                    "user.created",
                    "2026-08-29T09:00:00.0000000Z",
                    Some("2"),
                ),
                (
                    91,
                    "user.passwordchanged",
                    "2026-07-31T00:00:00.0000000Z",
                    Some("1"),
                ),
            ]),
        ]
    };
    let fake = logging(pages());
    let invited = reader(&fake).when_invited(FIRST_OF_AUGUST).await;
    let at = |member: &str, at: &str| Invited {
        member: member.to_owned(),
        at: moment(at),
    };
    assert_eq!(
        invited.ok(),
        Some(vec![
            at(ADMIN, "2026-08-01T00:00:00.0000000Z"),
            at(MEMBER, "2026-08-30T09:00:00.0000000Z"),
            at(OTHER, "2026-08-31T11:00:00.0000000Z"),
        ])
    );
    let is_asked_once = |id: &str| {
        let asked = fake.requests();
        asked.iter().filter(|asked| asked.url.ends_with(id)).count() == 1
    };
    assert!(is_asked_once("/Users/2") && is_asked_once("StartIndex=5&Limit=100"));

    let changed = reader(&logging(pages()))
        .passwords_changed(FIRST_OF_AUGUST)
        .await;
    let change = |member: &str, at: &str| PasswordChanged {
        member: member.to_owned(),
        at: moment(at),
    };
    assert_eq!(
        changed.ok(),
        Some(PasswordsChanged {
            reaches_back: true,
            changed: vec![
                change(OTHER, "2026-08-31T11:00:00.0000000Z"),
                change(MEMBER, "2026-08-30T09:00:00.0000000Z"),
            ],
        })
    );
}

#[tokio::test]
async fn a_change_behind_two_hundred_newer_entries_is_read_all_the_same() {
    let newer: Vec<(u64, &str, &str, Option<&str>)> = (0..200)
        .map(|nth| {
            (
                1_000 - nth,
                "user.authenticated",
                "2026-08-30T10:00:00Z",
                Some("1"),
            )
        })
        .collect();
    let pages = || {
        let mut pages: Vec<String> = newer.chunks(100).map(log_page).collect();
        pages.push(log_page(&[(
            7,
            "user.passwordchanged",
            "2026-08-28T09:00:00Z",
            Some("4"),
        )]));
        pages
    };
    let invited = reader(&logging(pages()))
        .when_invited(FIRST_OF_AUGUST)
        .await;
    assert!(invited.is_ok_and(|invited| invited.iter().any(|entry| entry.member == OTHER)));

    let changed = reader(&logging(pages()))
        .passwords_changed(FIRST_OF_AUGUST)
        .await;
    assert!(changed.is_ok_and(|read| {
        !read.reaches_back && read.changed.iter().any(|one| one.member == OTHER)
    }));
}

#[tokio::test]
async fn when_somebody_was_last_there_is_the_later_of_their_last_sign_in_and_their_last_use() {
    let (early, late) = ("2026-08-01T00:00:00Z", "2026-08-02T00:00:00Z");
    for (used, signed_in) in [(early, late), (late, early)] {
        let held = serde_json::json!([{
            "Id": MEMBER, "Name": "ana", "LastActivityDate": used, "LastLoginDate": signed_in,
        }]);
        let fake = Fake::in_turn(vec![
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, held.to_string()),
        ]);
        let held = reader(&fake).household().await.unwrap_or_default();
        assert_eq!(
            held.iter()
                .map(|member| (member.last_seen, member.last_signed_in))
                .collect::<Vec<_>>(),
            [(moment(late), moment(signed_in))]
        );
    }
}

#[tokio::test]
async fn an_account_emby_recorded_and_cannot_name_fails_the_read() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(200, "[]"),
        Answer::reply(200, log_page(&[(1, "user.created", "d", Some("2"))])),
        Answer::reply(200, log_page(&[])),
        Answer::reply(500, ""),
    ]);
    assert!(reader(&fake)
        .when_invited(lemonfiber_ports::Instant::from_seconds(0))
        .await
        .is_err());
    assert!(asked(&fake, Method::Get, "/Users/2").is_some());
}

#[tokio::test]
async fn whoever_signs_in_from_the_device_named_and_answers_the_account_and_its_token() {
    let fake = Fake::in_turn(vec![Answer::reply(200, signed_in_as_member())]);
    let password = a_word();
    let signed = reader(&fake)
        .whoever("bo", &password, "conformance-whoever")
        .await;
    assert_eq!(signed.ok().flatten(), Some(member_signed()));
    let request = asked(&fake, Method::Post, "/Users/AuthenticateByName");
    assert_eq!(
        request.as_ref().and_then(|asked| header(asked, "X-Emby-Authorization")),
        Some(r#"Emby Client="lemonfiber", Device="lemonfiber", DeviceId="conformance-whoever", Version="1""#.to_owned())
    );
    assert_eq!(
        sent(&fake, Method::Post, "/Users/AuthenticateByName"),
        serde_json::json!({ "Username": "bo", "Pw": password })
    );
}

#[tokio::test]
async fn a_refused_sign_in_is_nobody_and_an_unreadable_one_is_refused() {
    for answers in [
        vec![Answer::reply(401, "")],
        vec![
            Answer::reply(403, ""),
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, HOUSEHOLD),
        ],
    ] {
        let fake = Fake::in_turn(answers);
        assert_eq!(
            reader(&fake)
                .whoever("bo", &a_word(), "phone-0001")
                .await
                .ok(),
            Some(None)
        );
    }
    let odd = Fake::in_turn(vec![Answer::reply(
        200,
        r#"{"AccessToken":"a/b","User":{"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5"}}"#,
    )]);
    assert_eq!(
        reader(&odd)
            .whoever("bo", &a_word(), "phone-0001")
            .await
            .ok(),
        Some(None)
    );
    let unread = Fake::in_turn(vec![Answer::reply(200, "not json")]);
    assert!(reader(&unread)
        .whoever("bo", &a_word(), "phone-0001")
        .await
        .is_err());
    let silent = Fake::silent();
    assert!(matches!(
        reader(&silent).whoever("bo", &a_word(), "phone 1").await,
        Err(Failure::Refused { .. })
    ));
    assert!(silent.requests().is_empty());
}

fn standing_fake(sessions: &'static str, user: Answer) -> std::sync::Arc<Fake> {
    Fake::by_path(vec![
        ("/Sessions", Answer::reply(200, sessions)),
        ("/Users/", user),
    ])
}

const ITS_SESSION: &str =
    r#"[{"UserId":"4f53cda18c2baa0c0354bb5f9a3ecbe5","DeviceId":"phone-0001"}]"#;

#[tokio::test]
async fn a_sign_in_stands_while_its_token_opens_a_session_of_a_switched_on_account_holding_a_password(
) {
    let fake = standing_fake(
        ITS_SESSION,
        Answer::reply(
            200,
            r#"{"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5","HasPassword":true,"Policy":{"IsDisabled":false}}"#,
        ),
    );
    assert_eq!(
        reader(&fake).standing(&member_signed()).await.ok(),
        Some(true)
    );
    assert!(fake
        .requests()
        .iter()
        .all(|asked| header(asked, "X-Emby-Token").as_deref() == Some(a_token().as_str())));
}

#[tokio::test]
async fn a_sign_in_does_not_stand_once_anything_about_it_has_moved() {
    let cases = [
        standing_fake("[]", Answer::reply(200, "{}")),
        standing_fake(
            r#"[{"UserId":"5f53cda18c2baa0c0354bb5f9a3ecbe5"}]"#,
            Answer::reply(200, "{}"),
        ),
        standing_fake(ITS_SESSION, Answer::reply(404, "")),
        standing_fake(ITS_SESSION, Answer::reply(403, "")),
        standing_fake(
            ITS_SESSION,
            Answer::reply(
                200,
                r#"{"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5","HasPassword":false}"#,
            ),
        ),
        standing_fake(
            ITS_SESSION,
            Answer::reply(
                200,
                r#"{"Id":"4f53cda18c2baa0c0354bb5f9a3ecbe5","HasPassword":true,"Policy":{"IsDisabled":true}}"#,
            ),
        ),
        standing_fake(
            ITS_SESSION,
            Answer::reply(
                200,
                r#"{"Id":"5f53cda18c2baa0c0354bb5f9a3ecbe5","HasPassword":true}"#,
            ),
        ),
        Fake::in_turn(vec![Answer::reply(401, "")]),
    ];
    for fake in cases {
        assert_eq!(
            reader(&fake).standing(&member_signed()).await.ok(),
            Some(false)
        );
    }
    let misshapen = Fake::silent();
    for signed in [
        Signed {
            id: MEMBER.to_owned(),
            token: "a/b".to_owned(),
        },
        Signed {
            id: "8".to_owned(),
            token: "abc".to_owned(),
        },
    ] {
        assert_eq!(reader(&misshapen).standing(&signed).await.ok(), Some(false));
    }
    assert!(misshapen.requests().is_empty());
}

#[tokio::test]
async fn standing_emby_answers_unreadably_is_refused() {
    let sessions = Fake::in_turn(vec![Answer::reply(200, "{}")]);
    assert!(reader(&sessions).standing(&member_signed()).await.is_err());
    let user = standing_fake(ITS_SESSION, Answer::reply(200, "not json"));
    assert!(reader(&user).standing(&member_signed()).await.is_err());
}

#[tokio::test]
async fn claiming_signs_in_with_no_password_sets_the_first_one_and_leaves() {
    let first = a_word();
    let fake = Fake::in_turn(vec![
        Answer::reply(200, signed_in_as_member()),
        Answer::reply(204, ""),
        Answer::Silent,
    ]);
    assert_eq!(
        reader(&fake)
            .claim("bo", &first, "conformance-claim")
            .await
            .ok(),
        Some(true)
    );
    assert_eq!(
        sent(&fake, Method::Post, "/Users/AuthenticateByName"),
        serde_json::json!({ "Username": "bo", "Pw": "" })
    );
    assert_eq!(
        sent(&fake, Method::Post, &format!("/Users/{MEMBER}/Password")),
        serde_json::json!({ "NewPw": first })
    );
    assert!(asked(&fake, Method::Post, "/Sessions/Logout").is_some());
}

#[tokio::test]
async fn an_account_already_claimed_is_not_claimed_again_and_a_refused_password_is_an_error() {
    let first = a_word();
    let claimed = Fake::in_turn(vec![Answer::reply(401, "")]);
    assert_eq!(
        reader(&claimed)
            .claim("bo", &first, "conformance-claim")
            .await
            .ok(),
        Some(false)
    );
    let refused = Fake::in_turn(vec![
        Answer::reply(200, signed_in_as_member()),
        Answer::reply(400, ""),
    ]);
    assert!(reader(&refused)
        .claim("bo", &first, "conformance-claim")
        .await
        .is_err());
}

#[tokio::test]
async fn ratings_are_said_at_the_age_each_level_is_read_as_and_a_level_off_the_ladder_is_left_out()
{
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(
            200,
            r#"[{"Name":"G","Value":1},{"Name":"PG-13","Value":7},{"Name":"R","Value":9},{"Name":"odd","Value":12},{"Name":"none"}]"#,
        ),
    ]);
    let read: Vec<(String, u32)> = reader(&fake)
        .ratings()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|certificate| (certificate.name, certificate.age))
        .collect();
    assert_eq!(
        read,
        [
            ("G".to_owned(), 0),
            ("PG-13".to_owned(), 12),
            ("R".to_owned(), 18)
        ]
    );
}

#[tokio::test]
async fn the_country_is_the_one_emby_files_metadata_for() {
    for (configured, country) in [
        (r#"{"MetadataCountryCode":"gb"}"#, Some("GB".to_owned())),
        (r#"{"MetadataCountryCode":"G1"}"#, None),
        ("{}", None),
    ] {
        let fake = Fake::in_turn(vec![
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, configured),
        ]);
        assert_eq!(reader(&fake).country().await.ok(), Some(country));
    }
}

#[tokio::test]
async fn a_library_is_named_by_the_id_an_account_s_policy_opens_it_by() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(
            200,
            r#"{"Items":[{"Id":"3","Guid":"a2a9b93ad0ac47e5b9640b87906d04f4","Name":"Movies"}]}"#,
        ),
    ]);
    let read: Vec<(String, String)> = reader(&fake)
        .libraries()
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|library| (library.id, library.name))
        .collect();
    assert_eq!(
        read,
        [(
            "a2a9b93ad0ac47e5b9640b87906d04f4".to_owned(),
            "Movies".to_owned()
        )]
    );
    assert!(asked(&fake, Method::Get, "/Library/MediaFolders?Fields=Guid").is_some());
}

#[tokio::test]
async fn the_devices_signed_in_to_one_account_are_its_sessions_alone() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(
            200,
            r#"[{"UserId":"4f53cda18c2baa0c0354bb5f9a3ecbe5","DeviceId":"tv","DeviceName":"Lounge","Client":"Emby Theater","LastActivityDate":"2026-11-06T00:00:00Z"},
               {"UserId":"a7f3a7f3a7f3a7f3a7f3a7f3a7f3a7f3","DeviceId":"web","DeviceName":"Chrome","Client":"Emby Web"}]"#,
        ),
    ]);
    let held = reader(&fake).sessions(MEMBER).await.unwrap_or_default();
    assert_eq!(
        held.iter()
            .map(|session| (
                session.device_id.as_str(),
                session.device.as_str(),
                session.client.as_str(),
                session.last_seen
            ))
            .collect::<Vec<_>>(),
        [(
            "tv",
            "Lounge",
            "Emby Theater",
            lemonfiber_ports::Instant::from_service_text("2026-11-06T00:00:00Z")
        )]
    );
    assert!(!held.iter().any(|session| session.device_id == ADMIN));
}

#[tokio::test]
async fn emby_signs_no_device_in_by_a_code_and_is_not_asked() {
    let fake = Fake::silent();
    assert_eq!(reader(&fake).signs_devices_in().await.ok(), Some(false));
    assert!(fake.requests().is_empty());
}

#[tokio::test]
async fn an_activity_log_or_a_household_emby_answers_unreadably_is_refused() {
    for answers in [
        vec![
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, "not json"),
        ],
        vec![
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, "[]"),
            Answer::reply(200, "not json"),
        ],
    ] {
        let fake = Fake::in_turn(answers);
        assert!(matches!(
            reader(&fake)
                .when_invited(lemonfiber_ports::Instant::from_seconds(0))
                .await,
            Err(Failure::Refused { .. })
        ));
    }
}

#[tokio::test]
async fn a_device_emby_dates_never_or_in_a_way_no_instant_reads_was_seen_at_no_time() {
    let fake = Fake::in_turn(vec![
        Answer::reply(200, SIGNED_IN),
        Answer::reply(
            200,
            r#"[{"UserId":"4f53cda18c2baa0c0354bb5f9a3ecbe5","DeviceId":"tv","DeviceName":"Lounge","Client":"Emby Theater","LastActivityDate":"0001-01-01T00:00:00.0000000Z"},
                {"UserId":"4f53cda18c2baa0c0354bb5f9a3ecbe5","DeviceId":"phone","DeviceName":"Phone","Client":"Emby","LastActivityDate":"yesterday"}]"#,
        ),
    ]);
    let seen: Vec<_> = reader(&fake)
        .sessions(MEMBER)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|session| session.last_seen)
        .collect();
    assert_eq!(seen, [None, None]);
}

#[tokio::test]
async fn no_code_signs_a_member_in_since_emby_holds_its_accounts_itself() {
    let fake = Fake::in_turn(Vec::new());
    let client = reader(&fake);
    let unsupported = |said: &Failure| matches!(said, Failure::Unsupported { detail, .. } if detail.contains("holds its accounts itself"));
    assert!(client
        .sign_in_by_code("phone-1")
        .await
        .err()
        .is_some_and(|said| unsupported(&said)));
    assert!(client
        .signed_by_code("c1")
        .await
        .err()
        .is_some_and(|said| unsupported(&said)));
    assert!(fake.requests().is_empty());
}

/// The account of the member signed in, answering no password, with `policy` as its policy.
fn without_a_password(policy: &serde_json::Value) -> String {
    serde_json::json!({
        "Id": member_signed().id, "Name": "ana", "HasPassword": false, "Policy": policy,
    })
    .to_string()
}

#[tokio::test]
async fn an_account_another_provider_signs_in_counts_as_having_a_password() {
    let provided = |by: &str| serde_json::json!({ "AuthenticationProviderId": by });
    let own = "Emby.Server.Implementations.Library.DefaultAuthenticationProvider";
    for (policy, claimed) in [
        (serde_json::Value::Null, false),
        (serde_json::json!({}), false),
        (
            serde_json::json!({ "AuthenticationProviderId": null }),
            false,
        ),
        (provided(""), false),
        (provided(own), false),
        (provided(&own.to_uppercase()), false),
        (provided("A.Plugin.Of.Its.Own.AuthenticationProvider"), true),
    ] {
        let account = without_a_password(&policy);
        let fake = Fake::in_turn(vec![
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, format!("[{account}]")),
        ]);
        let held = reader(&fake).household().await.unwrap_or_default();
        assert_eq!(
            held.iter().map(|member| member.claimed).collect::<Vec<_>>(),
            [claimed],
            "{policy}"
        );

        let fake = standing_fake(ITS_SESSION, Answer::reply(200, &account));
        assert_eq!(
            reader(&fake).standing(&member_signed()).await.ok(),
            Some(claimed),
            "{policy}"
        );
    }
}

#[tokio::test]
async fn an_account_locked_after_wrong_passwords_is_no_answer_and_one_switched_off_is_nobody() {
    let answered = |policy: serde_json::Value| {
        let held = serde_json::json!([{ "Id": MEMBER, "Name": "Bo", "Policy": policy }]);
        Fake::in_turn(vec![
            Answer::reply(403, ""),
            Answer::reply(200, SIGNED_IN),
            Answer::reply(200, held.to_string()),
        ])
    };
    let locked = answered(serde_json::json!({ "LockedOutDate": 1_800_000_000_000_i64 }));
    assert!(matches!(
        reader(&locked).whoever("bo", &a_word(), "phone-0001").await,
        Err(Failure::Unavailable { .. })
    ));
    for policy in [
        serde_json::json!({ "LockedOutDate": 1_800_000_000_000_i64, "IsDisabled": true }),
        serde_json::json!({ "LockedOutDate": 0 }),
        serde_json::json!({ "LockedOutDate": null }),
    ] {
        let fake = answered(policy);
        assert!(matches!(
            reader(&fake).whoever("bo", &a_word(), "phone-0001").await,
            Ok(None)
        ));
    }
    let own = Fake::in_turn(vec![Answer::reply(403, ""), Answer::reply(401, "")]);
    assert!(matches!(
        reader(&own).whoever("admin", &a_word(), "phone-0001").await,
        Err(Failure::Unavailable { .. })
    ));
}
