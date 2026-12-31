//! What is not done to an account that was on the operator's own server before lemonfiber.

use super::{machine, serving, who, ID};
use crate::app::admitting::{admitted, Answer, Asked, Calling, Carried, Opened, KEPT_FOR};
use crate::app::{dispatch, Allowance, AskedWhere, Command, Inviting, Outcome, Reissuing, Viewing};
use crate::error::codes::{reissue::RUNS_THE_SERVER, seed::SERVICE_LEFT_TO_OPERATOR};
use crate::model::InvitationStanding;
use crate::ports::service::Signed;
use crate::test_support::adapted::answered;
use crate::test_support::media;

/// The operator opens no session on the account of somebody who was there before, and records
/// nothing as them; that person, signed in, does.
#[tokio::test(start_paused = true)]
async fn the_operator_uses_no_account_that_was_there_before() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("as-them", &http, &crate::test_support::egress::ran());
    let service = super::super::Candidate::here(&ctx).map(|one| one.server.id().to_owned());
    crate::test_support::connected_as(&ctx, &service.unwrap_or_default());
    http.from_now(
        media::identity("household"),
        vec![answered(&[media::member("9", "carol", true)])],
    );
    http.from_now(
        media::serve("signed_in"),
        vec![answered(&Some("a-token".to_owned()))],
    );
    let grant = || {
        Command::Viewing(Viewing::Grant {
            member: "carol".to_owned(),
            device: "a-phone-of-carols".to_owned(),
        })
    };

    for ctx in [ctx.clone(), ctx.clone().rehearsing()] {
        assert_eq!(
            dispatch(grant(), &ctx).await.err().map(|why| why.code),
            Some(SERVICE_LEFT_TO_OPERATOR)
        );
    }
    assert!(!http.asked_for(media::serve("signed_in")));

    let carol = ctx.spoken_by(Some("9".to_owned()));
    assert!(dispatch(grant(), &carol).await.is_ok());
    assert!(http.asked_for(media::serve("signed_in")));
}

/// Inviting somebody whose name is taken there, whether they ever signed in or not, makes and
/// changes nothing, hands out no link and no code, and says which password they sign in with. A
/// limit they are to be held to, and a new way in to their account, are refused.
#[tokio::test(start_paused = true)]
async fn whoever_was_there_before_is_offered_nothing_and_left_as_they_are() {
    let http = serving(who(ID, true), &[]);
    let mut ctx = machine("taken", &http, &crate::test_support::egress::ran());
    ctx.settings.household_host = Some("192.168.1.20".to_owned());
    let service = super::super::Candidate::here(&ctx).map(|one| one.server.id().to_owned());
    crate::test_support::connected_as(&ctx, &service.unwrap_or_default());
    http.from_now(
        media::identity("household"),
        vec![answered(&[
            media::member("9", "carol", true),
            media::member("10", "dora", false),
        ])],
    );
    let inviting = |name: &str, age_limit| {
        Command::Invite(Inviting {
            name: name.to_owned(),
            allowance: Allowance {
                age_limit,
                ..Allowance::default()
            },
            confirm: true,
            with_code: true,
        })
    };

    for name in ["carol", "Dora"] {
        let said = dispatch(inviting(name, None), &ctx).await;
        let Ok(Outcome::Invitation(said)) = said else {
            unreachable!("{name}: {said:?}");
        };
        assert_eq!(said.standing, InvitationStanding::Joined, "{name}");
        assert_eq!(
            (said.join, said.entry.link, said.entry.code),
            (None, None, None)
        );
        assert!(said
            .unjoinable
            .is_some_and(|why| why.contains("the password they have there")));

        assert!(
            dispatch(inviting(name, Some(12)), &ctx).await.is_err(),
            "{name}"
        );
        for lost in [false, true] {
            let again = Command::Reissue(Reissuing {
                name: name.to_owned(),
                with_code: true,
                lost,
                confirm: true,
                asked: AskedWhere::Terminal,
            });
            let refused = dispatch(again, &ctx).await.err().map(|why| why.code);
            assert!(refused.is_some(), "{name}");
            assert!(
                lost || refused == Some(SERVICE_LEFT_TO_OPERATOR),
                "{refused:?}"
            );
        }
    }

    for operation in [
        "reset",
        "invite",
        "allow",
        "suspend",
        "withdraw",
        "claimable",
    ] {
        assert!(!http.asked_for(media::identity(operation)), "{operation}");
    }
}

