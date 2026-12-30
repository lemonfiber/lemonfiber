//! Approving or turning down a request, and telling whoever asked.

use super::*;

use request_service::{answered, intake};

/// Approving a waiting request answers with the household and says what happened.
#[tokio::test]
async fn approving_a_waiting_request_says_what_happened() {
    let report = deciding(
        &a_household("approve"),
        &Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::LetThrough,
        },
    )
    .await
    .unwrap_or_default();

    let said = report.noted.first().cloned().unwrap_or_default();
    assert!(said.contains("Alex"), "{said}");
    assert!(said.contains("approved"), "{said}");
}

/// Turning one down says the reason back, and says what became of the words.
///
/// Two lines rather than one, and the second is the one that changes: whether the
/// person who asked heard the reason depends on whether they left an address for
/// it, so a decision that claimed either way would be claiming something it cannot
/// know until it has tried.
#[tokio::test]
async fn turning_one_down_says_the_reason_back_and_where_it_went() {
    let report = deciding(
        &a_household("decline"),
        &Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::TurnedDown {
                reason: "no room this month".to_owned(),
            },
        },
    )
    .await
    .unwrap_or_default();

    let said = report.noted.first().cloned().unwrap_or_default();
    assert!(said.contains("no room this month"), "{said}");
    assert!(said.contains("kept here"), "{said}");

    let carried = report.noted.get(1).cloned().unwrap_or_default();
    assert!(
        carried.contains("told why, on Pushover and Pushbullet"),
        "{carried}"
    );
    assert!(!carried.contains("yours to pass on"), "{carried}");
}

/// An agent the member switched off is not somewhere a message may go.
///
/// Their own switch says which of the request service's events reach them where, and
/// a message sent to an agent they turned off is one they said they did not want.
#[tokio::test]
async fn an_agent_the_member_switched_off_is_left_alone() {
    let carried = turning_down(
        "half",
        vec![(intake("reachable"), answered(&half_reached_at()))],
    )
    .await;

    assert!(carried.contains("told why, on Pushover"), "{carried}");
    assert!(!carried.contains("Pushbullet"), "{carried}");
}

/// A member with no address of these two kinds is an absence, not a fault.
#[tokio::test]
async fn a_member_with_nowhere_to_reach_them_is_not_a_fault() {
    let carried = turning_down(
        "nowhere",
        vec![(intake("reachable"), answered(&Vec::<Address>::new()))],
    )
    .await;

    assert!(carried.contains("no address"), "{carried}");
    assert!(carried.contains("yours to pass on"), "{carried}");
}

/// A service that would not say where they are reached leaves the words behind.
#[tokio::test]
async fn where_they_are_reached_that_cannot_be_read_is_said_as_that() {
    let carried = turning_down(
        "unreadable",
        vec![(intake("reachable"), request_service::refusing())],
    )
    .await;

    assert!(carried.contains("could not be read"), "{carried}");
    assert!(carried.contains("yours to pass on"), "{carried}");
}

/// Every address refusing names them all and leaves the words with the operator.
#[tokio::test]
async fn every_address_refusing_names_them_and_keeps_the_words_here() {
    let carried = turning_down(
        "refused",
        vec![
            ("pushover.net", Answer::reply(500, "no")),
            ("pushbullet.com", Answer::reply(500, "no")),
        ],
    )
    .await;

    assert!(
        carried.starts_with("Pushover and Pushbullet would not take it"),
        "{carried}"
    );
    assert!(carried.contains("yours to pass on"), "{carried}");
}

/// One taking it and one refusing is told once, and said as told once.
#[tokio::test]
async fn one_address_taking_it_and_one_refusing_is_told_once() {
    let carried = turning_down("mixed", vec![("pushbullet.com", Answer::reply(500, "no"))]).await;

    assert!(carried.contains("told why, on Pushover"), "{carried}");
    assert!(
        carried.contains("Pushbullet would not take it"),
        "{carried}"
    );
    assert!(carried.contains("once rather than twice"), "{carried}");
}

/// An operator who switched this off is told so, and nothing leaves the machine.
#[tokio::test]
async fn a_household_this_machine_may_not_reach_is_said_rather_than_reached() {
    let mut ctx = a_household("switched-off");
    ctx.settings.reaching = crate::config::Reaching::without(crate::config::REACH_HOUSEHOLD_KEY);
    let report = deciding(
        &ctx,
        &Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::TurnedDown {
                reason: "no room this month".to_owned(),
            },
        },
    )
    .await
    .unwrap_or_default();

    let carried = report.noted.get(1).cloned().unwrap_or_default();
    assert!(
        carried.contains(crate::config::REACH_HOUSEHOLD_KEY),
        "{carried}"
    );
    assert!(carried.contains("yours to pass on"), "{carried}");
}

