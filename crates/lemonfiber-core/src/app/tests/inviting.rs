//! Offering somebody an account, taking one back, and what either leaves behind.

use super::*;
use crate::app::{Inviting, Reissuing};
use crate::test_support::Holds as _;

/// Removing somebody dispatches, and unconfirmed it removes nobody.
///
/// **In-crate as well as out**, because this file is compiled twice — once with this
/// module and once as the library the `tests/*.rs` binaries link — and a command
/// dispatched from only one leaves the other copy's arm counted as never run.
#[tokio::test]
async fn a_removal_dispatches_and_says_what_it_would_cost() {
    let env = recorded_admin("removing");
    let mut routes = answering(&[], &[media::member("9", "ana", true)]);
    routes.extend(vec![
        ("/auth/jellyfin", vec![Answer::reply(200, "{}")]),
        (
            "/api/v1/request",
            vec![Answer::reply(
                200,
                r#"{"pageInfo":{"results":0},"results":[]}"#,
            )],
        ),
        ("/user/jellyfin/", vec![Answer::reply(404, "")]),
        ("", vec![Answer::reply(200, "[]")]),
    ]);
    let http = Fake::by_path_in_turn(routes);
    let ctx = media::reaching(
        a_context()
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                ..Settings::default()
            })
            .build()
            .with_http(http),
    );

    let said = dispatch(
        Command::Remove {
            name: "ana".to_owned(),
            agreement: None,
        },
        &ctx,
    )
    .await;

    assert!(
        removed(&said).is_some_and(|report| !report.confirmed && report.name == "ana"),
        "{said:?}"
    );

    // And the other answer the reader has: a refusal is not a removal, which is
    // what stops a test reading one as the other where both are `Ok`-shaped.
    let refused = dispatch(
        Command::Remove {
            name: "  ".to_owned(),
            agreement: None,
        },
        &ctx,
    )
    .await;
    assert!(removed(&refused).is_none(), "{refused:?}");

    // Serialised here as well as from `tests/`: this file is compiled twice, and
    // the envelope arm is a line of the copy that does the serialising — so the
    // copy that never serialises leaves it counted as never run.
    let json = said
        .ok()
        .and_then(|outcome| outcome.envelope().to_json())
        .unwrap_or_default();
    assert!(json.contains(r#""kind":"removal""#), "{json}");
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A reset is driven from this copy of the app layer too.
///
/// **Not a duplicate of the integration test that covers the same command.** The app
/// layer is compiled twice — once with these tests and once as the library the test
/// binaries link — and a path driven from only one of them leaves the other counted
/// as never run. What it asserts is the fact that makes a reset different from an
/// offer: it answers under its own standing, because nobody is being invited and the
/// news is that a password they had has stopped working.
#[tokio::test]
async fn a_reset_hands_back_an_invitation_under_its_own_standing() {
    let env = recorded_admin("reissues");
    let http = holding(&[], &[media::member("9", "ana", true)]);
    let ctx = offered_at(&env, http);

    let said = dispatch(
        Command::Reissue(Reissuing::at_the_terminal("ana".to_owned())),
        &ctx,
    )
    .await;

    assert!(
        invited(&said).is_some_and(|report| report.standing == InvitationStanding::Reset),
        "{said:?}"
    );
    assert!(
        invited(&said).is_some_and(|report| report.hours > 0),
        "a reset carried no window, so nothing will ever act on it: {said:?}"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// Offering an account hands back one address and the name to sign in as.
///
/// Driven through `dispatch` because that is how every surface reaches it: what
/// comes back is what a browser is handed as well as what the terminal draws.
#[tokio::test]
async fn offering_an_account_hands_back_one_address_and_a_name() {
    let env = recorded_admin("offers");
    let mut routes = answering(&[], &[]);
    // The request service answers too, so this copy of the app layer reaches the whole
    // of the linking an invitation does. It is compiled twice, and a path driven from
    // only one of them leaves the other counted as never run.
    routes.extend(vec![
        ("/auth/jellyfin", vec![Answer::reply(200, "{}")]),
        ("/user/import-from-jellyfin", vec![Answer::reply(201, "{}")]),
    ]);
    let ctx = offered_at(&env, Fake::by_path_in_turn(routes));

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }),
        &ctx,
    )
    .await;

    let address = invited(&made).map(|report| report.address.clone());

    assert!(
        invited(&made).is_some_and(|report| report.name == "ana"),
        "{made:?}"
    );
    // The address has to be one somebody else can open. Both URLs the stack
    // carries for a service name a host that resolves only on this machine or
    // inside the stack, so "not empty" is satisfied by an address that opens
    // nothing — and the operator would learn it failed from whoever they invited.
    assert!(
        address
            .as_deref()
            .is_some_and(|url| url.contains("192.168.1.20")),
        "the invitation carried an address the household cannot reach: {address:?}"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A machine nobody can arrive at is said to be one, rather than guessed around.
///
/// An invitation is an address somebody else types. Building one from a default
/// would send a link that opens nothing, and the operator would learn it had
/// failed from whoever they invited — so this refuses instead, and says what to
/// record. Nothing is asked of the media server on the way: the account must not
/// be made when there is no way to tell anybody about it.
#[tokio::test]
async fn a_machine_with_no_address_makes_no_account_and_says_so() {
    let env = recorded_admin("nowhere");
    let http = Fake::silent();
    let recorded = std::sync::Arc::clone(&http);
    let ctx = media::reaching(
        a_context()
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                ..Settings::default()
            })
            .build()
            .with_http(http),
    );

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }),
        &ctx,
    )
    .await;

    assert!(
        made.as_ref()
            .err()
            .is_some_and(|problem| problem.code.as_str() == "INVITE-3"),
        "{made:?}"
    );
    let asked = recorded.requests();
    assert!(
        asked.is_empty(),
        "an account was made on a stack with nowhere to send anybody: {asked:?}"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A media server whose adapter holds no key to be asked with makes no account, and says
/// so as the administrator not being set up.
#[tokio::test]
async fn a_server_that_cannot_be_asked_makes_no_account_and_says_so() {
    let env = recorded_admin("unkeyed");
    let http = Fake::silent();
    let recorded = std::sync::Arc::clone(&http);
    let ctx = media::reaching(
        a_context()
            .settings(Settings {
                env_file: Some(env.to_path_buf()),
                household_host: Some("192.168.1.20".to_owned()),
                ..Settings::default()
            })
            .build()
            .with_http(http),
    );
    let _ = std::fs::remove_file(media::key_at(&ctx).unwrap_or_default());

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }),
        &ctx,
    )
    .await;
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));

    assert!(
        made.as_ref()
            .err()
            .is_some_and(|problem| problem.code.as_str() == "INVITE-2"),
        "{made:?}"
    );
    let asked = recorded.requests();
    assert!(
        asked.is_empty(),
        "a server that cannot be asked was asked: {asked:?}"
    );
}