/// Somebody there who is called what lemonfiber calls its own administrator is a person who was
/// there before, and the account lemonfiber made there is the one it signs in as.
#[tokio::test(start_paused = true)]
async fn a_person_called_as_lemonfibers_administrator_is_not_taken_for_it() {
    let http = serving(who(ID, true), &[]);
    let mut ctx = machine("namesake", &http, &crate::test_support::egress::ran());
    ctx.settings.household_host = Some("192.168.1.20".to_owned());
    let service = super::super::Candidate::here(&ctx).map(|one| one.server.id().to_owned());
    crate::test_support::connected_as(&ctx, &service.unwrap_or_default());
    http.from_now(
        media::identity("household"),
        vec![answered(&[
            media::member("9", "admin", true),
            media::member("ours", "lemonfiber-a1b2c3", true),
        ])],
    );

    for (name, code) in [
        ("admin", SERVICE_LEFT_TO_OPERATOR),
        ("Lemonfiber-a1b2c3", RUNS_THE_SERVER),
    ] {
        let again = Command::Reissue(Reissuing {
            name: name.to_owned(),
            with_code: true,
            lost: false,
            confirm: true,
            asked: AskedWhere::Terminal,
        });
        let refused = dispatch(again, &ctx).await.err().map(|why| why.code);
        assert_eq!(refused, Some(code), "{name}");
    }
    assert!(!http.asked_for(media::identity("reset")));
}

/// A member's session counts at the media server it was opened at alone: what that one granted is
/// offered to no other, whichever way the server changed, nor where it is not known which stands.
#[tokio::test(start_paused = true)]
async fn a_members_session_is_never_offered_to_another_server() {
    let http = serving(who(ID, true), &[]);
    let ctx = machine("sessions", &http, &crate::test_support::egress::ran());
    let service = super::super::Candidate::here(&ctx).map(|one| one.server.id().to_owned());
    http.from_now(media::identity("standing"), vec![answered(&true)]);
    let opened = async |server: Option<&str>| {
        let who = Opened::Member(Signed {
            id: "9".to_owned(),
            token: "granted-by-one-server".to_owned(),
        });
        let (random, now) = (ctx.seams.random.as_ref(), ctx.seams.clock.now());
        let sessions = &ctx.admitting.sessions;
        let opened = sessions.opened_at(random, now, (who, server.map(str::to_owned)));
        opened.await.map(|one| one.token)
    };
    let back = async |token: &Option<String>| {
        let carried = Carried {
            offered: token.clone(),
            arrived: None,
            woken: false,
        };
        match admitted(&ctx, Asked::Caller(carried)).await {
            Ok(Outcome::Admitting(Answer::Caller(calling))) => calling,
            other => unreachable!("{other:?}"),
        }
    };
    let opened_anew = || tokio::time::advance(KEPT_FOR);
    let asked = || {
        let at = media::identity("standing");
        let requests = http.requests();
        requests.iter().filter(|one| one.url.ends_with(at)).count()
    };

    let of_ours = opened(None).await;
    assert!(matches!(back(&of_ours).await, Calling::Known { .. }));
    crate::test_support::connected_as(&ctx, &service.unwrap_or_default());
    opened_anew().await;
    assert_eq!(back(&of_ours).await, Calling::Nobody);
    assert_eq!(asked(), 1);

    let of_theirs = opened(Some(ID)).await;
    assert!(matches!(back(&of_theirs).await, Calling::Known { .. }));
    let at = crate::app::targets::beside_env(&ctx, crate::config::paths::CONNECTED);
    let at = at.unwrap_or_default();
    assert!(std::fs::write(&at, "not a record").is_ok());
    assert_eq!(back(&of_theirs).await, Calling::Unconfirmed);
    assert!(std::fs::write(&at, "null").is_ok());
    opened_anew().await;
    assert_eq!(back(&of_theirs).await, Calling::Nobody);
    assert_eq!(asked(), 2);
}