/// One request turned down, answered with the line saying what became of the words.
async fn turning_down(tag: &str, routes: Vec<(&'static str, Answer)>) -> String {
    deciding(
        &answering(tag, routes),
        &Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::TurnedDown {
                reason: "no room this month".to_owned(),
            },
        },
    )
    .await
    .unwrap_or_default()
    .noted
    .get(1)
    .cloned()
    .unwrap_or_default()
}

/// A rehearsed decision says what it would do and rules on nothing.
#[tokio::test]
async fn a_rehearsed_decision_rules_on_nothing() {
    let report = deciding(
        &a_household("norule").rehearsing(),
        &Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::LetThrough,
        },
    )
    .await
    .unwrap_or_default();

    let said = report.noted.first().cloned().unwrap_or_default();
    assert!(said.contains("nothing was sent or decided"), "{said}");
}

/// A call that will not answer leaves the household as it was, and says so.
///
/// Every write here reaches the service more than once — read what is held, write
/// what was chosen — and each of those is a separate way for it to go quiet. What
/// they share is the answer: nothing was changed, which is the one thing an
/// operator has to be able to believe.
#[tokio::test]
async fn a_call_that_will_not_answer_leaves_the_household_as_it_was() {
    let chosen = Chosen {
        member: None,
        policy: Some(Policy::Trusted),
        quota: None,
    };
    let broken = [
        ("read", vec![intake("asking")]),
        ("write", vec![intake("set_asking")]),
    ];

    for (tag, rules) in broken {
        let refused = allowing(&refusing(tag, rules), &chosen).await.err();

        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(crate::error::codes::quota::UNREACHABLE),
            "the {tag} half claimed a change it did not make"
        );
        assert!(
            refused.and_then(|problem| problem.cause).is_some(),
            "the {tag} half's refusal dropped what the service answered"
        );
    }
}

/// The same for a choice about one person, on each of the three calls it makes.
#[tokio::test]
async fn a_choice_about_one_person_refuses_on_any_of_its_three_calls() {
    let chosen = Chosen {
        member: Some("alex".to_owned()),
        policy: Some(Policy::WithinALimit),
        quota: Some(FIVE_A_WEEK),
    };
    let broken = [
        ("held", vec![intake("requesting")]),
        ("left", vec![intake("left")]),
        ("quota", vec![intake("set_quota")]),
        ("approval", vec![intake("approves_own")]),
    ];

    for (tag, rules) in broken {
        let refused = allowing(&refusing(tag, rules), &chosen).await.err();

        assert_eq!(
            refused.as_ref().map(|problem| problem.code),
            Some(crate::error::codes::quota::UNREACHABLE),
            "the {tag} call claimed a change it did not make"
        );
        assert!(
            refused.and_then(|problem| problem.cause).is_some(),
            "the {tag} call's refusal dropped what the service answered"
        );
    }
}

/// A request service that cannot be signed into refuses with why: none to ask, or what
/// it answered instead of taking lemonfiber's key.
#[tokio::test]
async fn a_request_service_that_cannot_be_signed_into_says_why() {
    let chosen = Chosen {
        member: None,
        policy: Some(Policy::Trusted),
        quota: None,
    };

    let absent = allowing(&crate::test_support::a_context().build(), &chosen)
        .await
        .err();
    let refused = allowing(&refusing("nokey", vec![intake("answers")]), &chosen)
        .await
        .err();

    assert_eq!(
        absent.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::quota::UNREACHABLE)
    );
    assert_eq!(
        absent.and_then(|problem| problem.detail).as_deref(),
        Some(crate::household::run::NO_REQUEST_SERVICE),
        "a stack with no request service did not say there was none"
    );
    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::quota::UNREACHABLE)
    );
    assert!(
        refused.and_then(|problem| problem.cause).is_some(),
        "a refused key dropped what the service answered"
    );
}