/// Offer an account on a stack answering with `http`, and hand back both.
async fn offering(
    env: &std::path::Path,
    http: std::sync::Arc<Fake>,
    name: &str,
) -> Result<Outcome, Box<super::super::Problem>> {
    let ctx = offered_at(env, http);
    dispatch(
        Command::Invite(Inviting {
            name: name.to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }),
        &ctx,
    )
    .await
}

/// An account already here is offered again rather than made a second time.
///
/// The media server refuses a name that differs from one it holds only in case,
/// and the refusal it gives is `400` — so a match missed here reaches the
/// operator as the server's own word for a thing they did on purpose. The name
/// reported is the account's, not the one typed, because that is what somebody
/// signs in as.
#[tokio::test]
async fn an_account_already_here_is_offered_again_rather_than_made_twice() {
    let env = recorded_admin("already");
    offered_lately(&env, "7");
    let http = holding(&made_lately("7"), &[media::member("7", "Ana", false)]);
    let recorded = std::sync::Arc::clone(&http);

    let made = offering(&env, http, "ana").await;

    assert!(
        invited(&made).is_some_and(
            |report| report.standing == InvitationStanding::Waiting && report.name == "Ana"
        ),
        "{made:?}"
    );
    assert!(
        !recorded
            .requests()
            .iter()
            .any(|one| asked_to(one, "invite")),
        "a second account was made for somebody already here"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// Somebody who has already set a password is in the house, not invited.
#[tokio::test]
async fn somebody_who_has_already_claimed_an_account_is_reported_as_in() {
    let env = recorded_admin("joined");
    let http = holding(&[], &[media::member("7", "ana", true)]);
    let recorded = std::sync::Arc::clone(&http);

    let made = offering(&env, http, "ana").await;

    assert!(
        invited(&made).is_some_and(|report| report.standing == InvitationStanding::Joined),
        "{made:?}"
    );
    assert!(
        !recorded
            .requests()
            .iter()
            .any(|one| asked_to(one, "invite")),
        "a second account was made for somebody already in the house"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// An invitation that has run out is offered again on the account it was for.
///
/// **Not by taking that account back and building another.** The identifier is what
/// everything else in the stack knows somebody by, so a second account under the
/// same name is the wrong one for anything holding the first. The window is
/// restarted by writing down when it was offered again, and the account is switched
/// on and bounded as a new one would be.
#[tokio::test]
async fn an_invitation_that_ran_out_is_offered_again_on_the_account_it_was_for() {
    let env = recorded_admin("reissue");
    offered_long_ago(&env, "7");
    let http = holding(&made_long_ago("7"), &[media::member("7", "ana", false)]);
    let recorded = std::sync::Arc::clone(&http);

    let made = offering(&env, http, "ana").await;

    assert!(
        invited(&made).is_some_and(
            |report| report.standing == InvitationStanding::Made && report.withdrawn.is_empty()
        ),
        "{made:?}"
    );
    assert!(
        !recorded
            .requests()
            .iter()
            .any(|one| asked_to(one, "invite")),
        "a second account was made under a name the household already holds"
    );
    let kept = std::fs::read_to_string(env.with_file_name("invitations.json")).unwrap_or_default();
    assert!(
        kept.contains(r#""7""#),
        "the invitation was offered again without being dated again, so the window \
         it promises ran out before it was sent: {kept}"
    );
    assert!(
        recorded
            .requests()
            .iter()
            .any(|one| asked_to(one, "claimable")
                && one
                    .body
                    .as_deref()
                    .is_some_and(|body| body.contains(r#""id":"7""#))),
        "the account was offered again without being made claimable"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A name that is only spaces is refused here rather than by the media server.
///
/// The server refuses it too, in its own words, which are `400` and a link to
/// the specification of that status. Nothing is asked of it: the refusal is
/// about the name, and it is known before anything is opened.
#[tokio::test]
async fn an_invitation_for_nobody_is_refused_before_the_server_is_asked() {
    let env = recorded_admin("blank");
    let http = holding(&[], &[]);
    let recorded = std::sync::Arc::clone(&http);

    let made = offering(&env, http, "   ").await;

    assert!(
        made.as_ref()
            .err()
            .is_some_and(|problem| problem.code.as_str() == "INVITE-4"),
        "{made:?}"
    );
    let asked = recorded.requests();
    assert!(
        asked.is_empty(),
        "the server was asked about nobody: {asked:?}"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A name typed with spaces around it is the same person, not a second one.
///
/// The media server keeps the spaces and treats the result as somebody else, so
/// an untrimmed name makes a second account that reads identically in any list
/// the two of them appear in.
#[tokio::test]
async fn a_name_typed_with_spaces_around_it_is_the_person_of_that_name() {
    let env = recorded_admin("trimmed");
    offered_lately(&env, "7");
    let http = holding(&made_lately("7"), &[media::member("7", "ana", false)]);
    let recorded = std::sync::Arc::clone(&http);

    let made = offering(&env, http, "  ana  ").await;

    assert!(
        invited(&made).is_some_and(|report| report.standing == InvitationStanding::Waiting),
        "{made:?}"
    );
    assert!(
        !recorded
            .requests()
            .iter()
            .any(|one| asked_to(one, "invite")),
        "a second account was made for the same person with spaces round the name"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// An invitation nobody claimed in time is taken back, and named.
///
/// The sweep rides along with the request because nothing runs between commands
/// to do it on a clock. Asserted by what comes back rather than by the calls
/// made: an operator who invited somebody last week is owed the sentence saying
/// the account is gone.
#[tokio::test]
async fn an_invitation_nobody_claimed_is_taken_back_and_named() {
    let env = recorded_admin("sweeps");
    offered_long_ago(&env, "7");
    let http = holding(&made_long_ago("7"), &[media::member("7", "bo", false)]);
    let ctx = offered_at(&env, http);

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }),
        &ctx,
    )
    .await;

    assert!(
        invited(&made).is_some_and(|report| report.withdrawn == ["bo".to_owned()]),
        "the one nobody claimed was not taken back and named: {made:?}"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// A rehearsal makes no account and takes none back.
///
/// Both halves of this command change the household, and the half that removes
/// accounts is the one nobody would want rehearsed by doing it. Asserted by what
/// left the machine rather than by what came back, because an answer that reads
/// like a rehearsal is exactly what a run that wrote anyway would also print.
#[tokio::test]
async fn a_rehearsed_invitation_writes_nothing_to_the_media_server() {
    offered_without_writing("rehearsal", true, true).await;
}

/// An invitation nobody has confirmed is the offer, and makes nothing either: what is
/// being decided is what the person will be able to see, so it is said before the
/// account exists.
#[tokio::test]
async fn an_unconfirmed_invitation_writes_nothing_to_the_media_server() {
    offered_without_writing("unconfirmed", false, false).await;
}

/// An invitation asked for one way or the other that must leave the household as it
/// was, and still say what it would do.
async fn offered_without_writing(named: &str, dry_run: bool, confirm: bool) {
    let env = recorded_admin(named);
    offered_long_ago(&env, "7");
    let http = holding(&made_long_ago("7"), &[media::member("7", "bo", false)]);
    let recorded = std::sync::Arc::clone(&http);
    let mut ctx = offered_at(&env, http);
    ctx.dry_run = dry_run;

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm,
            with_code: false,
        }),
        &ctx,
    )
    .await;

    let written: Vec<String> = recorded
        .requests()
        .into_iter()
        .filter(|request| {
            HOUSEHOLD_WRITES
                .iter()
                .any(|operation| asked_to(request, operation))
        })
        .map(|request| request.url)
        .collect();

    assert!(
        written.is_empty(),
        "a rehearsal changed the household: {written:?}"
    );
    assert!(
        invited(&made)
            .is_some_and(|report| report.rehearsed && report.withdrawn == ["bo".to_owned()]),
        "a rehearsal must still say what it would do: {made:?}"
    );
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
}

/// An offer on a stack running the decline service carries the link its page answers at.
///
/// **In-crate as well as out**, because this file is compiled twice: an offer driven from
/// only one copy leaves the other's minting counted as never run.
#[tokio::test]
async fn an_offer_on_a_stack_running_the_decline_service_carries_its_personal_link() {
    let env = recorded_admin("offers-declinable");
    let stack_scratch = lemonfiber_fixtures::scratch::Scratch::named("offers-declinable-stack");
    let stack = stack_scratch.to_path_buf();
    lemonfiber_fixtures::stack::manifest_into(&stack);
    let stack: &'static std::path::Path = Box::leak(stack.into_boxed_path());
    let decline = Arc::new(
        crate::test_support::guards::Decline::default().paging(crate::test_support::guards::PAGE),
    );
    let ctx = crate::test_support::guards::with_decline(
        media::reaching(
            a_context()
                .holding(stack_scratch)
                .over(crate::stack::Source::External(stack))
                .settings(Settings {
                    env_file: Some(env.to_path_buf()),
                    household_host: Some("192.168.1.20".to_owned()),
                    ..Settings::default()
                })
                .build()
                .with_http(holding(&[], &[])),
        ),
        &decline,
    );

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }),
        &ctx,
    )
    .await;
    let _ = std::fs::remove_dir_all(env.parent().unwrap_or(std::path::Path::new("/")));
    let _ = std::fs::remove_dir_all(stack);

    let link = invited(&made).and_then(|report| report.entry.link.clone());
    assert!(
        link.as_deref()
            .is_some_and(|url| url.starts_with("http://192.168.1.20:5056/decline/")),
        "{made:?}"
    );
}

/// [`offered_at`], on a machine that served its web surface encrypted on the network from a
/// directory named for `named`.
fn joinable(env: &std::path::Path, named: &str, http: Arc<Fake>) -> Ctx {
    let companion = lemonfiber_fixtures::scratch::Scratch::named(&format!("{named}-companion"));
    let _ = crate::certificate::kept_or_made(&lemonfiber_adapters::Disk, &companion);
    let _ = crate::companion::served::record(
        &companion,
        crate::companion::served::Served {
            port: 8443,
            encrypted: true,
            network: true,
        },
    );
    let mut ctx = offered_at(env, http);
    ctx.settings.companion = Some(companion.to_path_buf());
    ctx.holding(companion)
}

/// An offer on a machine served encrypted on the network carries the join link the
/// companion opens, and keeps only the hash of the claim token it carries.
#[tokio::test]
async fn an_offer_on_a_machine_served_encrypted_carries_a_join_link() {
    let env = recorded_admin("offers-joinable");
    let ctx = joinable(&env, "offers-joinable", holding(&[], &[]));

    let made = dispatch(
        Command::Invite(Inviting {
            name: "ana".to_owned(),
            allowance: Allowance::default(),
            confirm: true,
            with_code: false,
        }),
        &ctx,
    )
    .await;
    let record =
        std::fs::read_to_string(env.with_file_name("invitations.json")).unwrap_or_default();

    let join = invited(&made)
        .and_then(|report| report.join.clone())
        .unwrap_or_default();
    let claim = join.rsplit("&claim=").next().unwrap_or_default();
    assert!(
        join.starts_with("lemonfiber://join?address=https%3A%2F%2F192.168.1.20%3A8443&")
            && join.contains("&name=ana&claim="),
        "{made:?}"
    );
    assert!(
        !claim.is_empty() && !record.contains(claim) && record.contains("\"claim\""),
        "the record kept the token rather than its hash: {record}"
    );
    assert!(invited(&made).is_some_and(|report| report.unjoinable.is_none()));
}

/// An offer to `name`, asking for a one-time code, gone ahead with where `confirm`.
fn with_a_code(name: &str, confirm: bool) -> Command {
    Command::Invite(Inviting {
        name: name.to_owned(),
        allowance: Allowance::default(),
        confirm,
        with_code: true,
    })
}

/// A reset of `name`, asking for a one-time code.
fn reset_with_a_code(name: &str) -> Command {
    Command::Reissue(Reissuing {
        with_code: true,
        ..Reissuing::at_the_terminal(name.to_owned())
    })
}

/// The one secret the personal link and the join link of `report` both carry.
fn one_secret(report: &crate::model::Invitation) -> String {
    let personal = report
        .entry
        .link
        .as_deref()
        .and_then(|link| link.rsplit_once('/'))
        .map(|(_, secret)| secret.to_owned())
        .unwrap_or_default();
    let claim = report
        .join
        .as_deref()
        .and_then(|link| link.split_once("&claim="))
        .map(|(_, secret)| secret.to_owned())
        .unwrap_or_default();
    assert!(!personal.is_empty(), "no personal link: {report:?}");
    assert_eq!(personal, claim, "the two links open by different secrets");
    personal
}

/// Both links of an offer carry one secret. Offering the same person again mints another, and
/// so does a reset, and only the hash of the newest is on record, so no older one claims.
#[tokio::test]
async fn both_links_carry_one_secret_and_each_later_offer_another() {
    let env = recorded_admin("one-secret");
    let ctx = joinable(&env, "one-secret", holding(&[], &[]))
        .with_random(Arc::new(lemonfiber_adapters::Os));
    let here = ctx.clone().with_http(holding(
        &made_lately("9"),
        &[media::member("9", "ana", false)],
    ));
    let mut earlier: Vec<String> = Vec::new();

    for (ctx, command, standing) in [
        (&ctx, with_a_code("ana", true), InvitationStanding::Made),
        (&here, with_a_code("ana", true), InvitationStanding::Waiting),
        (&here, reset_with_a_code("ana"), InvitationStanding::Reset),
    ] {
        let said = dispatch(command, ctx).await;
        let Some(report) = invited(&said) else {
            unreachable!("an offer answers with an invitation: {said:?}")
        };
        assert_eq!(report.standing, standing);

        let secret = one_secret(report);
        let record =
            std::fs::read_to_string(env.with_file_name("invitations.json")).unwrap_or_default();

        assert!(!earlier.contains(&secret), "an older secret was sent again");
        assert!(!record.contains(&secret), "the secret itself is kept");
        assert!(record.contains(&lunarlight_token::Hash::of(&secret).hex()));
        for old in &earlier {
            assert!(
                !record.contains(&lunarlight_token::Hash::of(old).hex()),
                "an older link still claims: {record}"
            );
        }
        earlier.push(secret);
    }
}

/// What the envelope of `said` holds at each of `fields`.
fn carried(
    said: Result<Outcome, Box<super::super::Problem>>,
    fields: &[&str],
) -> Vec<serde_json::Value> {
    let json = said
        .ok()
        .and_then(|outcome| outcome.envelope().to_json())
        .unwrap_or_default();
    let read: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    fields
        .iter()
        .map(|field| {
            let at = read.pointer(&format!("/data/{field}"));
            assert!(at.is_some(), "the envelope has no {field}: {json}");
            at.cloned().unwrap_or_default()
        })
        .collect()
}

/// A rehearsal of an offer or of a reset carries the address and whether a code was asked for,
/// and nothing that is minted only by going ahead: no link, no code and no word about why there
/// is no join link. Going ahead on the same machine carries them.
#[tokio::test]
async fn a_rehearsal_carries_the_address_and_nothing_that_is_minted() {
    const MINTED: [&str; 4] = ["link", "link_until", "code", "encrypted"];
    const JOINING: [&str; 2] = ["join", "unjoinable"];
    for served in [true, false] {
        let env = recorded_admin(&format!("rehearsed-{served}"));
        let named = format!("rehearsed-{served}");
        let http = || holding(&[], &[media::member("8", "bo", true)]);
        let ctx = if served {
            joinable(&env, &named, http())
        } else {
            offered_at(&env, http())
        };
        let rehearsing = ctx.clone().rehearsing();

        for (rehearsed, gone_ahead) in [
            (
                dispatch(with_a_code("ana", false), &ctx).await,
                dispatch(with_a_code("ana", true), &ctx).await,
            ),
            (
                dispatch(reset_with_a_code("bo"), &rehearsing).await,
                dispatch(reset_with_a_code("bo"), &ctx).await,
            ),
        ] {
            let told = carried(rehearsed.clone(), &["rehearsed", "with_code"]);
            assert_eq!(told, [true, true]);
            let address = carried(rehearsed.clone(), &["address"]);
            assert_eq!(address, carried(gone_ahead.clone(), &["address"]));
            assert_ne!(address, [""]);
            for field in MINTED.iter().chain(&JOINING) {
                assert_eq!(
                    carried(rehearsed.clone(), &[*field]),
                    [serde_json::Value::Null],
                    "{field}"
                );
            }

            for field in MINTED {
                assert_ne!(
                    carried(gone_ahead.clone(), &[field]),
                    [serde_json::Value::Null],
                    "{field}"
                );
            }
            let joining = carried(gone_ahead.clone(), &JOINING);
            let [join, unjoinable] = joining.as_slice() else {
                unreachable!("two fields were asked for")
            };
            assert_eq!((join.is_null(), unjoinable.is_null()), (!served, served));
            let said = unjoinable.as_str().unwrap_or_default();
            assert!(
                !said.contains('`') && !said.contains("lemonfiber "),
                "{said}"
            );
        }
    }
}