/// A name with no media server behind it is refused rather than searched.
///
/// Who is in the household is that server's fact, so where there is none there is
/// nothing to match a name against.
///
/// Driven straight at the reading rather than through the whole request: a stack
/// with no media server has no request service to sign into either, so a run that
/// went the long way round would be refused before it ever arrived — the same
/// refusal, from somewhere else, which is a case that proves nothing about here.
#[tokio::test]
async fn a_name_with_no_media_server_behind_it_is_refused() {
    let household = crate::test_support::a_context().build();
    let Ok(manifest) = household.stack.manifest() else {
        unreachable!("the shipped stack does not read");
    };
    let refused = found(&household, &manifest, "alex").await.err();

    assert_eq!(
        refused.as_ref().map(|problem| problem.code),
        Some(crate::error::codes::quota::UNREACHABLE)
    );
    assert_eq!(
        refused.and_then(|problem| problem.detail).as_deref(),
        Some(super::super::NO_MEDIA_SERVER),
        "a stack with no media server did not say there was none"
    );
}

/// The one member trusted with everything they ask for.
fn trusting() -> Chosen {
    Chosen {
        member: Some("alex".to_owned()),
        policy: Some(Policy::Trusted),
        quota: None,
    }
}

/// The request service holding no account for the one member, and then the one it made.
fn made_once_asked() -> (&'static str, Vec<Answer>) {
    let made = Requesting {
        id: MEMBER.to_owned(),
        approves_own: false,
    };
    (
        intake("requesting"),
        vec![answered(&None::<Requesting>), answered(&Some(made))],
    )
}

#[tokio::test]
async fn a_member_an_invitation_could_not_link_is_taken_up_and_held_to_the_choice() {
    let (ctx, http) = answering_in_turn("taken-up", vec![made_once_asked()]);

    let report = allowing(&ctx, &trusting()).await;

    assert!(report.is_ok(), "{report:?}");
    let linked: Vec<String> = http
        .requests()
        .into_iter()
        .filter(|one| one.url.ends_with(intake("link_members")))
        .filter_map(|one| one.body)
        .collect();
    assert_eq!(linked, [r#"{"members":["a1"]}"#]);
    assert!(http.asked_for(intake("approves_own")));
}

/// Choosing for somebody just taken up reads the household again after, which holds them
/// back with everybody else while the disk has no room.
#[tokio::test]
async fn a_member_taken_up_while_the_disk_has_no_room_is_held_back() {
    let (ctx, http) = answering_in_turn(
        "taken-up-full",
        vec![
            made_once_asked(),
            (
                intake("may_ask"),
                vec![answered(&crate::ports::service::Holding { taken: 32 })],
            ),
            (
                intake("hold_requests"),
                vec![answered(&crate::ports::service::Holding { taken: 32 })],
            ),
        ],
    );
    let mut ctx = ctx.with_filesystem(Arc::new(
        crate::test_support::SeedFs::keyed(None).with_facts(
            crate::ports::filesystem::StorageFacts {
                point: std::path::PathBuf::new(),
                kind: crate::ports::filesystem::FsKind::Linking("test".to_owned()),
                removable: false,
                available: 0,
                total: 4 * 1024 * 1024 * 1024 * 1024,
            },
        ),
    ));
    ctx.settings.data_root = ctx
        .settings
        .env_file
        .as_ref()
        .and_then(|env| env.parent())
        .map(std::path::Path::to_path_buf);

    let report = allowing(&ctx, &trusting()).await;

    assert!(report.is_ok(), "{report:?}");
    let held = request_service::told::<String>(&http.requests(), "hold_requests", "id");
    assert_eq!(held, [MEMBER]);
}

#[tokio::test]
async fn a_member_the_request_service_could_not_take_up_is_refused_with_why_and_not_as_absent() {
    let (ctx, http) = answering_in_turn(
        "not-taken-up",
        vec![
            made_once_asked(),
            (intake("link_members"), vec![request_service::refusing()]),
        ],
    );

    let refused = allowing(&ctx, &trusting()).await.err();

    assert_eq!(
        refused.map(|problem| problem.code),
        Some(crate::error::codes::quota::UNREACHABLE)
    );
    assert!(!http.asked_for(intake("approves_own")));
}

#[tokio::test]
async fn a_rehearsed_choice_for_a_member_not_taken_up_links_nobody_and_says_what_it_comes_to() {
    let (ctx, http) = answering_in_turn(
        "rehearsed-taking-up",
        vec![(intake("requesting"), vec![answered(&None::<Requesting>)])],
    );

    let report = allowing(&ctx.rehearsing(), &trusting()).await;

    let said = report.map(|report| report.noted).unwrap_or_default();
    assert!(
        said.first()
            .is_some_and(|line| line.contains("Alex") && line.contains("rehearsed")),
        "{said:?}"
    );
    assert!(!http.asked_for(intake("link_members")));
}

/// Somebody the request service holds no account for once asked to take them up, as where
/// it finds nobody by their id, has nobody there to hold to a limit.
#[tokio::test]
async fn somebody_the_request_service_never_heard_of_has_no_limit_to_set() {
    let ctx = answering(
        "unknown",
        vec![
            (intake("member_for"), answered(&None::<String>)),
            (intake("requesting"), answered(&None::<Requesting>)),
        ],
    );

    let refused = allowing(
        &ctx,
        &Chosen {
            member: Some("alex".to_owned()),
            policy: Some(Policy::Trusted),
            quota: None,
        },
    )
    .await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(crate::error::codes::quota::NEVER_HERE)
    );
}

/// A media server that will not say who is here changes nothing.
///
/// Who is in the household is that server's fact, and a choice about one person
/// cannot be written against a name nobody confirmed is here.
#[tokio::test]
async fn a_media_server_that_will_not_say_who_is_here_changes_nothing() {
    let ctx = refusing(
        "nohousehold",
        vec![crate::test_support::media::identity("household")],
    );

    let refused = allowing(
        &ctx,
        &Chosen {
            member: Some("alex".to_owned()),
            policy: Some(Policy::Trusted),
            quota: None,
        },
    )
    .await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(crate::error::codes::quota::UNREACHABLE)
    );
}

/// A member whose counts will not read is left out rather than reported open.
///
/// The household is still listed — who is here is the media server's fact — and the
/// one member it could not be asked about carries nothing, because an unread answer
/// is not a member nothing limits.
#[tokio::test]
async fn a_member_whose_counts_will_not_read_is_left_out() {
    let report = allowing(
        &refusing("nocounts", vec![intake("left")]),
        &Chosen {
            member: None,
            policy: Some(Policy::Trusted),
            quota: None,
        },
    )
    .await
    .unwrap_or_default();

    assert!(report.available, "{report:?}");
    assert!(
        report.members.iter().all(|held| held.asking.is_none()),
        "a member nobody could ask about was reported anyway: {report:?}"
    );
}

/// A request service that will not list what was asked for decides nothing.
#[tokio::test]
async fn a_service_that_will_not_list_what_was_asked_for_decides_nothing() {
    let refused = deciding(
        &refusing("nolist", vec![intake("requests")]),
        &Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::LetThrough,
        },
    )
    .await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(crate::error::codes::quota::UNREACHABLE)
    );
}

/// A service that will not rule on it says so rather than reporting it decided.
#[tokio::test]
async fn a_service_that_will_not_rule_says_so() {
    let refused = deciding(
        &refusing("norule2", vec![intake("decide")]),
        &Decision {
            request: crate::collected::Reference::Filed(7),
            answer: Ruling::LetThrough,
        },
    )
    .await;

    assert_eq!(
        refused.err().map(|problem| problem.code),
        Some(crate::error::codes::quota::UNREACHABLE)
    );
}

/// An ask kept until it is filed as the owner is ruled on by its reference: approving it
/// files it with no member and keeps the request beside the member it was kept for.
#[tokio::test]
async fn approving_an_ask_kept_for_the_owner_files_it_with_no_member() {
    let ctx = answering(
        "approve-as-owner",
        vec![(
            intake("ask"),
            answered(&crate::ports::service::Asked {
                request: 12,
                waiting: false,
            }),
        )],
    );
    let kept_at = crate::app::targets::beside_env(&ctx, crate::config::paths::ASKED_AS_OWNER);
    let ada = Member {
        id: "a7f3".to_owned(),
        name: "Ada".to_owned(),
        ..Member::default()
    };
    let named = kept_at.as_deref().and_then(|path| {
        let _ = std::fs::remove_file(path);
        crate::household::run::as_owner::waits(
            path,
            crate::household::run::as_owner::Asking {
                kind: crate::ports::media::Kind::Movies,
                title: "603",
                seasons: &[],
                called: Some("The Matrix"),
                year: Some(1999),
                member: &ada,
                counts: 1,
                at: ctx.stamp(),
            },
        )
        .ok()
    });

    let report = deciding(
        &ctx,
        &Decision {
            request: named.unwrap_or(crate::collected::Reference::Filed(0)),
            answer: Ruling::LetThrough,
        },
    )
    .await;

    assert_eq!(
        report
            .ok()
            .and_then(|report| report.noted.first().cloned())
            .as_deref(),
        Some("The Matrix was approved and is being fetched")
    );
    let filed: Vec<(i64, String)> = crate::household::run::as_owner::kept(&ctx)
        .requests
        .iter()
        .map(|one| (one.request, one.member.clone()))
        .collect();
    assert_eq!(filed, [(12, "a7f3".to_owned())]);
}
